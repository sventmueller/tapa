//! The toolbar's agent accounts (E221, after Dango's E238), shown once the agents settings turn them on: a gauge of the
//! five-hour window of the accounts new sessions run with, and a menu that lists every account per agent with its
//! usage, switches between them and adds, renames and removes them.

use ide_core::guarded;
use ide_session::accounts::{Account, Harness, Kind};
use ide_ui_agent::Agent;
use ide_ui_common::alert::{Alert, Role, first};
use ide_ui_common::util::ns;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuDelegate, NSMenuItem,
    NSMenuToolbarItem, NSSecureTextField, NSStackView, NSTextField, NSToolbarItem, NSUserInterfaceLayoutOrientation,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use splat_i18n::{t, tf};

use crate::agent::accounts;

pub(super) const ACCOUNT: &str = "term.accounts";

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `AccountMenu` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermAccountMenu"]
    pub(crate) struct AccountMenu;

    impl AccountMenu {
        #[unsafe(method(termUseAccount:))]
        fn use_account(&self, item: &NSMenuItem) {
            guarded((), || pick(self.mtm(), item, Pick::Use));
        }

        #[unsafe(method(termRenameAccount:))]
        fn rename_account(&self, item: &NSMenuItem) {
            guarded((), || pick(self.mtm(), item, Pick::Rename));
        }

        #[unsafe(method(termRemoveAccount:))]
        fn remove_account(&self, item: &NSMenuItem) {
            guarded((), || pick(self.mtm(), item, Pick::Remove));
        }

        #[unsafe(method(termAddAccountLogin:))]
        fn add_login(&self, item: &NSMenuItem) {
            guarded((), || {
                if let Some(harness) = harness_of(item) {
                    add_login(self.mtm(), harness);
                }
            });
        }

        #[unsafe(method(termAddAccountKey:))]
        fn add_key(&self, item: &NSMenuItem) {
            guarded((), || {
                if let Some(harness) = harness_of(item) {
                    add_key(self.mtm(), harness);
                }
            });
        }
    }

    unsafe impl NSObjectProtocol for AccountMenu {}

    unsafe impl NSMenuDelegate for AccountMenu {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            guarded((), || self.fill(menu));
        }
    }
);

thread_local! {
    /// The target of every window's account menu, which lives as long as the app.
    static TARGET: std::cell::OnceCell<Retained<AccountMenu>> = const { std::cell::OnceCell::new() };
}

fn target(mtm: MainThreadMarker) -> Retained<AccountMenu> {
    TARGET.with(|target| {
        target
            .get_or_init(|| {
                let this = AccountMenu::alloc(mtm).set_ivars(());
                // SAFETY: NSObject's initializer, called once on the newly allocated object.
                unsafe { msg_send![super(this), init] }
            })
            .clone()
    })
}

#[derive(Clone, Copy)]
enum Pick {
    Use,
    Rename,
    Remove,
}

fn pick(mtm: MainThreadMarker, item: &NSMenuItem, pick: Pick) {
    let Some((harness, id)) = represented(item).as_deref().and_then(split) else {
        return;
    };
    let Some(account) = accounts::all(harness).into_iter().find(|a| a.id == id) else {
        return;
    };
    match pick {
        Pick::Use => accounts::activate(harness, &id),
        Pick::Rename => {
            let title = tf("„{}“ umbenennen", &[&account.name]);
            if let Some(name) = ask_text(mtm, &title, &account.name) {
                accounts::rename(harness, &id, &name);
            }
        }
        Pick::Remove => {
            let answer = Alert::new(mtm, &tf("Konto „{}“ entfernen?", &[&account.name]))
                .informative(t(
                    "Eine Anmeldung kommt in den Papierkorb, ein API-Schlüssel wird aus dem Schlüsselbund gelöscht.",
                ))
                .button(t("Entfernen"), Role::Destructive)
                .button(t("Abbrechen"), Role::CancelOnEscape)
                .run_modal();
            if first(answer) {
                accounts::remove(harness, &id);
            }
        }
    }
    refresh_items();
}

impl AccountMenu {
    /// A group per agent, and the usage of the logins whose report is old is read.
    fn fill(&self, menu: &NSMenu) {
        let mtm = self.mtm();
        menu.removeAllItems();
        // A toolbar menu item opens its menu as a pull-down, which never shows the first item.
        let title = NSMenuItem::new(mtm);
        title.setHidden(true);
        menu.addItem(&title);
        for (n, harness) in shown().into_iter().enumerate() {
            if n > 0 {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
            }
            self.fill_group(menu, harness);
        }
    }

    fn fill_group(&self, menu: &NSMenu, harness: Harness) {
        let mtm = self.mtm();
        let all = accounts::all(harness);
        let active = accounts::active(harness);
        menu.addItem(&NSMenuItem::sectionHeaderWithTitle(
            &ns(accounts::agent_name(harness)),
            mtm,
        ));
        let agents = crate::agent::state();
        for account in &all {
            let item = self.item(&account.name, sel!(termUseAccount:), Some(&represent(account)));
            item.setSubtitle(Some(&ns(&usage_line(&agents, account))));
            item.setState(if account.id == active.id {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            menu.addItem(&item);
        }
        let (login, key) = (add_login_title(harness), t("API-Schlüssel hinzufügen …"));
        menu.addItem(&self.item(login, sel!(termAddAccountLogin:), Some(harness.id())));
        menu.addItem(&self.item(key, sel!(termAddAccountKey:), Some(harness.id())));
        let everyone: Vec<&Account> = all.iter().collect();
        menu.addItem(&self.submenu(t("Umbenennen"), &everyone, sel!(termRenameAccount:)));
        let others: Vec<&Account> = all.iter().filter(|a| !a.is_own()).collect();
        if !others.is_empty() {
            menu.addItem(&self.submenu(t("Entfernen"), &others, sel!(termRemoveAccount:)));
        }
        for account in all.iter().filter(|a| a.kind == Kind::Login) {
            read_usage(&agents, account);
        }
    }

    fn item(&self, title: &str, action: Sel, represented: Option<&str>) -> Retained<NSMenuItem> {
        let item = ide_ui_common::util::item(self.mtm(), title, Some(action), "");
        ide_ui_common::util::set_target(&item, self as &AnyObject);
        if let Some(represented) = represented {
            // SAFETY: an NSString, which the action reads back.
            unsafe { item.setRepresentedObject(Some(&ns(represented))) };
        }
        item
    }

    fn submenu(&self, title: &str, accounts: &[&Account], action: Sel) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(self.mtm());
        item.setTitle(&ns(title));
        let menu = NSMenu::new(self.mtm());
        for account in accounts {
            menu.addItem(&self.item(&account.name, action, Some(&represent(account))));
        }
        item.setSubmenu(Some(&menu));
        item
    }
}

/// Asks the agent for `account`'s usage without a prompt when its report is old; the answer redraws the toolbar.
pub(crate) fn read_usage(agents: &ide_ui_agent::State, account: &Account) {
    let usage = account.usage_key();
    if !ide_ui_agent::ask_usage(agents, &usage) {
        return;
    }
    let chosen = accounts::chosen_for(account);
    let (harness, asked) = (account.harness, usage.clone());
    let spawned = ide_ui_common::util::spawn("account-usage", move || {
        let mut env = ide_ui_common::workspace_host::environment(std::time::Duration::from_secs(15));
        if let Some(chosen) = &chosen {
            let _ = chosen.prepare(&mut env);
        }
        let home = ide_core::home();
        let report = match harness {
            Harness::Claude => ide_session::prepare::find_claude(&env)
                .and_then(|exe| ide_session::accounts::usage_of(&exe, env, &home)),
            Harness::Codex => ide_session::accounts::codex_usage_of(env, &home),
        };
        ide_ui_agent::learn_usage_soon(usage, report);
    });
    if spawned.is_err() {
        ide_ui_agent::learn_usage(agents, &asked, None);
    }
}

/// The accounts of every agent the menu lists, as the iPhone switches them.
pub(crate) fn kept() -> Vec<ide_ui_companion::KeptAccounts> {
    (shown().into_iter())
        .map(|harness| ide_ui_companion::KeptAccounts {
            harness,
            name: accounts::agent_name(harness).to_owned(),
            all: accounts::all(harness),
            active: accounts::active(harness).id,
        })
        .collect()
}

/// Claude, and Codex once it is installed or has accounts of its own.
fn shown() -> Vec<Harness> {
    let codex =
        ide_ui_agent::agents(&ide_core::home()).contains(&Agent::Codex) || accounts::all(Harness::Codex).len() > 1;
    let mut shown = vec![Harness::Claude];
    shown.extend(codex.then_some(Harness::Codex));
    shown
}

fn add_login_title(harness: Harness) -> &'static str {
    match harness {
        Harness::Claude => t("Claude-Abo anmelden …"),
        Harness::Codex => t("ChatGPT-Abo anmelden …"),
    }
}

fn represent(account: &Account) -> String {
    format!("{}:{}", account.harness.id(), account.id)
}

fn split(text: &str) -> Option<(Harness, String)> {
    let (harness, id) = text.split_once(':')?;
    Some((harness_named(harness)?, id.to_string()))
}

fn harness_named(id: &str) -> Option<Harness> {
    Harness::ALL.into_iter().find(|harness| harness.id() == id)
}

fn represented(item: &NSMenuItem) -> Option<String> {
    item.representedObject()
        .and_then(|o| o.downcast::<NSString>().ok())
        .map(|text| text.to_string())
}

fn harness_of(item: &NSMenuItem) -> Option<Harness> {
    represented(item).as_deref().and_then(harness_named)
}

/// The plan's windows of a login, else that it bills by token.
fn usage_line(agents: &ide_ui_agent::State, account: &Account) -> String {
    if account.kind == Kind::ApiKey {
        return t("API-Schlüssel, Abrechnung nach Tokens").to_string();
    }
    match ide_ui_agent::account_usage(agents, &account.usage_key()) {
        Some((_, windows)) if !windows.is_empty() => windows
            .iter()
            .map(|w| {
                format!(
                    "{} {}",
                    ide_ui_agent::window_name(&w.name),
                    ide_ui_agent::percent(w.used)
                )
            })
            .collect::<Vec<_>>()
            .join(" · "),
        _ => t("Verbrauch wird gelesen …").to_string(),
    }
}

/// The toolbar item of the accounts.
pub(super) fn toolbar_item(mtm: MainThreadMarker, identifier: &NSString) -> Retained<NSToolbarItem> {
    let item = NSMenuToolbarItem::initWithItemIdentifier(NSMenuToolbarItem::alloc(mtm), identifier);
    let label = ns(t("Konten"));
    item.setLabel(&label);
    item.setPaletteLabel(&label);
    item.setShowsIndicator(false);
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    // AppKit never opens an empty menu, so it would never ask the delegate to fill it.
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    menu.setDelegate(Some(ProtocolObject::from_ref(&*target(mtm))));
    item.setMenu(&menu);
    let item = Retained::into_super(item);
    show(&item);
    item
}

/// The gauge of the fullest five-hour window among the active accounts, and a tooltip naming each.
fn show(item: &NSToolbarItem) {
    let agents = crate::agent::state();
    let mut five: Option<f64> = None;
    let mut lines = Vec::new();
    for harness in shown() {
        let account = accounts::active(harness);
        if account.kind == Kind::Login
            && let Some((_, windows)) = ide_ui_agent::account_usage(&agents, &account.usage_key())
            && let Some(used) = windows.iter().find(|w| w.name == "five_hour").map(|w| w.used)
        {
            five = Some(five.map_or(used, |known| known.max(used)));
        }
        lines.push(format!(
            "{}: {} – {}",
            accounts::agent_name(harness),
            account.name,
            usage_line(&agents, &account)
        ));
    }
    let tip = lines.join("\n");
    item.setImage(ide_ui_common::util::symbol(gauge(five), &tip).as_deref());
    item.setToolTip(Some(&ns(&tip)));
}

/// The nearest of the gauge's steps for a five-hour window used to `share` from 0 to 1; a person without a known share.
fn gauge(share: Option<f64>) -> &'static str {
    match share {
        None => "person.crop.circle",
        Some(used) if used < 0.17 => "gauge.with.dots.needle.0percent",
        Some(used) if used < 0.42 => "gauge.with.dots.needle.33percent",
        Some(used) if used < 0.59 => "gauge.with.dots.needle.50percent",
        Some(used) if used < 0.84 => "gauge.with.dots.needle.67percent",
        Some(_) => "gauge.with.dots.needle.100percent",
    }
}

/// Redraws the account item in the toolbar of every window and renews what the iPhone shows, after a switch or a new
/// usage report.
pub(crate) fn refresh_items() {
    ide_ui_companion::changed();
    let Some(mtm) = MainThreadMarker::new() else { return };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        if let Some(item) = super::item(&window, ACCOUNT) {
            show(&item);
        }
    }
}

/// Puts the account item into every window's toolbar after the activity, or takes it out, as the setting now says.
pub(crate) fn sync_toolbars() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let on = accounts::enabled();
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        let Some(toolbar) = window.toolbar() else { continue };
        if super::delegate_of(&window).is_none() {
            continue;
        }
        let ids: Vec<String> = toolbar.items().iter().map(|i| i.itemIdentifier().to_string()).collect();
        match (on, ids.iter().position(|id| id == ACCOUNT)) {
            (true, None) => {
                let after = ids
                    .iter()
                    .position(|id| id == super::ACTIVITY)
                    .map_or(ids.len(), |a| a + 1);
                toolbar.insertItemWithItemIdentifier_atIndex(&ns(ACCOUNT), isize::try_from(after).unwrap_or(0));
            }
            (false, Some(at)) => toolbar.removeItemAtIndex(isize::try_from(at).unwrap_or(0)),
            _ => {}
        }
    }
}

fn ask_text(mtm: MainThreadMarker, title: &str, current: &str) -> Option<String> {
    let field = NSTextField::textFieldWithString(&ns(current), mtm);
    field.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 24.0)));
    let answer = Alert::new(mtm, title)
        .button(t("OK"), Role::Plain)
        .button(t("Abbrechen"), Role::CancelOnEscape)
        .accessory(&field)
        .focus(&field)
        .run_modal();
    let text = field.stringValue().to_string().trim().to_string();
    (first(answer) && !text.is_empty()).then_some(text)
}

/// Asks for a name, then has the agent sign in in a terminal tab of the window in front with the new account's
/// configuration folder; the app never sees the login.
fn add_login(mtm: MainThreadMarker, harness: Harness) {
    let title = match harness {
        Harness::Claude => t("Name des Claude-Abos"),
        Harness::Codex => t("Name des ChatGPT-Abos"),
    };
    let Some(name) = ask_text(mtm, title, "") else {
        return;
    };
    let account = match accounts::add(harness, &name, Kind::Login, None) {
        Ok(account) => account,
        Err(why) => return failed(mtm, &why.0),
    };
    let Some(folder) = account.folder(&accounts::folder(harness)) else {
        return;
    };
    // The login shell's environment may still be on its way, which the main thread must not wait for.
    ide_core::thread::detach_or_run("sharing an account's folder", move || {
        let env = ide_ui_common::workspace_host::environment(std::time::Duration::from_secs(15));
        let base = harness.user_folder(&env);
        let shared =
            ide_session::accounts::share(harness, &folder, &base, &ide_core::home()).map_err(|why| why.to_string());
        ide_core::main_soon(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                guarded((), || sign_in(mtm, harness, &account.id, &folder, shared));
            }
        });
    });
}

fn sign_in(mtm: MainThreadMarker, harness: Harness, id: &str, folder: &std::path::Path, shared: Result<(), String>) {
    if let Err(why) = shared {
        return failed(mtm, &why);
    }
    accounts::activate(harness, id);
    refresh_items();
    let folder = quoted(&folder.to_string_lossy());
    let line = match harness {
        Harness::Claude => format!("CLAUDE_CONFIG_DIR={folder} claude auth login --claudeai"),
        Harness::Codex => format!("CODEX_HOME={folder} codex login"),
    };
    if let Some(window) = crate::state::app().front() {
        crate::window::run_in_new_tab(&window, ide_core::home(), &line);
    }
}

/// Asks for a name and the key, which goes to the keychain.
fn add_key(mtm: MainThreadMarker, harness: Harness) {
    let name = NSTextField::textFieldWithString(&ns(""), mtm);
    name.setPlaceholderString(Some(&ns(t("Name"))));
    let key = NSSecureTextField::new(mtm);
    key.setPlaceholderString(Some(&ns(t("API-Schlüssel"))));
    let fields = NSStackView::new(mtm);
    fields.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    fields.setSpacing(ide_ui_common::style::space::M);
    fields.addArrangedSubview(&name);
    fields.addArrangedSubview(&key);
    fields.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 56.0)));
    name.setFrameSize(NSSize::new(300.0, 24.0));
    key.setFrameSize(NSSize::new(300.0, 24.0));
    let note = match harness {
        Harness::Claude => t("Der Schlüssel aus der Claude Console bleibt im Schlüsselbund dieses Macs."),
        Harness::Codex => t(
            "Der Schlüssel von platform.openai.com bleibt im Schlüsselbund dieses Macs, und Codex bekommt eine Kopie im Ordner dieses Kontos.",
        ),
    };
    let answer = Alert::new(mtm, t("API-Schlüssel hinzufügen"))
        .informative(note)
        .button(t("Hinzufügen"), Role::Plain)
        .button(t("Abbrechen"), Role::CancelOnEscape)
        .accessory(&fields)
        .focus(&name)
        .run_modal();
    let (name, key) = (name.stringValue().to_string(), key.stringValue().to_string());
    if !first(answer) || key.trim().is_empty() {
        return;
    }
    let name = if name.trim().is_empty() {
        t("API-Schlüssel").to_string()
    } else {
        name
    };
    match accounts::add(harness, &name, Kind::ApiKey, Some(&key)) {
        Ok(account) => accounts::activate(harness, &account.id),
        Err(why) => failed(mtm, &why.0),
    }
    refresh_items();
}

fn failed(mtm: MainThreadMarker, why: &str) {
    Alert::new(mtm, t("Das Konto ließ sich nicht anlegen."))
        .informative(why)
        .button(t("OK"), Role::Plain)
        .run_modal();
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(kind: Kind, harness: Harness) -> Account {
        Account {
            id: "k".into(),
            name: "Work".into(),
            kind,
            harness,
        }
    }

    #[test]
    fn the_gauge_takes_the_nearest_step_and_a_person_without_a_share() {
        assert_eq!(gauge(None), "person.crop.circle");
        assert_eq!(gauge(Some(0.0)), "gauge.with.dots.needle.0percent");
        assert_eq!(gauge(Some(0.3)), "gauge.with.dots.needle.33percent");
        assert_eq!(gauge(Some(0.5)), "gauge.with.dots.needle.50percent");
        assert_eq!(gauge(Some(0.7)), "gauge.with.dots.needle.67percent");
        assert_eq!(gauge(Some(0.95)), "gauge.with.dots.needle.100percent");
        assert_eq!(gauge(Some(1.2)), "gauge.with.dots.needle.100percent");
    }

    #[test]
    fn a_folder_with_a_quote_stays_one_word_for_the_shell() {
        assert_eq!(quoted("/a b/c"), "'/a b/c'");
        assert_eq!(quoted("/it's"), r"'/it'\''s'");
    }

    #[test]
    fn an_api_key_account_says_it_bills_by_token() {
        let agents = ide_ui_agent::State::default();
        assert_eq!(
            usage_line(&agents, &account(Kind::ApiKey, Harness::Claude)),
            t("API-Schlüssel, Abrechnung nach Tokens")
        );
        assert_eq!(
            usage_line(&agents, &account(Kind::Login, Harness::Codex)),
            t("Verbrauch wird gelesen …")
        );
    }

    #[test]
    fn an_entry_names_its_agent_and_account() {
        let codex = account(Kind::Login, Harness::Codex);
        assert_eq!(represent(&codex), "codex:k");
        assert_eq!(split("codex:k"), Some((Harness::Codex, "k".to_string())));
        assert_eq!(split("claude:own"), Some((Harness::Claude, "own".to_string())));
        assert_eq!(split("gemini:k"), None);
        assert_eq!(split("own"), None);
    }
}
