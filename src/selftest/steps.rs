//! The self-test's steps for the palette, copy mode, the input field, the keyboard, the pasteboard and the cells of
//! the terminal in front.

use super::basic::{folder, front, number, view};
use crate::selftest::fail;
use crate::state::app;

pub(super) fn palette(query: &str) {
    let (query, go) = query.strip_suffix("\\n").map_or((query, false), |query| (query, true));
    let found = ide_ui_terminal::palette::drive(query, go);
    if found.is_empty() {
        fail(format!("the palette found nothing for {query:?}"));
    }
    say!("palette {query:?}: {:?}", &found[..found.len().min(5)]);
}

pub(super) fn copy(keys: &str) {
    if let Some(view) = view("copy") {
        say!("copy {keys:?}: {}", view.copy_keys(keys));
    }
}

pub(super) fn field_icon(name: &str) {
    if let Some(window) = front("fieldicon") {
        say!("fieldicon {name}: {}", window.probe().field_switch());
    }
}

pub(super) fn field_vim(keys: &str) {
    if let Some(view) = view("fieldvim") {
        say!("fieldvim {keys:?}: {}", view.field_vim_keys(keys));
    }
}

pub(super) fn blocks(name: &str) {
    if let Some(view) = view("blocks") {
        say!("blocks {name}: {}", view.blocks_report());
    }
}

pub(super) fn click(cell: &str) {
    let (line, column) = cell.split_once('.').unwrap_or((cell, "0"));
    let (Some(line), Some(column)) = (number("click", line), number("click", column)) else {
        return;
    };
    if let Some(view) = view("click") {
        say!(
            "click {cell}: moved {}",
            view.click_at(ide_terminal::Point { line, column })
        );
    }
}

pub(super) fn paste(text: &str) {
    let text = text.replace("\\n", "\n").replace("\\e", "\x1b");
    if let Some(view) = view("paste") {
        say!("paste {text:?}: sheet {}", view.paste_text_for_selftest(&text));
    }
}

pub(super) fn sheet(answer: &str) {
    if !matches!(answer, "accept" | "cancel") {
        return fail(format!("sheet:{answer} is not accept or cancel"));
    }
    if let Some(view) = view("sheet") {
        say!("sheet {answer}: {}", view.answer_sheet(answer == "accept"));
    }
}

pub(super) fn secure(name: &str) {
    say!(
        "secure {name}: manual {} on {} system {}",
        ide_ui_terminal::secure::manual(),
        ide_ui_terminal::secure::active(),
        ide_ui_terminal::secure::system_active()
    );
}

pub(super) fn clipboard(name: &str) {
    let text = objc2_app_kit::NSPasteboard::generalPasteboard()
        .stringForType(ide_ui_terminal_render::constant!(objc2_app_kit::NSPasteboardTypeString))
        .map(|text| text.to_string());
    say!("clipboard {name}: {text:?}");
}

pub(super) fn double_click(cell: &str) {
    let Some(view) = view("doubleclick") else { return };
    match &cells(cell)[..] {
        [point] => say!("doubleclick {cell}: {:?}", view.double_click_at(*point)),
        _ => fail(format!("doubleclick needs <line>:<column>, not {cell}")),
    }
}

pub(super) fn block_select(corners: &str) {
    let Some(view) = view("blockselect") else { return };
    match &cells(corners)[..] {
        [from, to] => say!("blockselect {corners}: {:?}", view.block_select(*from, *to)),
        _ => fail(format!(
            "blockselect needs <line>:<column>:<line>:<column>, not {corners}"
        )),
    }
}

pub(super) fn scrollbar(name: &str) {
    if let Some(view) = view("scrollbar") {
        say!("scrollbar {name}: {}", view.scrollbar_state());
    }
}

pub(super) fn rich_clipboard(name: &str) {
    let pasteboard = objc2_app_kit::NSPasteboard::generalPasteboard();
    let rtf = pasteboard
        .dataForType(ide_ui_terminal_render::constant!(objc2_app_kit::NSPasteboardTypeRTF))
        .map(|data| data.len());
    let html = pasteboard
        .stringForType(ide_ui_terminal_render::constant!(objc2_app_kit::NSPasteboardTypeHTML))
        .map(|html| html.to_string());
    say!("richclip {name}: rtf {rtf:?} bytes, html {html:?}");
}

pub(super) fn field_menu(steps: &str) {
    let Some(steps) = number("fieldmenu", steps) else {
        return;
    };
    if let Some(view) = view("fieldmenu") {
        view.menu_drive(steps);
        let entries = view
            .menu_entries()
            .map(|entries| entries.into_iter().take(6).collect::<Vec<_>>());
        say!("fieldmenu {steps}: {entries:?} field {:?}", view.field_contents());
    }
}

pub(super) fn field_parts(name: &str) {
    if let Some(view) = view("fieldparts") {
        say!("fieldparts {name}: {}", view.field_parts().join(" "));
    }
}

pub(super) fn raw_tint(name: &str) {
    if let Some(view) = view("rawtint") {
        say!("rawtint {name}: {}", view.raw_tint_parts().join(" "));
    }
}

pub(super) fn raw_ghost(name: &str) {
    if let Some(view) = view("rawghost") {
        say!("rawghost {name}: {}", view.raw_suggestion());
    }
}

pub(super) fn view_picture_step(name: &str) {
    if let Some(view) = view("viewpicture") {
        view_picture(&view, &folder().join(format!("{name}.png")));
    }
}

pub(super) fn picture(name: &str) {
    let settings = crate::settings::ns_window();
    match settings.or_else(|| app().front().and_then(|window| window.front_ns_window())) {
        Some(window) => super::menus::picture(&window, &folder().join(format!("{name}.png"))),
        None => fail(format!("no window for picture:{name}")),
    }
}

pub(super) fn responder(name: &str) {
    let view = app().front().and_then(|window| window.focused_view());
    let responder = app()
        .front()
        .and_then(|window| window.front_ns_window())
        .and_then(|window| window.firstResponder());
    let class = responder.map_or_else(
        || "none".to_string(),
        |responder| responder.class().name().to_string_lossy().into_owned(),
    );
    let field = view.map(|view| view.field_contents());
    say!("responder {name}: {class}, field {field:?}");
}

pub(super) fn keys(text: &str) {
    let text = text.replace("\\n", "\r");
    let Some(window) = app().front().and_then(|window| window.front_ns_window()) else {
        return fail("no window for keys");
    };
    for c in text.chars() {
        let event = objc2_app_kit::NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            objc2_app_kit::NSEventType::KeyDown,
            objc2_foundation::NSPoint::ZERO,
            objc2_app_kit::NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            &ide_ui_common::util::ns(&c.to_string()),
            &ide_ui_common::util::ns(&c.to_string()),
            false,
            0,
        );
        if let Some(event) = event {
            window.sendEvent(&event);
        }
    }
}

pub(super) fn frames(name: &str) {
    let Some(window) = front("frames") else { return };
    let views: Vec<String> = window
        .tabs()
        .iter()
        .filter_map(|tab| tab.terminal().map(|terminal| terminal.panes.sessions()))
        .flatten()
        .filter_map(ide_ui_terminal::find)
        .map(|view| {
            let shown = if view.isHiddenOrHasHiddenAncestor()
                || !view.window().is_some_and(|w| ide_ui_common::util::window_in_front(&w))
            {
                "hidden"
            } else {
                "shown"
            };
            format!("{} {shown} {}", view.id(), view.frames_taken())
        })
        .collect();
    say!("frames {name}: {}", views.join(", "));
}

pub(super) fn appearance(name: &str) {
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAccessibilityHighContrastAqua, NSAppearanceNameAccessibilityHighContrastDarkAqua,
        NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    };
    let Some(mtm) = objc2::MainThreadMarker::new() else {
        return;
    };
    let wanted = match name {
        "light" => Some(ide_ui_terminal_render::constant!(NSAppearanceNameAqua)),
        "dark" => Some(ide_ui_terminal_render::constant!(NSAppearanceNameDarkAqua)),
        "light-contrast" => Some(ide_ui_terminal_render::constant!(
            NSAppearanceNameAccessibilityHighContrastAqua
        )),
        "dark-contrast" => Some(ide_ui_terminal_render::constant!(
            NSAppearanceNameAccessibilityHighContrastDarkAqua
        )),
        "system" => None,
        other => return fail(format!("no appearance {other}")),
    };
    let appearance = wanted.and_then(NSAppearance::appearanceNamed);
    objc2_app_kit::NSApplication::sharedApplication(mtm).setAppearance(appearance.as_deref());
    say!("appearance {name}");
}

fn cells(text: &str) -> Vec<ide_terminal::Point> {
    let numbers: Vec<usize> = text.split(':').filter_map(|part| part.parse().ok()).collect();
    let (pairs, _) = numbers.as_chunks::<2>();
    pairs
        .iter()
        .map(|&[line, column]| ide_terminal::Point { line, column })
        .collect()
}

pub(super) fn view_picture(view: &objc2_app_kit::NSView, path: &std::path::Path) {
    use objc2_app_kit::NSBitmapImageFileType;
    let bounds = view.bounds();
    let Some(bitmap) = view.bitmapImageRepForCachingDisplayInRect(bounds) else {
        return;
    };
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    // SAFETY: An empty dictionary of properties, which PNG needs none of.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new())
    };
    let written = png.is_some_and(|png| std::fs::write(path, png.to_vec()).is_ok());
    say!("view picture {}: {written}", path.display());
}

pub(super) fn key(name: &str) {
    use objc2_app_kit::NSEventModifierFlags as Flags;
    let arrow = Flags::NumericPad | Flags::Function;
    let (code, character, flags): (u16, char, Flags) = match name {
        "right" => (124, '\u{f703}', arrow),
        "ctrl-right" => (124, '\u{f703}', arrow | Flags::Control),
        "left" => (123, '\u{f702}', arrow),
        "down" => (125, '\u{f701}', arrow),
        "up" => (126, '\u{f700}', arrow),
        "tab" => (48, '\t', Flags::empty()),
        "shift-tab" => (48, '\u{19}', Flags::Shift),
        "return" => (36, '\r', Flags::empty()),
        "escape" => (53, '\u{1b}', Flags::empty()),
        "ctrl-c" => (8, 'c', Flags::Control),
        "ctrl-f" => (3, 'f', Flags::Control),
        "ctrl-e" => (14, 'e', Flags::Control),
        "ctrl-space" => (49, ' ', Flags::Control),
        _ => {
            return fail(format!("no key {name}"));
        }
    };
    let Some(window) = app().front().and_then(|window| window.front_ns_window()) else {
        return fail(format!("no window for key:{name}"));
    };
    let plain = ide_ui_common::util::ns(&character.to_string());
    let typed = if flags.contains(Flags::Control) {
        ide_ui_common::util::ns(
            &char::from_u32(u32::from(character) & 0x1f)
                .unwrap_or(character)
                .to_string(),
        )
    } else {
        plain.clone()
    };
    let event = objc2_app_kit::NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        objc2_app_kit::NSEventType::KeyDown,
        objc2_foundation::NSPoint::ZERO,
        flags,
        0.0,
        window.windowNumber(),
        None,
        &typed,
        &plain,
        false,
        code,
    );
    if let Some(event) = event {
        window.sendEvent(&event);
    }
}
