//! The self-test's steps for workspaces, tabs, the sidebar, the toolbar and the window's size (E20).

use ide_ui_workspaces::RowAction;

use super::basic::{front, number, pair};
use crate::selftest::fail;
use crate::tab::TabContent;

pub(super) fn sidebar(name: &str) {
    if let Some(window) = front("sidebar") {
        print_sidebar(&window, name);
    }
}

pub(super) fn tab_bar(name: &str) {
    if let Some(window) = front("tabbar") {
        say!("tabbar {name}: {}", window.probe().tab_bar_state());
    }
}

pub(super) fn tabs(name: &str) {
    if let Some(window) = front("tabs") {
        for line in window.probe().groups_state() {
            say!("tabs {name}: {line}");
        }
    }
}

/// Fails `step` without one.
fn ns_window(step: &str) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    let window = front(step)?.front_ns_window();
    if window.is_none() {
        fail(format!("no window shows for {step}"));
    }
    window
}

pub(super) fn tab_out(_: &str) {
    if let Some(window) = ns_window("tabout") {
        window.moveTabToNewWindow(None);
    }
}

pub(super) fn merge_all(_: &str) {
    if let Some(window) = ns_window("mergeall") {
        window.mergeAllWindows(None);
    }
}

pub(super) fn toggle_full_screen(_: &str) {
    if let Some(window) = ns_window("togglefullscreen") {
        window.toggleFullScreen(None);
    }
}

pub(super) fn sidebar_width(width: &str) {
    if let (Some(width), Some(window)) = (number("sidebarwidth", width), front("sidebarwidth")) {
        window.probe().set_sidebar_width(width);
    }
}

pub(super) fn window_size(size: &str) {
    if let (Some((width, height)), Some(window)) = (pair("windowsize", size, 'x'), front("windowsize")) {
        window.probe().set_size(width, height);
    }
}

pub(super) fn full_screen(name: &str) {
    if let Some(window) = front("fullscreen") {
        say!("fullscreen {name}: {}", window.probe().full_screen_state());
    }
}

thread_local! {
    /// The front windows `space:` saw, so that its output names a window the same each time it runs.
    static SEEN: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn space(name: &str) {
    let Some(window) = front("space") else { return };
    let (full_screen, own, address) = window.probe().space_state();
    let number = SEEN.with_borrow_mut(|seen| {
        let at = seen.iter().position(|seen| *seen == address).unwrap_or_else(|| {
            seen.push(address);
            seen.len() - 1
        });
        at + 1
    });
    let selected = window.selected_workspace().map(|workspace| workspace.name());
    say!(
        "space {name}: full screen {full_screen}, window {number}, own views {own}, shows {}, heading {}",
        selected.unwrap_or_default(),
        window.probe().heading()
    );
}

/// Prints how many of the app's windows show in the normal layer, as the window server has them: in full screen the
/// Space's window and the toolbar's, a third one a window that left the Space's tab group for a Space of its own.
pub(super) fn on_screen(name: &str) {
    let sizes = sizes_on_screen();
    say!(
        "onscreen {name}: {} windows, at most two {}",
        sizes.len(),
        sizes.len() <= 2
    );
}

fn sizes_on_screen() -> Vec<(f64, f64)> {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_core_foundation::CFRetained;
    use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
    use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
    let Some(list) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0) else {
        return Vec::new();
    };
    // SAFETY: The list is a CFArray of CFDictionaries with CFString keys, toll-free bridged; it outlives the borrow.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe {
        CFRetained::as_ptr(&list)
            .cast::<NSArray<NSDictionary<NSString, AnyObject>>>()
            .as_ref()
    };
    let number = |info: &NSDictionary<NSString, AnyObject>, key: &str| {
        info.objectForKey(&NSString::from_str(key))
            .and_then(|value| value.downcast::<NSNumber>().ok())
    };
    let pid = std::process::id();
    list.iter()
        .filter(|info| number(info, "kCGWindowOwnerPID").is_some_and(|n| n.unsignedIntValue() == pid))
        .filter(|info| number(info, "kCGWindowLayer").is_some_and(|n| n.intValue() == 0))
        .filter_map(|info| {
            let bounds = info
                .objectForKey(&NSString::from_str("kCGWindowBounds"))?
                .downcast::<NSDictionary>()
                .ok()?;
            // SAFETY: The window server's bounds are a dictionary of CFString keys and CFNumber values.
            let bounds = unsafe { Retained::cast_unchecked::<NSDictionary<NSString, AnyObject>>(bounds) };
            let value = |key| number(&bounds, key).map(|n| n.doubleValue());
            Some((value("Width")?, value("Height")?))
        })
        .filter(|(width, height)| *width > 1.0 && *height > 1.0)
        .collect()
}

pub(super) fn toolbar_slide(by: &str) {
    if let (Some(by), Some(window)) = (number("toolbarslide", by), front("toolbarslide")) {
        window.probe().slide_toolbar(by);
    }
}

pub(super) fn gear(_: &str) {
    if let Some(window) = front("gear") {
        say!("gear: {:?}", window.probe().press_settings());
    }
}

pub(super) fn plus_menu(name: &str) {
    if let Some(window) = front("plusmenu") {
        say!("plusmenu {name}: {}", window.probe().plus_menu_entries().join(" | "));
    }
}

pub(super) fn plus(title: &str) {
    if let Some(window) = front("plus") {
        let chosen = window.probe().choose_plus_entry(title);
        say!("plus {title}: {chosen}");
    }
}

pub(super) fn agent_button(title: &str) {
    if let Some(window) = front("agentbutton") {
        say!("agentbutton {title}: {}", window.probe().choose_agent(title));
    }
}

pub(super) fn toolbar(name: &str) {
    if let Some(window) = front("toolbar") {
        say!("toolbar {name}: {}", window.probe().toolbar_state());
    }
}

pub(super) fn sheet_shot(name: &str) {
    if let Some(window) = front("sheetshot") {
        shoot_sheet(&window, name);
    }
}

pub(super) fn stale_press(name: &str) {
    let Some(window) = ns_window("stalepress") else { return };
    match crate::window::press_behind_front(&window) {
        Some((behind, front, moved, stays)) => say!(
            "stalepress {name}: addressed to {behind}, front {front}, went to {moved:?} with its release, a press in front stays {stays}"
        ),
        None => say!("stalepress {name}: no tab behind the one in front"),
    }
}

pub(super) fn sheet_close(_: &str) {
    let Some(window) = ns_window("sheetclose") else { return };
    match window.attachedSheet() {
        Some(sheet) => window.endSheet_returnCode(&sheet, objc2_app_kit::NSModalResponseCancel),
        None => fail("no sheet to close"),
    }
}

pub(super) fn recent(name: &str) {
    say!("recent {name}: {:?}", crate::recent::folders());
}

pub(super) fn row(spec: &str) {
    let Some((action, index)) = spec.split_once('.') else {
        return fail(format!("row needs <new|rename|close|trust>.<index>, not {spec}"));
    };
    let action = match action {
        "new" => RowAction::NewTab,
        "close" => RowAction::Close,
        "rename" => RowAction::Rename,
        "trust" => RowAction::ToggleTrust,
        other => return fail(format!("no row action {other}")),
    };
    let (Some(index), Some(window)) = (number::<usize>("row", index), front("row")) else {
        return;
    };
    match window.workspaces().get(index) {
        Some(workspace) => window.row_action(workspace.id, action),
        None => fail(format!("no sidebar row {index}")),
    }
}

pub(super) fn workspace(path: &str) {
    let path = match path.strip_prefix('~') {
        Some(rest) => ide_core::home().join(rest.trim_start_matches('/')),
        None => path.into(),
    };
    if let Some(window) = front("workspace") {
        window.open_workspace(path);
    }
}

pub(super) fn rename(spec: &str) {
    let Some((index, name)) = spec.split_once('=') else {
        return fail(format!("rename needs <index>=<name>, not {spec}"));
    };
    let (Some(index), Some(window)) = (number::<usize>("rename", index), front("rename")) else {
        return;
    };
    match window.workspaces().get(index) {
        Some(workspace) => window.set_workspace_name(workspace.id, name),
        None => fail(format!("no sidebar row {index}")),
    }
}

pub(super) fn name_rename(index: &str) {
    let (Some(at), Some(window)) = (number("namerename", index), front("namerename")) else {
        return;
    };
    match window.probe().front_sidebar() {
        Some((sidebar, _)) => {
            let (pencils, renames) = sidebar.click_name(at);
            say!("namerename {index}: pencils {pencils:?}, renames {renames}");
        }
        None => fail("no sidebar for namerename"),
    }
}

pub(super) fn row_move(spec: &str) {
    if let (Some((from, to)), Some(window)) = (pair("rowmove", spec, '.'), front("rowmove")) {
        window.probe().drag_row(from, to);
    }
}

pub(super) fn tab_move(spec: &str) {
    let (Some((from, to)), Some(window)) = (pair::<usize>("tabmove", spec, '.'), front("tabmove")) else {
        return;
    };
    let probe = window.probe();
    match probe.front_group_tabs().get(from) {
        Some(tab) => probe.move_tab(*tab, to),
        None => fail(format!("no tab {from} in the tab bar")),
    }
}

fn shoot_sheet(window: &crate::window::Window, name: &str) {
    let sheet = window.front_ns_window().and_then(|ns_window| ns_window.attachedSheet());
    match sheet {
        Some(sheet) => {
            let dir = std::env::var_os("TAPA_SELFTEST_DIR")
                .map_or_else(|| std::path::PathBuf::from("target/selftest"), std::path::PathBuf::from);
            say!(
                "shot {} {}",
                sheet.windowNumber(),
                dir.join(format!("{name}.png")).display()
            );
        }
        None => fail(format!("no sheet for sheetshot:{name}")),
    }
}

fn print_sidebar(window: &crate::window::Window, name: &str) {
    let home = ide_core::home();
    let selected = window.selected_workspace().map(|workspace| workspace.id);
    let front_tab = window.selected_tab_id();
    for workspace in window.workspaces() {
        let row = workspace.entry();
        let mark = if selected == Some(workspace.id) { "*" } else { " " };
        say!(
            "sidebar {name}: {mark} {} | {} | {:?} | {}",
            row.name,
            row.detail(&home),
            row.mark(),
            row.spoken(&home)
        );
        for tab in workspace.tabs() {
            let entry = tab.entry();
            let mark = if front_tab == Some(tab.id) { "*" } else { " " };
            say!(
                "sidebar {name}:     {mark} {} | {} | {:?} | {:?}",
                entry.heading(&home),
                entry.detail(&home),
                entry.status,
                entry.progress
            );
        }
    }
}

pub(super) fn iphone(name: &str) {
    let snapshot = crate::companion::snapshot();
    say!("iphone {name}: app {} types {}", snapshot.app, snapshot.types);
    for workspace in &snapshot.workspaces {
        let trust = if workspace.trusted { "trusted" } else { "untrusted" };
        let branch = workspace.git.as_ref().and_then(|git| git.branch.clone());
        let agents: Vec<&str> = workspace.agents.iter().map(|agent| agent.id.as_str()).collect();
        say!(
            "iphone {name}: {} | {} | {trust} | {} | agents {}",
            workspace.name,
            workspace.path,
            branch.unwrap_or_default(),
            agents.join(" ")
        );
        for session in snapshot
            .sessions
            .iter()
            .filter(|session| session.workspace == workspace.id)
        {
            say!(
                "iphone {name}:     {:?} | {} | {} | {:?}",
                session.kind,
                session.title,
                session.detail,
                session.status
            );
        }
    }
}

pub(super) fn iphone_do(spec: &str) {
    use ide_companion::{Action, Kind, Status, Want};
    let (what, arg) = spec.split_once('=').unwrap_or((spec, ""));
    let Some((what, row)) = what.split_once('.') else {
        return fail(format!("iphonedo needs <what>.<row>[=<text>], not {spec}"));
    };
    let snapshot = crate::companion::snapshot();
    let Some(workspace) = row.parse::<usize>().ok().and_then(|row| snapshot.workspaces.get(row)) else {
        return fail(format!("iphonedo: no workspace in row {row}"));
    };
    let first = snapshot
        .sessions
        .iter()
        .find(|session| session.workspace == workspace.id && session.kind == Kind::Terminal);
    let terminal = || first.map(|session| session.id.clone()).unwrap_or_default();
    let running = first
        .filter(|session| session.status == Status::Running)
        .map(|session| session.detail.clone());
    let text = Some(arg.to_owned()).filter(|arg| !arg.is_empty());
    if first.is_none() && !matches!(what, "terminal" | "agent") {
        return fail(format!("iphonedo: no terminal in row {row}"));
    }
    let action = match what {
        "terminal" => Action::NewTerminal {
            workspace: workspace.id.clone(),
            command: text,
        },
        "agent" => Action::NewThread {
            workspace: workspace.id.clone(),
            agent: arg.to_owned(),
            prompt: None,
            images: Vec::new(),
        },
        "type" => Action::TypeLine {
            session: terminal(),
            text: arg.to_owned(),
            running: None,
        },
        "paste" => Action::TypeText {
            session: terminal(),
            text: arg.to_owned(),
            enter: true,
            running,
        },
        "keys" => {
            let names: Vec<&str> = arg.split('+').collect();
            let Ok(keys) = serde_json::from_value(serde_json::json!(names)) else {
                return fail(format!("iphonedo: not all of {arg} are keys of the iPhone"));
            };
            Action::TypeKeys {
                session: terminal(),
                keys,
                running,
            }
        }
        "show" => Action::Fetch(Want::Terminal { session: terminal() }),
        "interrupt" => Action::Interrupt { session: terminal() },
        "close" => Action::Close { session: terminal() },
        _ => {
            return fail(format!(
                "iphonedo knows terminal, agent, type, paste, keys, show, interrupt and close, not {what}"
            ));
        }
    };
    for answer in crate::companion::carry_out(&action) {
        say!("iphonedo {spec}: {answer}");
    }
}
