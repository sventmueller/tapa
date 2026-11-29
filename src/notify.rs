//! System notifications (F63) for what programs announce with OSC 9, OSC 777 or kitty's OSC 99 (F225) and agents
//! report while their tab is not in front; a click on one brings the session or the agent's tab forward. For OSC 99 a
//! click, a button and the closing are also reported back to the program where it asked for that.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSSet, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification, UNNotificationAction,
    UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
    UNNotificationDefaultActionIdentifier, UNNotificationDismissActionIdentifier, UNNotificationInterruptionLevel,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse, UNNotificationSettings,
    UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use term_base::guarded;
use term_session::event::{Notification, Urgency};
use term_ui::kit::ns;

/// What starts the identifier of a session's notification; one per session, so a new one replaces the last.
const PREFIX: &str = "session-";
/// What starts the identifier of an agent tab's notification, followed by its workspace and its key.
const AGENT_PREFIX: &str = "agent-";
/// What starts the identifier of a button's action, followed by its number from 1.
const BUTTON_PREFIX: &str = "button-";

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Delegate` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "TermNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let shown = guarded(UNNotificationPresentationOptions::empty(), || {
                UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound
            });
            completion.call((shown,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &DynBlock<dyn Fn()>,
        ) {
            guarded((), || {
                let identifier = response.notification().request().identifier().to_string();
                let action = response.actionIdentifier().to_string();
                if let Some(view) = view_of(&identifier) {
                    term_base::main_soon(move || responded(view, &identifier, &action));
                } else if let Some((workspace, key)) = agent_of(&identifier) {
                    term_base::main_soon(move || crate::agent::bring_forward(workspace, &key));
                }
            });
            completion.call(());
        }
    }
);

thread_local! {
    static CENTER: OnceCell<Option<(Retained<UNUserNotificationCenter>, Retained<Delegate>)>> =
        const { OnceCell::new() };
    static ASKED: Cell<bool> = const { Cell::new(false) };
    /// What OSC 99 asked of the notifications shown, by identifier, until they close.
    static SHOWN: RefCell<HashMap<String, Asked>> = RefCell::new(HashMap::new());
    /// The categories registered so far, as registering replaces all of them.
    static CATEGORIES: RefCell<Vec<Retained<UNNotificationCategory>>> = const { RefCell::new(Vec::new()) };
    /// Numbers notifications of OSC 99 without an identifier apart.
    static ANONYMOUS: Cell<u64> = const { Cell::new(0) };
}

/// What a program asked of a notification of OSC 99 it showed.
#[derive(Debug, Clone)]
struct Asked {
    view: u64,
    /// The program's identifier, `0` where it gave none, as answers carry it.
    id: String,
    focus: bool,
    report: bool,
    report_close: bool,
}

/// The most notifications whose answers are kept.
const MOST_SHOWN: usize = 256;

/// The notification center with its delegate set, unless the app runs outside a bundle, where it has none.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    CENTER.with(|cell| {
        cell.get_or_init(|| {
            // `currentNotificationCenter` raises an exception in a process without a bundle identifier.
            NSBundle::mainBundle().bundleIdentifier()?;
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let delegate: Retained<Delegate> = {
                let this = Delegate::alloc().set_ivars(());
                // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
                unsafe { msg_send![super(this), init] }
            };
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            Some((center, delegate))
        })
        .as_ref()
        .map(|(center, _)| center.clone())
    })
}

/// Shows `notification` from session `view` as a system notification, titled `heading` where it has no title.
pub(crate) fn post(view: u64, notification: &Notification, heading: &str) {
    let (title, body) = parts(notification, heading);
    let kitty = notification.id.is_some() || notification.report || !notification.buttons.is_empty();
    let identifier = match &notification.id {
        Some(id) => format!("{PREFIX}{view}:{id}"),
        None if kitty || notification.report_close || notification.expire_ms.is_some() => {
            let number = ANONYMOUS.with(|n| n.replace(n.get() + 1));
            format!("{PREFIX}{view}:#{number}")
        }
        None => format!("{PREFIX}{view}"),
    };
    let asked = Asked {
        view,
        id: notification.id.clone().unwrap_or_else(|| "0".into()),
        focus: notification.focus,
        report: notification.report,
        report_close: notification.report_close,
    };
    let category = category(&notification.buttons, notification.report_close);
    let look = Look {
        silent: notification.silent,
        urgency: notification.urgency,
        category: category.as_deref(),
    };
    show(&identifier, &title, &body, &look);
    SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        if shown.len() >= MOST_SHOWN {
            shown.clear();
        }
        shown.insert(identifier.clone(), asked);
    });
    if let Some(ms) = notification.expire_ms {
        term_base::main_after(std::time::Duration::from_millis(u64::from(ms)), move || {
            guarded((), || close_shown(&identifier));
        });
    }
}

/// Closes the notification of OSC 99 that session `view` showed under `id`.
pub(crate) fn close(view: u64, id: &str) {
    close_shown(&format!("{PREFIX}{view}:{id}"));
}

/// Takes notification `identifier` away, telling its program where it asked for that.
fn close_shown(identifier: &str) {
    if let Some(center) = center() {
        let identifiers = NSArray::from_retained_slice(&[ns(identifier)]);
        center.removeDeliveredNotificationsWithIdentifiers(&identifiers);
        center.removePendingNotificationRequestsWithIdentifiers(&identifiers);
    }
    if let Some(asked) = SHOWN.with(|shown| shown.borrow_mut().remove(identifier))
        && asked.report_close
    {
        answer(asked.view, &format!("\x1b]99;i={}:p=close;\x1b\\", asked.id));
    }
}

/// Answers which notifications of session `view` still show, as OSC 99 `p=alive` asked under `query`.
pub(crate) fn alive(view: u64, query: String) {
    let Some(center) = center() else {
        answer(view, &format!("\x1b]99;i={query}:p=alive;\x1b\\"));
        return;
    };
    let prefix = format!("{PREFIX}{view}:");
    let delivered = RcBlock::new(move |notifications: std::ptr::NonNull<NSArray<UNNotification>>| {
        // SAFETY: The center hands a live array for the duration of the call.
        let notifications = unsafe { notifications.as_ref() };
        let ids: Vec<String> = notifications
            .iter()
            .map(|notification| notification.request().identifier().to_string())
            .filter_map(|identifier| identifier.strip_prefix(&prefix).map(str::to_string))
            .filter(|id| !id.starts_with('#'))
            .collect();
        let reply = format!("\x1b]99;i={query}:p=alive;{}\x1b\\", ids.join(","));
        term_base::main_soon(move || answer(view, &reply));
    });
    center.getDeliveredNotificationsWithCompletionHandler(&delivered);
}

/// The user clicked notification `identifier` of session `view`, or one of its buttons, or dismissed it.
fn responded(view: u64, identifier: &str, action: &str) {
    let asked = SHOWN.with(|shown| shown.borrow().get(identifier).cloned());
    // SAFETY: UserNotifications sets its exported identifiers when it loads and never changes them.
    let (default, dismiss) = unsafe {
        (
            UNNotificationDefaultActionIdentifier,
            UNNotificationDismissActionIdentifier,
        )
    };
    let Some(asked) = asked else {
        if action == default.to_string() {
            crate::switcher::bring_forward(view);
        }
        return;
    };
    if action == dismiss.to_string() {
        close_shown(identifier);
        return;
    }
    let button = action.strip_prefix(BUTTON_PREFIX).unwrap_or_default();
    if asked.report {
        answer(view, &format!("\x1b]99;i={};{button}\x1b\\", asked.id));
    }
    if asked.focus && button.is_empty() {
        crate::switcher::bring_forward(view);
    }
    close_shown(identifier);
}

/// Writes `reply` to the program of session `view`.
fn answer(view: u64, reply: &str) {
    if let Some(view) = term_ui::find(view) {
        let bytes = reply.as_bytes().to_vec();
        view.with_session(move |session| session.write(bytes));
    }
}

/// The category that gives a notification its buttons and has macOS report its dismissal, registered once.
fn category(buttons: &[String], report_close: bool) -> Option<String> {
    if buttons.is_empty() && !report_close {
        return None;
    }
    let identifier = format!("osc99:{}:{}", u8::from(report_close), buttons.join("\u{2028}"));
    CATEGORIES.with(|categories| {
        let mut categories = categories.borrow_mut();
        if categories
            .iter()
            .any(|known| known.identifier().to_string() == identifier)
        {
            return;
        }
        let actions: Vec<Retained<UNNotificationAction>> = buttons
            .iter()
            .enumerate()
            .map(|(index, title)| {
                UNNotificationAction::actionWithIdentifier_title_options(
                    &ns(&format!("{BUTTON_PREFIX}{}", index + 1)),
                    &ns(title),
                    UNNotificationActionOptions::empty(),
                )
            })
            .collect();
        let options = if report_close {
            UNNotificationCategoryOptions::CustomDismissAction
        } else {
            UNNotificationCategoryOptions::empty()
        };
        let none: Retained<NSArray<NSString>> = NSArray::new();
        categories.push(
            UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                &ns(&identifier),
                &NSArray::from_retained_slice(&actions),
                &none,
                options,
            ),
        );
        if let Some(center) = center() {
            center.setNotificationCategories(&NSSet::from_retained_slice(&categories));
        }
    });
    Some(identifier)
}

/// How a notification comes: with or without sound, how urgent, with which category.
struct Look<'a> {
    silent: bool,
    urgency: Urgency,
    category: Option<&'a str>,
}

/// Shows what the agent tab `key` of workspace `workspace` tells the user who looks elsewhere.
pub(crate) fn post_agent(workspace: u64, key: &str, title: &str, body: &str) {
    let look = Look {
        silent: false,
        urgency: Urgency::Normal,
        category: None,
    };
    show(&format!("{AGENT_PREFIX}{workspace}-{key}"), title, body, &look);
}

/// Shows a notification under `identifier`, which replaces the one shown under it before.
fn show(identifier: &str, title: &str, body: &str, look: &Look<'_>) {
    let Some(center) = center() else { return };
    if !ASKED.replace(true) {
        let answered = RcBlock::new(|granted: Bool, _error: *mut NSError| {
            if !granted.as_bool() {
                term_base::diag::report("showing notifications", "macOS does not allow them for this app");
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &answered,
        );
    }
    let content = UNMutableNotificationContent::new();
    content.setTitle(&ns(title));
    content.setBody(&ns(body));
    if !look.silent && look.urgency != Urgency::Low {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    content.setInterruptionLevel(match look.urgency {
        Urgency::Low => UNNotificationInterruptionLevel::Passive,
        Urgency::Normal | Urgency::Critical => UNNotificationInterruptionLevel::Active,
    });
    if let Some(category) = look.category {
        content.setCategoryIdentifier(&ns(category));
    }
    content.setThreadIdentifier(&ns(identifier));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&ns(identifier), &content, None);
    // A notification macOS refuses, as for an app it does not allow them, closes at once, so a program waiting for
    // it to close, such as `kitten notify -w`, learns so.
    let refused = identifier.to_string();
    let added = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: The center passes either null or an error it keeps alive for the call.
        if let Some(error) = unsafe { error.as_ref() } {
            term_base::diag::report("showing a notification", error.localizedDescription());
            let identifier = refused.clone();
            term_base::main_soon(move || guarded((), || close_shown(&identifier)));
        }
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
    // macOS takes a notification it may not show without an error and drops it.
    let dropped = identifier.to_string();
    let checked = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: The center hands live settings for the duration of the call.
        let settings = unsafe { settings.as_ref() };
        if settings.authorizationStatus() == UNAuthorizationStatus::Denied {
            term_base::diag::report(
                "showing a notification",
                "macOS does not allow notifications for this app",
            );
            let identifier = dropped.clone();
            term_base::main_soon(move || guarded((), || close_shown(&identifier)));
        }
    });
    center.getNotificationSettingsWithCompletionHandler(&checked);
}

/// The notification's title and text: its own title, else `heading`; with no text, the title alone as the text.
fn parts(notification: &Notification, heading: &str) -> (String, String) {
    let title = notification.title.clone().unwrap_or_else(|| heading.to_string());
    if notification.body.is_empty() {
        return (heading.to_string(), title);
    }
    (title, notification.body.clone())
}

/// What the sidebar shows of `notification`.
pub(crate) fn summary(notification: &Notification) -> String {
    match &notification.title {
        Some(title) if !notification.body.is_empty() => format!("{title}: {}", notification.body),
        Some(title) => title.clone(),
        None => notification.body.clone(),
    }
}

/// The session a notification's identifier names: `session-<view>`, or `session-<view>:<id>` for OSC 99.
fn view_of(identifier: &str) -> Option<u64> {
    let rest = identifier.strip_prefix(PREFIX)?;
    rest.split_once(':').map_or(rest, |(view, _)| view).parse().ok()
}

/// The workspace and the agent tab's key an agent's notification identifier names.
fn agent_of(identifier: &str) -> Option<(u64, String)> {
    let (workspace, key) = identifier.strip_prefix(AGENT_PREFIX)?.split_once('-')?;
    Some((workspace.parse().ok()?, key.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(title: Option<&str>, body: &str) -> Notification {
        Notification {
            title: title.map(str::to_string),
            body: body.into(),
            ..Notification::default()
        }
    }

    #[test]
    fn a_notification_without_title_takes_the_tabs_heading() {
        let parts = |title, body| parts(&notification(title, body), "~/Repos/tapa");
        assert_eq!(parts(None, "Build done"), ("~/Repos/tapa".into(), "Build done".into()));
        assert_eq!(parts(Some("cargo"), "3 failed"), ("cargo".into(), "3 failed".into()));
        assert_eq!(parts(Some("Done"), ""), ("~/Repos/tapa".into(), "Done".into()));
    }

    #[test]
    fn the_sidebar_shows_title_and_text_in_one_line() {
        assert_eq!(summary(&notification(Some("cargo"), "3 failed")), "cargo: 3 failed");
        assert_eq!(summary(&notification(Some("Done"), "")), "Done");
        assert_eq!(summary(&notification(None, "Build done")), "Build done");
    }

    #[test]
    fn the_identifier_names_the_session() {
        assert_eq!(view_of(&format!("{PREFIX}42")), Some(42));
        assert_eq!(view_of(&format!("{PREFIX}42:build-1")), Some(42));
        assert_eq!(view_of(&format!("{PREFIX}42:#3")), Some(42));
        assert_eq!(view_of("other-42"), None);
        assert_eq!(agent_of("agent-7-agent:3"), Some((7, "agent:3".into())));
        assert_eq!(agent_of(&format!("{PREFIX}42")), None);
    }
}
