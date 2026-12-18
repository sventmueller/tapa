use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ide_document::Charset;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;
use term_config::Action;

use crate::menu::perform;
use crate::window::stale_press::{release_of, retargeted};

use super::support::{until, window};
use super::{Test, settle, test};

pub(super) fn tests() -> Vec<Test> {
    vec![
        test!(a_press_on_a_tab_behind_goes_to_the_tab_in_front_with_its_release),
        test!(the_program_that_holds_a_port_is_named_on_the_main_thread),
        test!(the_encoding_chosen_for_a_file_stays_until_it_is_forgotten),
        test!(quitting_waits_until_unsent_prompts_are_kept),
    ]
}

fn press(number: isize) -> objc2::rc::Retained<NSEvent> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDown,
        NSPoint::new(20.0, 20.0),
        NSEventModifierFlags::empty(),
        0.0,
        number,
        None,
        0,
        2,
        1.0,
    )
    .expect("a mouse event")
}

fn a_press_on_a_tab_behind_goes_to_the_tab_in_front_with_its_release(_mtm: MainThreadMarker) {
    crate::window::watch_presses();
    crate::window::watch_presses();
    let window = window();
    perform(Action::NewTab);
    settle();
    let workspace = window.selected_workspace().expect("a workspace");
    let windows = window.workspace_ns_windows(workspace.id);
    assert_eq!(windows.len(), 2, "each tab has its window");
    let front = windows[0]
        .tabGroup()
        .and_then(|group| group.selectedWindow())
        .expect("a tab in front");
    let behind = windows
        .iter()
        .find(|window| !std::ptr::eq(&***window, &*front))
        .expect("a tab behind");
    let moved = retargeted(&press(behind.windowNumber())).expect("the press moves to the tab in front");
    assert_eq!(moved.windowNumber(), front.windowNumber());
    assert_eq!(moved.clickCount(), 2, "it stays the second click of a double click");
    let release = release_of(&moved).expect("a release");
    assert_eq!(release.r#type(), NSEventType::LeftMouseUp);
    assert_eq!(release.windowNumber(), front.windowNumber());
    assert!(
        retargeted(&press(front.windowNumber())).is_none(),
        "a press on the tab in front stays"
    );
}

fn the_program_that_holds_a_port_is_named_on_the_main_thread(_mtm: MainThreadMarker) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port to listen on");
    let port = listener.local_addr().expect("its address").port();
    let answer: Rc<RefCell<Option<Option<u32>>>> = Rc::default();
    let kept = answer.clone();
    crate::port_holder::find(
        port,
        Box::new(move |holder| *kept.borrow_mut() = Some(holder.map(|holder| holder.pid))),
    );
    until("the holder of the port", || answer.borrow().is_some());
    assert_eq!(*answer.borrow(), Some(Some(std::process::id())));
}

fn the_encoding_chosen_for_a_file_stays_until_it_is_forgotten(_mtm: MainThreadMarker) {
    let path = Path::new("/tmp/appkit-tests/latin.txt");
    assert_eq!(crate::encodings::chosen(path), None);
    crate::encodings::choose(path, Some(Charset::Windows1252));
    assert_eq!(crate::encodings::chosen(path), Some(Charset::Windows1252));
    let file = crate::restore::folder().join("file-encodings.json");
    until("the choice on disk", || {
        std::fs::read_to_string(&file).is_ok_and(|text| text.contains("latin.txt"))
    });
    crate::encodings::choose(path, None);
    assert_eq!(crate::encodings::chosen(path), None);
    until("the choice gone from disk", || {
        std::fs::read_to_string(&file).is_ok_and(|text| !text.contains("latin.txt"))
    });
}

fn quitting_waits_until_unsent_prompts_are_kept(_mtm: MainThreadMarker) {
    let kept = Arc::new(AtomicBool::new(false));
    let writer = kept.clone();
    let queued = ide_core::lane::UPKEEP.try_run(move || {
        std::thread::sleep(Duration::from_millis(100));
        writer.store(true, Ordering::SeqCst);
    });
    assert!(queued.is_ok(), "the lane took the write");
    crate::agent::wait_for_outboxes();
    assert!(kept.load(Ordering::SeqCst), "the write was over before the app quits");
}
