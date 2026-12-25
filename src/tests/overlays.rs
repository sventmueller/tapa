//! The command palette, the switcher and the quick terminal.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, msg_send, sel};
use objc2_app_kit::{NSTextField, NSTextView, NSView, NSWindow};
use objc2_foundation::NSNotification;
use term_config::Action;

use crate::menu::perform;
use crate::state::app;

use super::support::{folder, until, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_palette_opens_closes_and_runs_what_it_found),
        test!(the_switcher_finds_a_file_of_a_workspace_and_opens_it),
        test!(the_switcher_brings_a_session_forward),
        test!(the_quick_terminal_slides_in_with_its_own_tab_and_away),
    ]
}

fn palette_field(window: &NSWindow) -> Option<Retained<NSTextField>> {
    fn find(view: &NSView) -> Option<Retained<NSTextField>> {
        for sub in view.subviews().iter() {
            if let Ok(field) = sub.clone().downcast::<NSTextField>()
                && field.delegate().is_some_and(|delegate| {
                    AsRef::<AnyObject>::as_ref(&*delegate).class().name().to_str() == Ok("TermPaletteDelegate")
                })
            {
                return Some(field);
            }
            if let Some(found) = find(&sub) {
                return Some(found);
            }
        }
        None
    }
    let content = window.contentView()?;
    find(&content)
}

fn type_into(field: &NSTextField, text: &str) {
    field.setStringValue(&ide_ui_common::util::ns(text));
    let delegate = field.delegate().expect("the palette's delegate");
    // SAFETY: A notification of no particular name about the field, as the field posts it; the palette's delegate
    // answers `controlTextDidChange:`, which takes a notification.
    unsafe {
        let note = NSNotification::notificationWithName_object(&ide_ui_common::util::ns("typed"), Some(field));
        let _: () = msg_send![&*delegate, controlTextDidChange: &*note];
    }
}

fn press(field: &NSTextField, command: Sel) {
    let delegate = field.delegate().expect("the palette's delegate");
    let editor = NSTextView::new(field.mtm());
    // SAFETY: The palette's delegate answers `control:textView:doCommandBySelector:` with these argument types.
    let _: bool = unsafe { msg_send![&*delegate, control: field, textView: &*editor, doCommandBySelector: command] };
}

fn the_palette_opens_closes_and_runs_what_it_found(_mtm: MainThreadMarker) {
    let window = window();
    let ns_window = window.front_ns_window().expect("a window");
    perform(Action::CommandPalette);
    settle();
    assert!(ide_ui_terminal::palette::is_open());
    assert!(palette_field(&ns_window).is_some());
    perform(Action::CommandPalette);
    settle();
    assert!(
        !ide_ui_terminal::palette::is_open(),
        "the palette's action closes it again"
    );
    perform(Action::CommandPalette);
    settle();
    let field = palette_field(&ns_window).expect("the palette's field");
    type_into(&field, &crate::settings::action_title(Action::SplitRight));
    press(&field, sel!(insertNewline:));
    settle();
    assert!(!ide_ui_terminal::palette::is_open());
    let tab = window.tab(window.selected_tab_id().expect("a tab")).expect("the tab");
    until("the palette to split the pane", || {
        tab.terminal().is_some_and(|terminal| terminal.panes.len() == 2)
    });
    perform(Action::CommandPalette);
    settle();
    let field = palette_field(&ns_window).expect("the palette's field");
    press(&field, sel!(cancelOperation:));
    settle();
    assert!(!ide_ui_terminal::palette::is_open(), "Escape closes it");
}

fn the_switcher_finds_a_file_of_a_workspace_and_opens_it(_mtm: MainThreadMarker) {
    let window = window();
    let project = folder("switcher-project");
    std::fs::write(project.join("needle.txt"), "found me\n").expect("a file");
    window.open_workspace(project.clone());
    settle();
    let ns_window = window.front_ns_window().expect("a window");
    perform(Action::TabSwitcher);
    settle();
    assert!(ide_ui_terminal::palette::is_open());
    let field = palette_field(&ns_window).expect("the switcher's field");
    type_into(&field, "needle");
    press(&field, sel!(insertNewline:));
    until("the file to open in an editor tab", || {
        window
            .selected_workspace()
            .is_some_and(|workspace| workspace.tabs().len() == 2)
    });
    let workspace = window.selected_workspace().expect("the workspace");
    assert_eq!(workspace.base, project);
    let tab = workspace.selected_tab().expect("the editor in front");
    let hosted = tab.as_hosted().expect("an editor tab");
    assert_eq!(hosted.title(), "needle.txt");
    std::fs::write(project.join("haystack.txt"), "found too\n").expect("a file");
    let scratch = window.workspaces()[0].id;
    window.select_workspace(scratch);
    settle();
    let ns_window = window.front_ns_window().expect("a window");
    perform(Action::TabSwitcher);
    settle();
    let field = palette_field(&ns_window).expect("the switcher's field");
    type_into(&field, "haystack");
    press(&field, sel!(insertNewline:));
    until("the file of a workspace off screen to open in front", || {
        window
            .selected_workspace()
            .is_some_and(|front| front.base == project && front.tabs().len() == 3)
    });
}

fn the_switcher_brings_a_session_forward(_mtm: MainThreadMarker) {
    let window = window();
    let first = window.focused_view().expect("a session").id();
    let first_tab = window.selected_tab_id().expect("a tab");
    perform(Action::NewTab);
    settle();
    assert_ne!(window.selected_tab_id(), Some(first_tab));
    crate::switcher::bring_forward(first);
    settle();
    assert_eq!(window.selected_tab_id(), Some(first_tab));
    assert_eq!(crate::switcher::windows_front_first()[0].id(), window.id());
}

fn the_quick_terminal_slides_in_with_its_own_tab_and_away(_mtm: MainThreadMarker) {
    let window = window();
    perform(Action::QuickTerminal);
    settle();
    let quick = app()
        .windows()
        .into_iter()
        .find(|open| open.is_quick())
        .expect("the quick terminal");
    assert_ne!(quick.id(), window.id());
    assert_eq!(quick.tabs().len(), 1);
    let panel = quick.front_ns_window().expect("its panel");
    until("the panel to slide in", || panel.isVisible());
    assert!(quick.is_shown());
    assert!(!quick.is_asleep());
    assert!(
        !crate::menu::validate(&menu_item(Action::NewTab))
            || app().front().is_some_and(|front| front.id() != quick.id())
    );
    quick.quick_terminal().expect("the quick terminal").slide_out();
    until("the panel to slide away", || !panel.isVisible());
    assert!(!quick.is_shown());
    assert_eq!(
        app().front().map(|front| front.id()),
        Some(window.id()),
        "a hidden quick terminal is not in front"
    );
    perform(Action::QuickTerminal);
    until("the same panel to slide in again", || panel.isVisible());
    assert_eq!(app().windows().iter().filter(|open| open.is_quick()).count(), 1);
}

fn menu_item(action: Action) -> Retained<objc2_app_kit::NSMenuItem> {
    let tag = Action::ALL
        .iter()
        .position(|each| *each == action)
        .expect("a known action");
    let item = ide_ui_common::util::item(app().mtm, "", Some(sel!(termAction:)), "");
    item.setTag(isize::try_from(tag).unwrap_or(0));
    item
}
