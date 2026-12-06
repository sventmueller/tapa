use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DowncastTarget, MainThreadMarker, Message, sel};
use objc2_app_kit::{
    NSApplication, NSButton, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSPopUpButton, NSTextField,
    NSView, NSWindow,
};
use term_config::Action;

use crate::state::app;

use super::support::{config_text, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(the_settings_window_shows_each_pane_from_its_toolbar_and_closes),
        test!(every_checkbox_writes_its_setting_and_takes_it_back),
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

fn show_pane(mtm: MainThreadMarker, window: &NSWindow, id: &str) -> String {
    let toolbar = window.toolbar().expect("a toolbar");
    let item = toolbar
        .items()
        .iter()
        .find(|item| item.itemIdentifier().to_string() == id)
        .unwrap_or_else(|| panic!("no pane {id}"));
    send_from(mtm, item.action().expect("an action"), item.target().as_deref(), &item);
    settle();
    item.label().to_string()
}

fn pane_ids(window: &NSWindow) -> Vec<String> {
    let toolbar = window.toolbar().expect("a toolbar");
    toolbar
        .items()
        .iter()
        .map(|item| item.itemIdentifier().to_string())
        .collect()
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

fn the_settings_window_shows_each_pane_from_its_toolbar_and_closes(mtm: MainThreadMarker) {
    let window = open(mtm);
    let ids = pane_ids(&window);
    assert_eq!(ids.len(), 11, "{ids:?}");
    for id in &ids {
        let title = show_pane(mtm, &window, id);
        assert_eq!(window.title().to_string(), title);
        assert_eq!(
            window
                .toolbar()
                .and_then(|bar| bar.selectedItemIdentifier())
                .map(|id| id.to_string()),
            Some(id.clone())
        );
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
        window
            .toolbar()
            .and_then(|bar| bar.selectedItemIdentifier())
            .map(|id| id.to_string())
            .as_deref(),
        Some("keys"),
        "it opens on the pane shown last"
    );
    close(&window, &before);
}

fn every_checkbox_writes_its_setting_and_takes_it_back(mtm: MainThreadMarker) {
    let before = config_text();
    let original = app().config();
    let window = open(mtm);
    let mut toggled = 0;
    for id in pane_ids(&window) {
        show_pane(mtm, &window, &id);
        let checkboxes = controls::<NSButton>(&content(&window))
            .into_iter()
            .filter(|button| button.downcast_ref::<NSPopUpButton>().is_none());
        for button in checkboxes {
            let was = button.state();
            let text = config_text();
            button.setState(if was == NSControlStateValueOn {
                NSControlStateValueOff
            } else {
                NSControlStateValueOn
            });
            send(mtm, &button);
            settle();
            assert_ne!(config_text(), text, "{id}: {} wrote nothing", button.title());
            assert_ne!(button.state(), was, "{id}: {} shows what it wrote", button.title());
            button.setState(was);
            send(mtm, &button);
            settle();
            assert_eq!(button.state(), was);
            toggled += 1;
        }
    }
    assert!(toggled > 20, "only {toggled} checkboxes");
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
    assert!(chosen > 10, "only {chosen} pop-ups");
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
    show_pane(mtm, &window, "font");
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

fn captioned(view: &NSView, caption: &str) -> Option<Retained<NSTextField>> {
    for sub in view.subviews().iter() {
        if let Some(row) = sub.downcast_ref::<objc2_app_kit::NSStackView>() {
            let fields: Vec<Retained<NSTextField>> = row
                .arrangedSubviews()
                .iter()
                .filter_map(|view| view.downcast::<NSTextField>().ok())
                .collect();
            if fields
                .iter()
                .any(|label| !label.isEditable() && label.stringValue().to_string() == caption)
            {
                return fields.into_iter().find(|field| field.isEditable());
            }
        }
        if let Some(found) = captioned(&sub, caption) {
            return Some(found);
        }
    }
    None
}

fn a_change_of_the_file_shows_in_the_window(mtm: MainThreadMarker) {
    let before = config_text();
    let window = open(mtm);
    show_pane(mtm, &window, "cursor");
    let blink = || {
        controls::<NSButton>(&content(&window))
            .into_iter()
            .find(|button| button.title().to_string() == "Blinken")
            .expect("the cursor's blink checkbox")
    };
    let on = app().config().cursor.blink;
    std::fs::write(&app().config_path, format!("{before}\n[cursor]\nblink = {}\n", !on)).expect("the settings file");
    crate::state::reload();
    settle();
    assert_eq!(blink().state() == NSControlStateValueOn, !on);
    std::fs::write(&app().config_path, format!("{before}\n[cursor]\nblink = [\n")).expect("the settings file");
    crate::state::reload();
    settle();
    assert!(
        notice(&window).contains("TOML") || !notice(&window).is_empty(),
        "the window warns of the broken file"
    );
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
