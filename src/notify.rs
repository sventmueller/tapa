//! System notifications (F63) for OSC 9, OSC 777 and kitty's OSC 99 (F225), and for agents whose tab is not in front.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use block2::{DynBlock, RcBlock};
use ide_core::guarded;
use ide_terminal::event::{Notification, Urgency};
use ide_ui_common::util::ns;
use ide_ui_common::workspace_host::WorkspaceId;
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

/// One identifier per session, so a new notification replaces the last.
const PREFIX: &str = "session-";
const AGENT_PREFIX: &str = "agent-";
/// Followed by the button's number from 1.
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
                    ide_core::main_soon(move || responded(view, &identifier, &action));
                } else if let Some((workspace, key)) = agent_of(&identifier) {
                    ide_core::main_soon(move || crate::agent::bring_forward(workspace, &key));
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
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
    /// The categories registered so far, as registering replaces all of them.
    static CATEGORIES: RefCell<Vec<Retained<UNNotificationCategory>>> = const { RefCell::new(Vec::new()) };
    /// Counts the notifications posted, which numbers those a program gave no id too.
    static POSTED: Cell<u64> = const { Cell::new(0) };
    static ALLOWANCES: RefCell<HashMap<u64, Allowance>> = RefCell::new(HashMap::new());
}

const BURST: u32 = 3;
const EVERY: Duration = Duration::from_secs(5);
/// Those with all of their allowance back are dropped first.
const MOST_ALLOWANCES: usize = 256;

/// `BURST` at once, then one more for each `EVERY` since.
#[derive(Debug, Clone, Copy)]
struct Allowance {
    left: u32,
    since: Instant,
    dropped: u32,
}

#[derive(Debug, PartialEq, Eq)]
enum Admit {
    Show,
    Drop { first: bool },
}

impl Allowance {
    fn new(now: Instant) -> Allowance {
        Allowance {
            left: BURST,
            since: now,
            dropped: 0,
        }
    }

    fn earned(&self, now: Instant) -> u32 {
        let earned = now.saturating_duration_since(self.since).as_millis() / EVERY.as_millis();
        u32::try_from(earned).unwrap_or(u32::MAX)
    }

    fn take(&mut self, now: Instant) -> Admit {
        let earned = self.earned(now);
        if earned > 0 {
            self.left = self.left.saturating_add(earned).min(BURST);
            self.since = if self.left == BURST {
                now
            } else {
                self.since + EVERY * earned
            };
        }
        if self.left == 0 {
            self.dropped = self.dropped.saturating_add(1);
            return Admit::Drop {
                first: self.dropped == 1,
            };
        }
        self.left -= 1;
        self.dropped = 0;
        Admit::Show
    }
}

/// Spends one of the session's allowance.
fn admitted(view: u64, now: Instant) -> bool {
    let admit = ALLOWANCES.with(|allowances| {
        let mut allowances = allowances.borrow_mut();
        if allowances.len() >= MOST_ALLOWANCES && !allowances.contains_key(&view) {
            allowances.retain(|_, allowance| allowance.left.saturating_add(allowance.earned(now)) < BURST);
        }
        allowances.entry(view).or_insert_with(|| Allowance::new(now)).take(now)
    });
    if admit == (Admit::Drop { first: true }) {
        ide_core::diag::report(
            "showing a notification",
            format!("session {view} asks for more than {BURST} at once or one every {EVERY:?}; the rest are dropped"),
        );
    }
    admit == Admit::Show
}

#[derive(Debug, Clone)]
struct Asked {
    /// Tells it from the one that replaces it under the same identifier.
    number: u64,
    view: u64,
    /// `0` where the program gave none, as answers carry it.
    id: String,
    focus: bool,
    report: bool,
    report_close: bool,
}

const MOST_SHOWN: usize = 256;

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

pub(crate) fn post(view: u64, notification: &Notification, heading: &str) {
    if !admitted(view, Instant::now()) {
        return;
    }
    let (title, body) = parts(notification, heading);
    let kitty = notification.id.is_some() || notification.report || !notification.buttons.is_empty();
    let number = POSTED.with(|n| n.replace(n.get() + 1));
    let identifier = match &notification.id {
        Some(id) => format!("{PREFIX}{view}:{id}"),
        None if kitty || notification.report_close || notification.expire_ms.is_some() => {
            format!("{PREFIX}{view}:#{number}")
        }
        None => format!("{PREFIX}{view}"),
    };
    let asked = Asked {
        number,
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
    show(&identifier, number, &title, &body, &look);
    SHOWN.with(|shown| shown.borrow_mut().insert(identifier.clone(), asked));
    if let Some(ms) = notification.expire_ms {
        ide_core::main_after(Duration::from_millis(u64::from(ms)), move || {
            guarded((), || close_posted(&identifier, number));
        });
    }
}

/// Closes notification `number` unless another took its place under `identifier` since.
fn close_posted(identifier: &str, number: u64) {
    let replaced = SHOWN.with(|shown| {
        shown
            .borrow()
            .get(identifier)
            .is_some_and(|asked| asked.number != number)
    });
    if !replaced {
        close_shown(identifier);
    }
}

pub(crate) fn close(view: u64, id: &str) {
    close_shown(&format!("{PREFIX}{view}:{id}"));
}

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

/// From the app's own record, so that a program asking in a loop costs no round trip to the notification service.
pub(crate) fn alive(view: u64, query: &str) {
    let ids = SHOWN.with(|shown| alive_ids(&shown.borrow(), view));
    answer(view, &format!("\x1b]99;i={query}:p=alive;{}\x1b\\", ids.join(",")));
}

#[derive(Default)]
struct Shown {
    asked: HashMap<String, Asked>,
    order: VecDeque<String>,
}

impl Shown {
    fn insert(&mut self, identifier: String, asked: Asked) {
        if self.asked.insert(identifier.clone(), asked).is_some() {
            self.order.retain(|kept| *kept != identifier);
        }
        self.order.push_back(identifier);
        while self.order.len() > MOST_SHOWN {
            if let Some(oldest) = self.order.pop_front() {
                self.asked.remove(&oldest);
            }
        }
    }

    fn remove(&mut self, identifier: &str) -> Option<Asked> {
        let asked = self.asked.remove(identifier)?;
        self.order.retain(|kept| kept != identifier);
        Some(asked)
    }

    fn get(&self, identifier: &str) -> Option<&Asked> {
        self.asked.get(identifier)
    }
}

fn alive_ids(shown: &Shown, view: u64) -> Vec<String> {
    let prefix = format!("{PREFIX}{view}:");
    let mut ids: Vec<String> = shown
        .asked
        .keys()
        .filter_map(|identifier| identifier.strip_prefix(&prefix))
        .filter(|id| !id.starts_with('#'))
        .map(str::to_string)
        .collect();
    ids.sort_unstable();
    ids
}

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

fn answer(view: u64, reply: &str) {
    if let Some(view) = ide_ui_terminal::find(view) {
        let bytes = reply.as_bytes().to_vec();
        view.with_session(move |session| session.write(bytes));
    }
}

/// A category gives a notification its buttons and has macOS report its dismissal.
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

struct Look<'a> {
    silent: bool,
    urgency: Urgency,
    category: Option<&'a str>,
}

pub(crate) fn post_agent(workspace: WorkspaceId, key: &str, title: &str, body: &str) {
    let look = Look {
        silent: false,
        urgency: Urgency::Normal,
        category: None,
    };
    let number = POSTED.with(|n| n.replace(n.get() + 1));
    show(
        &format!("{AGENT_PREFIX}{}-{key}", workspace.get()),
        number,
        title,
        body,
        &look,
    );
}

/// A new notification replaces the one shown under the same identifier.
fn show(identifier: &str, number: u64, title: &str, body: &str, look: &Look<'_>) {
    let Some(center) = center() else { return };
    if !ASKED.replace(true) {
        let answered = RcBlock::new(|granted: Bool, _error: *mut NSError| {
            if !granted.as_bool() {
                ide_core::diag::report("showing notifications", "macOS does not allow them for this app");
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
            ide_core::diag::report("showing a notification", error.localizedDescription());
            let identifier = refused.clone();
            ide_core::main_soon(move || guarded((), || close_posted(&identifier, number)));
        }
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
    // macOS takes a notification it may not show without an error and drops it.
    let dropped = identifier.to_string();
    let checked = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: The center hands live settings for the duration of the call.
        let settings = unsafe { settings.as_ref() };
        if settings.authorizationStatus() == UNAuthorizationStatus::Denied {
            ide_core::diag::report(
                "showing a notification",
                "macOS does not allow notifications for this app",
            );
            let identifier = dropped.clone();
            ide_core::main_soon(move || guarded((), || close_posted(&identifier, number)));
        }
    });
    center.getNotificationSettingsWithCompletionHandler(&checked);
}

fn parts(notification: &Notification, heading: &str) -> (String, String) {
    let title = notification.title.clone().unwrap_or_else(|| heading.to_string());
    if notification.body.is_empty() {
        return (heading.to_string(), title);
    }
    (title, notification.body.clone())
}

pub(crate) fn summary(notification: &Notification) -> String {
    match &notification.title {
        Some(title) if !notification.body.is_empty() => format!("{title}: {}", notification.body),
        Some(title) => title.clone(),
        None => notification.body.clone(),
    }
}

fn view_of(identifier: &str) -> Option<u64> {
    let rest = identifier.strip_prefix(PREFIX)?;
    rest.split_once(':').map_or(rest, |(view, _)| view).parse().ok()
}

fn agent_of(identifier: &str) -> Option<(WorkspaceId, String)> {
    let (workspace, key) = identifier.strip_prefix(AGENT_PREFIX)?.split_once('-')?;
    Some((WorkspaceId::new(workspace.parse().ok()?), key.to_string()))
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
    fn a_session_shows_a_few_notifications_at_once_then_one_every_few_seconds() {
        let start = Instant::now();
        let view = 9_000_001;
        let shown = (0..100).filter(|_| admitted(view, start)).count();
        assert_eq!(shown, BURST as usize);
        assert!(admitted(9_000_002, start), "another session has its own");
        let mut allowance = Allowance::new(start);
        for _ in 0..BURST {
            assert_eq!(allowance.take(start), Admit::Show);
        }
        assert_eq!(allowance.take(start), Admit::Drop { first: true });
        assert_eq!(allowance.take(start + EVERY / 2), Admit::Drop { first: false });
        assert_eq!(allowance.take(start + EVERY), Admit::Show);
        assert_eq!(allowance.take(start + EVERY), Admit::Drop { first: true });
        let later = start + EVERY * 100;
        let burst = (0..10).filter(|_| allowance.take(later) == Admit::Show).count();
        assert_eq!(burst, BURST as usize, "a quiet while gives the burst back, not more");
    }

    #[test]
    fn alive_answers_from_the_notifications_shown() {
        let asked = |view| Asked {
            number: 0,
            view,
            id: "0".into(),
            focus: false,
            report: false,
            report_close: false,
        };
        let mut shown = Shown::default();
        for (identifier, view) in [("4:build", 4), ("4:#2", 4), ("4:a", 4), ("41:other", 41)] {
            shown.insert(format!("{PREFIX}{identifier}"), asked(view));
        }
        assert_eq!(alive_ids(&shown, 4), ["a", "build"]);
        assert!(alive_ids(&shown, 5).is_empty());
    }

    #[test]
    fn too_many_notifications_drop_the_oldest_answer_only() {
        let asked = |id: usize| Asked {
            number: 0,
            view: 1,
            id: id.to_string(),
            focus: false,
            report: false,
            report_close: true,
        };
        let mut shown = Shown::default();
        for id in 0..MOST_SHOWN {
            shown.insert(format!("{PREFIX}1:{id}"), asked(id));
        }
        shown.insert(format!("{PREFIX}1:0"), asked(0));
        shown.insert(format!("{PREFIX}1:new"), asked(MOST_SHOWN));
        assert_eq!(shown.asked.len(), MOST_SHOWN);
        assert!(shown.get(&format!("{PREFIX}1:1")).is_none(), "the oldest went");
        assert!(
            shown.get(&format!("{PREFIX}1:0")).is_some(),
            "shown again, it counts as new"
        );
        assert!(shown.get(&format!("{PREFIX}1:2")).is_some());
        assert_eq!(
            shown.remove(&format!("{PREFIX}1:new")).map(|asked| asked.id),
            Some(MOST_SHOWN.to_string())
        );
        assert_eq!(shown.order.len(), MOST_SHOWN - 1);
        assert!(shown.remove(&format!("{PREFIX}1:new")).is_none());
    }

    fn shown(identifier: &str) -> bool {
        SHOWN.with(|shown| shown.borrow().get(identifier).is_some())
    }

    #[test]
    fn a_program_s_notification_is_kept_under_its_identifier_until_it_closes() {
        let view = 9_000_101;
        let named = Notification {
            id: Some("build".into()),
            focus: false,
            ..notification(Some("cargo"), "done")
        };
        post(view, &named, "~/Repos/tapa");
        let identifier = format!("{PREFIX}{view}:build");
        assert!(shown(&identifier));
        close(view, "build");
        assert!(!shown(&identifier));

        post(view, &notification(None, "plain"), "~/Repos/tapa");
        assert!(
            shown(&format!("{PREFIX}{view}")),
            "one without an id replaces the session's last"
        );
    }

    #[test]
    fn a_notification_that_expires_leaves_the_one_that_replaced_it() {
        let view = 9_000_103;
        let named = Notification {
            id: Some("build".into()),
            ..notification(Some("cargo"), "running")
        };
        let identifier = format!("{PREFIX}{view}:build");
        let number = || SHOWN.with(|shown| shown.borrow().get(&identifier).map(|asked| asked.number));
        post(view, &named, "~/Repos/tapa");
        let first = number().expect("the first");
        post(view, &named, "~/Repos/tapa");
        let second = number().expect("the second");
        close_posted(&identifier, first);
        assert_eq!(number(), Some(second));
        close_posted(&identifier, second);
        assert_eq!(number(), None);
    }

    #[test]
    fn buttons_make_a_category_once_and_every_answer_closes_the_notification() {
        let view = 9_000_102;
        let buttons = vec!["Retry".to_string(), "Skip".to_string()];
        let first = category(&buttons, false).unwrap();
        assert_eq!(category(&buttons, false).as_deref(), Some(first.as_str()));
        assert_ne!(
            category(&buttons, true),
            Some(first),
            "reporting the close is a category of its own"
        );
        assert!(category(&[], false).is_none());

        let asking = Notification {
            focus: false,
            buttons,
            ..notification(Some("deploy"), "go on?")
        };
        post(view, &asking, "~/Repos/tapa");
        let anonymous = SHOWN.with(|shown| {
            shown
                .borrow()
                .asked
                .keys()
                .find(|identifier| identifier.starts_with(&format!("{PREFIX}{view}:#")))
                .cloned()
        });
        let identifier = anonymous.expect("one with buttons but no id gets a number of its own");
        responded(view, &identifier, &format!("{BUTTON_PREFIX}1"));
        assert!(!shown(&identifier));

        post(view, &asking, "~/Repos/tapa");
        let again = SHOWN.with(|shown| {
            shown
                .borrow()
                .asked
                .keys()
                .find(|identifier| identifier.starts_with(&format!("{PREFIX}{view}:#")))
                .cloned()
        });
        let again = again.unwrap();
        // SAFETY: UserNotifications sets its exported identifiers when it loads and never changes them.
        let dismiss = unsafe { UNNotificationDismissActionIdentifier }.to_string();
        responded(view, &again, &dismiss);
        assert!(!shown(&again));
    }

    #[test]
    fn the_identifier_names_the_session() {
        assert_eq!(view_of(&format!("{PREFIX}42")), Some(42));
        assert_eq!(view_of(&format!("{PREFIX}42:build-1")), Some(42));
        assert_eq!(view_of(&format!("{PREFIX}42:#3")), Some(42));
        assert_eq!(view_of("other-42"), None);
        assert_eq!(
            agent_of("agent-7-agent:3"),
            Some((WorkspaceId::new(7), "agent:3".into()))
        );
        assert_eq!(agent_of(&format!("{PREFIX}42")), None);
    }
}
