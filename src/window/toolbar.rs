//! A window's toolbar in the unified style (E20, E22), with the input field's switch for the pane in front (E7, F209).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use ide_core::guarded;
use ide_ui_common::util::ns;
use ide_ui_common::workspace_host::{TabId, WindowId, WorkspaceId};
use ide_ui_terminal::FieldLook;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSMenu, NSMenuDelegate, NSMenuItem, NSMenuToolbarItem, NSSplitView, NSToolbar, NSToolbarDelegate,
    NSToolbarDisplayMode, NSToolbarFlexibleSpaceItemIdentifier, NSToolbarItem, NSToolbarItemValidation,
    NSToolbarSidebarTrackingSeparatorItemIdentifier, NSToolbarSpaceItemIdentifier,
    NSToolbarToggleSidebarItemIdentifier, NSTrackingSeparatorToolbarItem, NSWindow, NSWindowToolbarStyle,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use splat_i18n::t;
use term_ui_panes::Side;

mod accounts;
mod activity;

pub(crate) use accounts::{
    kept as kept_accounts, read_usage as read_account_usage, refresh_items as refresh_accounts,
    sync_toolbars as sync_accounts,
};
pub(crate) use activity::install as install_activity;

const NEW_WORKSPACE: &str = "term.new-workspace";
pub(crate) const BRANCH: &str = "term.branch";
const TAB_SEARCH: &str = "term.tab-search";
const ACTIVITY: &str = "term.activity";
const NEW_TERMINAL: &str = "term.new-terminal";
const NEW_AGENT: &str = "term.new-agent";
const NEW_BROWSER: &str = "term.new-browser";
const SPLIT_RIGHT: &str = "term.split-right";
const SPLIT_DOWN: &str = "term.split-down";
const FIELD: &str = "term.field";
const FIELD_SYMBOL: &str = "character.textbox";
const ON_POINTS: f64 = 17.0;

pub(crate) struct Ivars {
    window: WindowId,
    /// Change when a switch in full screen hands the window, and this toolbar with it, to another tab.
    workspace: Cell<WorkspaceId>,
    tab: Cell<TabId>,
    new_menu: RefCell<Option<Retained<NSMenu>>>,
    /// Indexed by the menu items' tags.
    recent: RefCell<Vec<PathBuf>>,
    agent_menu: RefCell<Option<Retained<crate::agent::AgentMenu>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Toolbar` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermToolbarDelegate"]
    #[ivars = Ivars]
    pub(crate) struct Toolbar;

    unsafe impl NSObjectProtocol for Toolbar {}

    unsafe impl NSToolbarDelegate for Toolbar {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _toolbar: &NSToolbar, identifier: &NSString, _flag: bool) -> Option<Retained<NSToolbarItem>> {
            guarded(None, || self.make_item(identifier))
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn defaults(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            guarded(NSArray::new(), || self.identifiers(crate::agent::accounts::enabled()))
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            guarded(NSArray::new(), || self.identifiers(true))
        }

    }

    unsafe impl NSToolbarItemValidation for Toolbar {
        #[unsafe(method(validateToolbarItem:))]
        fn validate_toolbar_item(&self, item: &NSToolbarItem) -> bool {
            guarded(true, || self.validate(item))
        }
    }

    unsafe impl NSMenuDelegate for Toolbar {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            guarded((), || self.fill(menu));
        }

    }

    impl Toolbar {
        #[unsafe(method(termSearchTabs:))]
        fn search_tabs(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                self.on_window(|window| {
                    if let Some(own) = window.tab_ns_window(self.ivars().tab.get()) {
                        crate::switcher::toggle_in(&own);
                    }
                });
            });
        }

        #[unsafe(method(termShowActivity:))]
        fn show_activity(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                self.on_window(|window| {
                    if let Some(item) = window.tab_ns_window(self.ivars().tab.get()).and_then(|own| item(&own, ACTIVITY)) {
                        activity::toggle(&item);
                    }
                });
            });
        }

        #[unsafe(method(termNewWorkspace:))]
        fn new_workspace(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.new_local_workspace()));
        }

        #[unsafe(method(termNewRemoteWorkspace:))]
        fn new_remote_workspace(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.new_remote_workspace()));
        }

        #[unsafe(method(termOpenRecent:))]
        fn open_recent(&self, item: &NSMenuItem) {
            guarded((), || {
                let folder = usize::try_from(item.tag())
                    .ok()
                    .and_then(|at| self.ivars().recent.borrow().get(at).cloned());
                if let Some(folder) = folder {
                    self.on_window(move |window| window.open_workspace(folder));
                }
            });
        }

        #[unsafe(method(termNewTab:))]
        fn new_tab(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.new_tab()));
        }

        #[unsafe(method(termNewBrowser:))]
        fn new_browser(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| crate::browser::open(window, None)));
        }

        #[unsafe(method(termToggleSidebar:))]
        fn toggle_sidebar(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.toggle_sidebar()));
        }

        #[unsafe(method(termSplitRight:))]
        fn split_right(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.split(Side::Right)));
        }

        #[unsafe(method(termSplitDown:))]
        fn split_down(&self, _sender: Option<&AnyObject>) {
            guarded((), || self.on_window(|window| window.split(Side::Below)));
        }

        #[unsafe(method(termToggleField:))]
        fn toggle_field(&self, _sender: Option<&AnyObject>) {
            guarded((), || {
                self.on_window(|window| {
                    if let Some(view) = window.focused_view() {
                        super::toggle_field(&view);
                    }
                    window.show_field_state();
                });
            });
        }
    }
);

impl Toolbar {
    /// The returned delegate must live as long as the toolbar.
    pub(crate) fn attach(
        mtm: MainThreadMarker,
        ns_window: &NSWindow,
        window: WindowId,
        (tab, workspace): (TabId, WorkspaceId),
    ) -> Retained<Toolbar> {
        let this = Toolbar::alloc(mtm).set_ivars(Ivars {
            window,
            workspace: Cell::new(workspace),
            tab: Cell::new(tab),
            new_menu: RefCell::new(None),
            recent: RefCell::new(Vec::new()),
            agent_menu: RefCell::new(None),
        });
        // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
        let delegate: Retained<Toolbar> = unsafe { msg_send![super(this), init] };
        let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(mtm), &ns("term-workspaces"));
        toolbar.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        toolbar.setAllowsUserCustomization(false);
        toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
        ns_window.setToolbarStyle(NSWindowToolbarStyle::Unified);
        // The title shows as the toolbar's first item over the content, where it lines up with the tabs.
        ns_window.setTitleVisibility(objc2_app_kit::NSWindowTitleVisibility::Hidden);
        ns_window.setToolbar(Some(&toolbar));
        delegate.take_sidebar_button(&toolbar);
        delegate
    }

    /// Hands the toolbar of `ns_window` to tab `tab` of `workspace`, whose sidebar is the first of `split`, as a switch
    /// in full screen keeps each window's toolbar.
    pub(crate) fn retarget(&self, ns_window: &NSWindow, (tab, workspace): (TabId, WorkspaceId), split: &NSSplitView) {
        self.ivars().tab.set(tab);
        let Some(toolbar) = ns_window.toolbar() else {
            return;
        };
        for item in toolbar.items().iter() {
            if let Ok(separator) = item.downcast::<NSTrackingSeparatorToolbarItem>() {
                separator.setSplitView(split);
                separator.setDividerIndex(0);
            }
        }
        if self.ivars().workspace.replace(workspace) == workspace {
            return;
        }
        let branch = ns(BRANCH);
        let at = toolbar
            .items()
            .iter()
            .position(|item| *item.itemIdentifier() == *branch);
        if let Some(at) = at.and_then(|at| isize::try_from(at).ok()) {
            toolbar.removeItemAtIndex(at);
            toolbar.insertItemWithItemIdentifier_atIndex(&branch, at);
        }
    }

    /// Has the system's sidebar button show or hide the sidebars of the whole tab group, not of this window alone.
    fn take_sidebar_button(&self, toolbar: &NSToolbar) {
        // SAFETY: AppKit's constant identifier, which lives as long as the process.
        let sidebar = unsafe { NSToolbarToggleSidebarItemIdentifier };
        let target: &AnyObject = self;
        for item in toolbar.items().iter() {
            if *item.itemIdentifier() == *sidebar {
                // SAFETY: The toolbar's delegate answers this action and outlives the toolbar's items.
                unsafe {
                    item.setTarget(Some(target));
                    item.setAction(Some(sel!(termToggleSidebar:)));
                }
            }
        }
    }

    fn validate(&self, item: &NSToolbarItem) -> bool {
        let id = item.itemIdentifier().to_string();
        if id != SPLIT_RIGHT && id != SPLIT_DOWN {
            return true;
        }
        let Some(window) = crate::window::by_id(self.ivars().window) else {
            return false;
        };
        window
            .tab(self.ivars().tab.get())
            .is_some_and(|tab| tab.terminal().is_some())
    }

    fn on_window(&self, act: impl FnOnce(&std::rc::Rc<super::Window>)) {
        if let Some(window) = crate::window::by_id(self.ivars().window) {
            act(&window);
        }
    }

    /// With the account menu when `accounts`.
    fn identifiers(&self, accounts: bool) -> Retained<NSArray<NSString>> {
        // SAFETY: AppKit's constant identifiers, which live as long as the process.
        let (sidebar, tracking, flexible, space) = unsafe {
            (
                NSToolbarToggleSidebarItemIdentifier,
                NSToolbarSidebarTrackingSeparatorItemIdentifier,
                NSToolbarFlexibleSpaceItemIdentifier,
                NSToolbarSpaceItemIdentifier,
            )
        };
        let own: Vec<Retained<NSString>> = [
            NEW_WORKSPACE,
            super::title::ID,
            BRANCH,
            TAB_SEARCH,
            ACTIVITY,
            NEW_TERMINAL,
            NEW_AGENT,
            NEW_BROWSER,
            SPLIT_RIGHT,
            SPLIT_DOWN,
            FIELD,
            accounts::ACCOUNT,
        ]
        .into_iter()
        .map(ns)
        .collect();
        let [
            new_workspace,
            title,
            branch,
            tab_search,
            activity,
            terminal,
            agent,
            browser,
            right,
            down,
            field,
            account,
        ] = own.as_slice()
        else {
            return NSArray::new();
        };
        // A space between two groups of buttons keeps them apart, each in a capsule of its own.
        let mut ids: Vec<&NSString> = vec![
            sidebar,
            flexible,
            new_workspace,
            tracking,
            title,
            flexible,
            branch,
            space,
            tab_search,
            activity,
            space,
            right,
            down,
            field,
            space,
            terminal,
            agent,
            browser,
        ];
        if accounts && let Some(at) = ids.iter().position(|id| std::ptr::eq(*id, &**activity)) {
            ids.insert(at + 1, account);
        }
        NSArray::from_slice(&ids)
    }

    fn make_item(&self, identifier: &NSString) -> Option<Retained<NSToolbarItem>> {
        let mtm = self.mtm();
        let target: &AnyObject = self;
        let name = identifier.to_string();
        let button = |title: &str, symbol: &str, action: Option<Sel>| {
            let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(mtm), identifier);
            let label = ns(title);
            item.setImage(ide_ui_common::util::symbol(symbol, title).as_deref());
            item.setLabel(&label);
            item.setPaletteLabel(&label);
            item.setToolTip(Some(&label));
            item.setBordered(true);
            match action {
                // SAFETY: The toolbar's delegate answers the actions given here and outlives the toolbar's items.
                Some(action) => unsafe {
                    item.setTarget(Some(target));
                    item.setAction(Some(action));
                },
                None => {
                    item.setAutovalidates(false);
                    item.setEnabled(false);
                }
            }
            item
        };
        let item = match name.as_str() {
            NEW_WORKSPACE => return Some(self.new_workspace_item(identifier)),
            super::title::ID => return Some(super::title::item(mtm, identifier)),
            BRANCH => {
                let workspace = self.ivars().workspace.get();
                return Some(ide_ui_git::toolbar_item(
                    &ide_ui_common::workspace_host::Workspace::new(workspace),
                ));
            }
            TAB_SEARCH => button(t("Schnell öffnen …"), "magnifyingglass", Some(sel!(termSearchTabs:))),
            ACTIVITY => button(t("Aktivität"), "list.bullet.rectangle", Some(sel!(termShowActivity:))),
            NEW_TERMINAL => button(t("Neue Terminal-Sitzung"), "apple.terminal", Some(sel!(termNewTab:))),
            NEW_AGENT => {
                let (item, menu) = crate::agent::AgentMenu::item(mtm, identifier, self.ivars().window);
                *self.ivars().agent_menu.borrow_mut() = Some(menu);
                item
            }
            accounts::ACCOUNT => return Some(accounts::toolbar_item(mtm, identifier)),
            NEW_BROWSER => button(t("Neue Browser-Sitzung"), "globe", Some(sel!(termNewBrowser:))),
            SPLIT_RIGHT => button(t("Rechts teilen"), "rectangle.split.2x1", Some(sel!(termSplitRight:))),
            SPLIT_DOWN => button(t("Unten teilen"), "rectangle.split.1x2", Some(sel!(termSplitDown:))),
            FIELD => {
                let item = button(FieldLook::name(), FIELD_SYMBOL, Some(sel!(termToggleField:)));
                // The switch's state is the pane's, which validation by target and action would not know.
                item.setAutovalidates(false);
                item
            }
            _ => return None,
        };
        Some(item)
    }

    /// New Workspace (E25).
    fn new_workspace_item(&self, identifier: &NSString) -> Retained<NSToolbarItem> {
        let mtm = self.mtm();
        let item = NSMenuToolbarItem::initWithItemIdentifier(NSMenuToolbarItem::alloc(mtm), identifier);
        let label = ns(t("Neuer Arbeitsbereich"));
        item.setImage(ide_ui_common::util::symbol("folder.badge.plus", t("Neuer Arbeitsbereich")).as_deref());
        item.setLabel(&label);
        item.setPaletteLabel(&label);
        item.setToolTip(Some(&label));
        item.setShowsIndicator(false);
        item.setAutovalidates(false);
        item.setEnabled(true);
        let menu = NSMenu::new(mtm);
        // AppKit never opens an empty menu, so it would never ask the delegate to add the folders.
        self.add_choices(&menu);
        menu.setDelegate(Some(ProtocolObject::from_ref(self)));
        item.setMenu(&menu);
        *self.ivars().new_menu.borrow_mut() = Some(menu);
        Retained::into_super(item)
    }

    fn fill(&self, menu: &NSMenu) {
        let is_new = self
            .ivars()
            .new_menu
            .borrow()
            .as_deref()
            .is_some_and(|own| std::ptr::eq(own, menu));
        if is_new {
            self.fill_recent(menu);
        }
    }

    fn fill_recent(&self, menu: &NSMenu) {
        let folders = crate::recent::folders();
        // AppKit asks again while an item is being chosen; rebuilding then would drop the chosen item's action.
        if menu.numberOfItems() > 0 && *self.ivars().recent.borrow() == folders {
            return;
        }
        menu.removeAllItems();
        let mtm = self.mtm();
        let home = ide_core::home();
        for (at, folder) in folders.iter().enumerate() {
            let title = ide_ui_workspaces::model::tilde(&folder.to_string_lossy(), &home);
            let item =
                ide_ui_common::util::tagged(mtm, &title, sel!(termOpenRecent:), "", isize::try_from(at).unwrap_or(0));
            item.setImage(ide_ui_common::util::symbol("folder", "").as_deref());
            ide_ui_common::util::set_target(&item, self as &AnyObject);
            menu.addItem(&item);
        }
        if !folders.is_empty() {
            menu.addItem(&ide_ui_common::util::separator(mtm));
        }
        self.add_choices(menu);
        *self.ivars().recent.borrow_mut() = folders;
    }

    fn add_choices(&self, menu: &NSMenu) {
        let mtm = self.mtm();
        let choose = ide_ui_common::util::item(mtm, t("Ordner wählen …"), Some(sel!(termNewWorkspace:)), "");
        ide_ui_common::util::set_target(&choose, self as &AnyObject);
        menu.addItem(&choose);
        let remote = ide_ui_common::util::item(mtm, t("Entfernter Rechner …"), Some(sel!(termNewRemoteWorkspace:)), "");
        ide_ui_common::util::set_target(&remote, self as &AnyObject);
        menu.addItem(&remote);
    }
}

/// Hides New Workspace while the sidebar is collapsed, else macOS moves it into an overflow menu of the toolbar.
pub(crate) fn follow_sidebar(ns_window: &NSWindow, collapsed: bool) {
    if let Some(item) = item(ns_window, NEW_WORKSPACE)
        && item.isHidden() != collapsed
    {
        item.setHidden(collapsed);
    }
}

pub(crate) fn follow_agents(ns_window: &NSWindow) {
    let menu = delegate_of(ns_window).and_then(|delegate| delegate.ivars().agent_menu.borrow().clone());
    if let Some(menu) = menu {
        menu.follow();
    }
}

pub(super) fn item(ns_window: &NSWindow, identifier: &str) -> Option<Retained<NSToolbarItem>> {
    let identifier = ns(identifier);
    ns_window
        .toolbar()?
        .items()
        .iter()
        .find(|item| *item.itemIdentifier() == *identifier)
}

fn delegate_of(ns_window: &NSWindow) -> Option<Retained<Toolbar>> {
    let delegate = ns_window.toolbar()?.delegate()?;
    let object: Retained<AnyObject> = delegate.into();
    object.downcast::<Toolbar>().ok()
}

pub(crate) fn show_field(ns_window: &NSWindow, look: Option<FieldLook>) {
    let Some(item) = item(ns_window, FIELD) else {
        return;
    };
    let on = look == Some(FieldLook::On);
    item.setEnabled(on || look == Some(FieldLook::Off));
    // A selectable item would take a capsule of its own, apart from the splits it belongs with.
    if item.image().is_none_or(|image| image.isTemplate() == on) {
        let image = if on {
            // A tinted image is drawn as it is, so it needs the size the toolbar gives its symbols.
            ide_ui_common::util::symbol_at(FIELD_SYMBOL, FieldLook::name(), ON_POINTS)
                .map(|symbol| ide_ui_common::util::tinted(&symbol, &objc2_app_kit::NSColor::controlAccentColor()))
        } else {
            ide_ui_common::util::symbol(FIELD_SYMBOL, FieldLook::name())
        };
        item.setImage(image.as_deref());
    }
    let tip = look.map_or_else(FieldLook::name, FieldLook::tool_tip);
    item.setToolTip(Some(&ns(tip)));
}

#[cfg(feature = "selftest")]
pub(crate) fn field_state(ns_window: &NSWindow) -> String {
    if ns_window.toolbar().is_none() {
        return "no toolbar".into();
    }
    let Some(item) = item(ns_window, FIELD) else {
        return "no switch".into();
    };
    let selected = item.image().is_some_and(|image| !image.isTemplate());
    format!(
        "{} ({}{})",
        item.toolTip().map(|tip| tip.to_string()).unwrap_or_default(),
        if item.isEnabled() { "enabled" } else { "disabled" },
        if selected { ", selected" } else { "" }
    )
}

#[cfg(feature = "selftest")]
pub(crate) fn state(ns_window: &NSWindow) -> String {
    let Some(toolbar) = ns_window.toolbar() else {
        return "no toolbar".into();
    };
    let items: Vec<String> = toolbar
        .items()
        .iter()
        .map(|item| {
            let id = item.itemIdentifier().to_string();
            let id = id.strip_prefix("term.").unwrap_or(&id).to_string();
            if item.isEnabled() {
                id
            } else {
                format!("{id} (disabled)")
            }
        })
        .collect();
    let branch = delegate_of(ns_window)
        .map(|delegate| {
            let workspace = delegate.ivars().workspace.get();
            ide_ui_git::toolbar_seen(&ide_ui_common::workspace_host::Workspace::new(workspace))
        })
        .and_then(|seen| seen.into_iter().flatten().next())
        .map(|(head, _)| head);
    let titles =
        |menu: &NSMenu| -> Vec<String> { menu.itemArray().iter().map(|item| item.title().to_string()).collect() };
    let opened = |menu: &NSMenu| {
        let built = titles(menu);
        if let Some(delegate) = menu.delegate() {
            delegate.menuNeedsUpdate(menu);
        }
        format!("{built:?} opened {:?}", titles(menu))
    };
    let new_menu = delegate_of(ns_window)
        .and_then(|delegate| delegate.ivars().new_menu.borrow().clone())
        .map(|menu| opened(&menu))
        .unwrap_or_default();
    // Read before the menu below fills, which would set the click itself.
    let click = delegate_of(ns_window)
        .and_then(|delegate| delegate.ivars().agent_menu.borrow().clone())
        .and_then(|menu| menu.click_opens())
        .unwrap_or_else(|| "menu".into());
    let agents = toolbar
        .items()
        .iter()
        .find(|item| item.itemIdentifier().to_string().ends_with("new-agent"))
        .and_then(|item| item.downcast::<NSMenuToolbarItem>().ok())
        .map(|item| opened(&item.menu()))
        .unwrap_or_default();
    format!(
        "{} | branch {branch:?} | new workspace {new_menu} | agents {agents} | agent click {click}",
        items.join(", ")
    )
}

/// Chooses the entry titled `title` of the New Agent Session menu through AppKit, as a click on it does.
#[cfg(feature = "selftest")]
pub(crate) fn choose_agent(ns_window: &NSWindow, title: &str) -> String {
    let Some(item) = item(ns_window, NEW_AGENT).and_then(|item| item.downcast::<NSMenuToolbarItem>().ok()) else {
        return "no agent button".into();
    };
    let menu = item.menu();
    if let Some(delegate) = menu.delegate() {
        delegate.menuNeedsUpdate(&menu);
    }
    let titles: Vec<String> = menu.itemArray().iter().map(|entry| entry.title().to_string()).collect();
    let Some(at) = titles
        .iter()
        .position(|entry| entry == title)
        .and_then(|at| isize::try_from(at).ok())
    else {
        return format!("no entry {title} in {titles:?}");
    };
    let enabled = menu.itemAtIndex(at).is_some_and(|entry| entry.isEnabled());
    menu.performActionForItemAtIndex(at);
    format!("chose {title} (enabled {enabled})")
}
