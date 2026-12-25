use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DowncastTarget, MainThreadMarker, Message, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSButton, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSPopUpButton,
    NSSwitch, NSTableCellView, NSTableView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::NSIndexSet;
use term_config::Action;

use crate::state::app;

use super::support::{config_text, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_settings_window_shows_each_pane_from_its_sidebar_and_closes),
        test!(every_switch_writes_its_setting_and_takes_it_back),
        test!(every_pop_up_writes_its_choice_and_takes_it_back),
        test!(a_number_out_of_range_is_refused_with_a_warning),
        test!(the_terminals_font_size_is_written_and_taken_up),
        test!(a_change_of_the_file_shows_in_the_window),
        test!(a_profile_is_added_from_the_profiles_pane),
        test!(a_shortcut_is_recorded_until_the_pane_changes),
    ]
}

fn settings_window(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    NSApplication::sharedApplication(mtm).windows().iter().find(|window| {
        window.isVisible()
            && window.delegate().is_some_and(|delegate| {
                AsRef::<AnyObject>::as_ref(&*delegate).class().name().to_str() == Ok("TermSettingsTarget")
            })
    })
}

fn open(mtm: MainThreadMarker) -> Retained<NSWindow> {
    crate::menu::perform(Action::Settings);
    settle();
    settings_window(mtm).expect("the settings window opened")
}

fn close(window: &NSWindow, text: &str) {
    window.performClose(None);
    settle();
    std::fs::write(&app().config_path, text).expect("the settings file");
    crate::state::reload();
    settle();
}

fn send(mtm: MainThreadMarker, control: &NSControl) {
    send_from(
        mtm,
        control.action().expect("an action"),
        control.target().as_deref(),
        control,
    );
}

fn send_from(mtm: MainThreadMarker, action: Sel, target: Option<&AnyObject>, sender: &AnyObject) {
    // SAFETY: Every action of the settings window takes its sender, which is the control or item it came from.
    let sent = unsafe { NSApplication::sharedApplication(mtm).sendAction_to_from(action, target, Some(sender)) };
    assert!(sent, "nobody took {action:?}");
}

fn sidebar(window: &NSWindow) -> Retained<NSTableView> {
    controls_all::<NSTableView>(&window.contentView().expect("the window's content"))
        .into_iter()
        .find(|table| {
            table
                .accessibilityLabel()
                .is_some_and(|name| name.to_string() == "Einstellungen")
        })
        .expect("the sidebar")
}

/// Marks the pane in the sidebar as a click does and gives back the row's title.
fn show_pane(_mtm: MainThreadMarker, window: &NSWindow, id: &str) -> String {
    let at = crate::settings::Pane::ALL
        .iter()
        .position(|pane| pane.id() == id)
        .unwrap_or_else(|| panic!("no pane {id}"));
    let table = sidebar(window);
    table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(at), false);
    settle();
    let row = table
        .viewAtColumn_row_makeIfNecessary(0, isize::try_from(at).unwrap_or(0), true)
        .and_then(|cell| cell.downcast::<NSTableCellView>().ok())
        .expect("the sidebar's row");
    // SAFETY: The cell's text field is the label the sidebar gave it, read on the main thread.
    let title = unsafe { row.textField() };
    title.expect("the row's title").stringValue().to_string()
}

fn pane_ids(window: &NSWindow) -> Vec<String> {
    let rows = usize::try_from(sidebar(window).numberOfRows()).unwrap_or(0);
    crate::settings::Pane::ALL
        .iter()
        .take(rows)
        .map(|pane| pane.id().to_string())
        .collect()
}

fn marked(window: &NSWindow) -> Option<String> {
    let row = usize::try_from(sidebar(window).selectedRow()).ok()?;
    crate::settings::Pane::ALL.get(row).map(|pane| pane.id().to_string())
}

fn controls<T: Message + DowncastTarget>(view: &NSView) -> Vec<Retained<T>> {
    let mut found = Vec::new();
    for sub in view.subviews().iter() {
        found.extend(controls::<T>(&sub));
        let writes = sub
            .downcast_ref::<NSControl>()
            .is_some_and(|control| control.action() == Some(sel!(termSettingsChanged:)) && control.isEnabled());
        if writes && let Ok(control) = sub.downcast::<T>() {
            found.push(control);
        }
    }
    found
}

fn content(window: &NSWindow) -> Retained<NSView> {
    window.contentView().expect("the window's content")
}

fn the_settings_window_shows_each_pane_from_its_sidebar_and_closes(mtm: MainThreadMarker) {
    let window = open(mtm);
    let ids = pane_ids(&window);
    assert_eq!(ids.len(), 9, "{ids:?}");
    for id in &ids {
        let title = show_pane(mtm, &window, id);
        assert_eq!(window.title().to_string(), title);
        assert_eq!(marked(&window), Some(id.clone()));
    }
    crate::menu::perform(Action::Settings);
    settle();
    assert_eq!(
        window.title().to_string(),
        show_pane(mtm, &window, "keys"),
        "Settings again keeps the pane"
    );
    let before = config_text();
    close(&window, &before);
    assert!(settings_window(mtm).is_none());
    let window = open(mtm);
    assert_eq!(
        marked(&window).as_deref(),
        Some("keys"),
        "it opens on the pane shown last"
    );
    close(&window, &before);
}

fn every_switch_writes_its_setting_and_takes_it_back(mtm: MainThreadMarker) {
    let before = config_text();
    let original = app().config();
    let window = open(mtm);
    let mut toggled = 0;
    for id in pane_ids(&window) {
        show_pane(mtm, &window, &id);
        for switch in controls::<NSSwitch>(&content(&window)) {
            let name = switch
                .accessibilityLabel()
                .map(|name| name.to_string())
                .unwrap_or_default();
            let was = switch.state();
            let text = config_text();
            switch.setState(if was == NSControlStateValueOn {
                NSControlStateValueOff
            } else {
                NSControlStateValueOn
            });
            send(mtm, &switch);
            settle();
            assert_ne!(config_text(), text, "{id}: {name} wrote nothing");
            assert_ne!(switch.state(), was, "{id}: {name} shows what it wrote");
            switch.setState(was);
            send(mtm, &switch);
            settle();
            assert_eq!(switch.state(), was);
            toggled += 1;
        }
    }
    assert!(toggled > 20, "only {toggled} switches");
    assert!(*app().config() == *original, "the settings are back as they were");
    close(&window, &before);
}

fn every_pop_up_writes_its_choice_and_takes_it_back(mtm: MainThreadMarker) {
    let before = config_text();
    let original = app().config();
    let window = open(mtm);
    let mut chosen = 0;
    for id in pane_ids(&window) {
        show_pane(mtm, &window, &id);
        for popup in controls::<NSPopUpButton>(&content(&window)) {
            let count = popup.numberOfItems();
            if count < 2 {
                continue;
            }
            let was = popup.indexOfSelectedItem();
            let other = (was + 1) % count;
            popup.selectItemAtIndex(other);
            send(mtm, &popup);
            settle();
            assert_eq!(
                popup.indexOfSelectedItem(),
                other,
                "{id}: the pop-up shows what it wrote"
            );
            popup.selectItemAtIndex(was);
            send(mtm, &popup);
            settle();
            chosen += 1;
        }
    }
    assert!(chosen >= 7, "only {chosen} pop-ups");
    assert!(*app().config() == *original, "the settings are back as they were");
    close(&window, &before);
}

fn number_fields(window: &NSWindow) -> Vec<Retained<NSTextField>> {
    controls::<NSTextField>(&content(window))
        .into_iter()
        .filter(|field| field.isEditable())
        .collect()
}

fn notice(window: &NSWindow) -> String {
    let mut texts = Vec::new();
    collect_labels(&content(window), &mut texts);
    texts
        .into_iter()
        .filter(|text| text.starts_with('⚠'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn collect_labels(view: &NSView, texts: &mut Vec<String>) {
    for sub in view.subviews().iter() {
        if let Some(label) = sub.downcast_ref::<NSTextField>()
            && !label.isHidden()
        {
            texts.push(label.stringValue().to_string());
        }
        collect_labels(&sub, texts);
    }
}

fn a_number_out_of_range_is_refused_with_a_warning(mtm: MainThreadMarker) {
    let before = config_text();
    let window = open(mtm);
    show_pane(mtm, &window, "appearance");
    let fields = number_fields(&window);
    assert!(!fields.is_empty());
    let field = &fields[0];
    field.setStringValue(&ide_ui_common::util::ns("1000"));
    send(mtm, field);
    settle();
    assert_eq!(config_text(), before, "nothing out of range is written");
    assert!(
        notice(&window).contains("1000"),
        "the warning names the number: {:?}",
        notice(&window)
    );
    close(&window, &before);
}

fn the_terminals_font_size_is_written_and_taken_up(mtm: MainThreadMarker) {
    let before = config_text();
    let terminal = window();
    let view = terminal.focused_view().expect("a session");
    let window = open(mtm);
    show_pane(mtm, &window, "window");
    let size = app().config().font.size;
    let wanted = if size == 15.0 { 16.0 } else { 15.0 };
    let field = captioned(&content(&window), "Terminal").expect("the terminal's font size");
    assert_eq!(field.stringValue().to_string(), format!("{size}"));
    field.setStringValue(&ide_ui_common::util::ns(&format!("{wanted:.0}")));
    send(mtm, &field);
    settle();
    assert_eq!(app().config().font.size, wanted);
    assert!(
        config_text().contains(&format!("size = {wanted:.0}")),
        "{}",
        config_text()
    );
    assert_eq!(view.font_size(), wanted, "the open session takes the new size");
    close(&window, &before);
    assert_eq!(view.font_size(), size);
}

/// The editable field a row titles `caption`, as VoiceOver finds it.
fn captioned(view: &NSView, caption: &str) -> Option<Retained<NSTextField>> {
    controls_all::<NSTextField>(view).into_iter().find(|field| {
        field.isEditable()
            && field
                .accessibilityTitleUIElement()
                .and_then(|title| title.downcast::<NSTextField>().ok())
                .is_some_and(|title| title.stringValue().to_string() == caption)
    })
}

fn a_change_of_the_file_shows_in_the_window(mtm: MainThreadMarker) {
    let before = config_text();
    let window = open(mtm);
    show_pane(mtm, &window, "appearance");
    let blink = || {
        controls::<NSSwitch>(&content(&window))
            .into_iter()
            .find(|switch| {
                switch
                    .accessibilityLabel()
                    .is_some_and(|name| name.to_string() == "Blinken")
            })
            .expect("the cursor's blink switch")
    };
    let on = app().config().cursor.blink;
    std::fs::write(&app().config_path, format!("{before}\n[cursor]\nblink = {}\n", !on)).expect("the settings file");
    crate::state::reload();
    settle();
    assert_eq!(blink().state() == NSControlStateValueOn, !on);
    let fine = notice(&window);
    std::fs::write(&app().config_path, format!("{before}\n[cursor]\nblink = [\n")).expect("the settings file");
    crate::state::reload();
    settle();
    let warned = notice(&window);
    assert!(
        warned.len() > fine.len(),
        "the window warns of the broken file: {warned}"
    );
    assert_eq!(app().config().cursor.blink, !on, "the settings in force stay");
    close(&window, &before);
    assert_eq!(app().config().cursor.blink, on);
}

fn a_profile_is_added_from_the_profiles_pane(mtm: MainThreadMarker) {
    let before = config_text();
    let window = open(mtm);
    show_pane(mtm, &window, "profiles");
    let count = app().config().profiles.len();
    let add = buttons_with_action(&content(&window), sel!(termSettingsAddProfile:));
    let add = add.first().expect("the add button");
    send(mtm, add);
    settle();
    let profiles = app().config().profiles.clone();
    assert_eq!(profiles.len(), count + 1, "{}", notice(&window));
    let added = profiles.last().expect("the new profile");
    assert!(config_text().contains(&added.name), "{}", config_text());
    send(mtm, add);
    settle();
    let names: Vec<String> = app()
        .config()
        .profiles
        .iter()
        .map(|profile| profile.name.clone())
        .collect();
    assert_eq!(names.len(), count + 2);
    assert_ne!(
        names[count],
        names[count + 1],
        "a second new profile gets a name of its own"
    );
    close(&window, &before);
}

fn buttons_with_action(view: &NSView, action: Sel) -> Vec<Retained<NSButton>> {
    let mut found = Vec::new();
    for sub in view.subviews().iter() {
        found.extend(buttons_with_action(&sub, action));
        if let Ok(button) = sub.downcast::<NSButton>()
            && button.action() == Some(action)
        {
            found.push(button);
        }
    }
    found
}

fn a_shortcut_is_recorded_until_the_pane_changes(mtm: MainThreadMarker) {
    let before = config_text();
    let window = open(mtm);
    show_pane(mtm, &window, "keys");
    let record = buttons_with_action(&content(&window), sel!(termSettingsRecord:));
    assert!(record.len() > 20, "a record button per action");
    send(mtm, &record[0]);
    settle();
    let waiting = |window: &NSWindow| {
        controls_all::<NSTextField>(&content(window)).iter().any(|field| {
            field
                .placeholderString()
                .is_some_and(|text| text.to_string() == "Kürzel drücken …")
        })
    };
    assert!(waiting(&window));
    show_pane(mtm, &window, "window");
    show_pane(mtm, &window, "keys");
    assert!(!waiting(&window), "showing another pane stops recording");
    close(&window, &before);
}

fn controls_all<T: Message + DowncastTarget>(view: &NSView) -> Vec<Retained<T>> {
    let mut found = Vec::new();
    for sub in view.subviews().iter() {
        found.extend(controls_all::<T>(&sub));
        if let Ok(control) = sub.downcast::<T>() {
            found.push(control);
        }
    }
    found
}
