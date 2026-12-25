//! The quick terminal's window (F45): a panel without a frame that slides in above other apps' windows, also over a
//! full-screen space, without making the app active.

use std::rc::Rc;

use block2::RcBlock;
use ide_ui_common::workspace_host::WindowId;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSApplication, NSBackingStoreType, NSEvent,
    NSFloatingWindowLevel, NSPanel, NSScreen, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowOcclusionState,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSRect, NSSize};

use super::delegate::Delegate;
use super::{Window, session};
use crate::quick::{Edge, Slides, frames};
use crate::state::app;
use crate::tab::TabContent;

/// In seconds.
const SLIDE: f64 = 0.18;

define_class!(
    // SAFETY: NSPanel has no subclassing requirements and `QuickPanel` does not implement Drop.
    #[unsafe(super(NSPanel, NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermQuickPanel"]
    struct QuickPanel;

    impl QuickPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            true
        }
    }
);

pub(super) struct Quick {
    panel: Retained<NSWindow>,
    slides: Slides,
    _delegate: Retained<Delegate>,
}

/// The window of the quick terminal together with its panel.
pub(crate) struct QuickTerminal<'a> {
    window: &'a Window,
    quick: &'a Quick,
}

impl Quick {
    fn new(mtm: MainThreadMarker, window: WindowId, content: Option<Retained<NSView>>) -> Quick {
        let style =
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Resizable;
        let frame = NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), NSSize::new(800.0, 400.0));
        // SAFETY: A new panel of the main thread's AppKit; the app keeps it, so closing must not release it.
        let panel: Retained<QuickPanel> = unsafe {
            msg_send![
                QuickPanel::alloc(mtm),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        let panel: Retained<NSWindow> = Retained::into_super(Retained::into_super(panel));
        // SAFETY: As above, the app keeps its own reference.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setLevel(NSFloatingWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setHidesOnDeactivate(false);
        panel.setHasShadow(true);
        let delegate = Delegate::new(mtm, window, None);
        panel.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let body = NSView::new(mtm);
        panel.setContentView(Some(&body));
        if let Some(content) = content {
            super::fill(&body, &content);
        }
        ide_ui_common::ground::prepare(&panel);
        Quick {
            panel,
            slides: Slides::default(),
            _delegate: delegate,
        }
    }

    pub(super) fn panel(&self) -> Retained<NSWindow> {
        self.panel.clone()
    }

    pub(super) fn owns(&self, ns_window: &NSWindow) -> bool {
        std::ptr::eq(&*self.panel, ns_window)
    }

    fn shown(&self) -> bool {
        self.panel.isVisible()
    }

    fn in_front(&self) -> bool {
        self.slides.is_here() && self.panel.isVisible() && self.panel.isKeyWindow()
    }

    pub(super) fn show_title(&self, title: &str) {
        self.panel.setTitle(&ide_ui_common::util::ns(title));
    }

    pub(super) fn close(&self) {
        self.panel.close();
    }

    fn slide_in(&self, mtm: MainThreadMarker) {
        self.slides.come();
        let (shown, hidden) = place(mtm);
        if !self.panel.isVisible() {
            self.panel
                .setFrame_display(if reduce_motion(mtm) { shown } else { hidden }, false);
        }
        self.panel.makeKeyAndOrderFront(None);
        animate(&self.panel, shown, mtm, None);
    }

    fn slide_out(&self, mtm: MainThreadMarker, window: WindowId) {
        let Some(slide) = self.slides.leave() else { return };
        // macOS finishes no window animation while the screen is locked, so its completion would not come.
        if !self.panel.isVisible() || !self.panel.occlusionState().contains(NSWindowOcclusionState::Visible) {
            return self.left(slide);
        }
        let (_, hidden) = place_on(mtm, self.panel.screen());
        let done = RcBlock::new(move || {
            ide_core::guarded((), || {
                if let Some(window) = crate::window::by_id(window)
                    && let Some(quick) = window.quick.get()
                {
                    quick.left(slide);
                }
            });
        });
        animate(&self.panel, hidden, mtm, Some(&done));
    }

    fn left(&self, slide: u64) {
        if self.slides.left(slide) {
            self.panel.orderOut(None);
        }
    }

    pub(super) fn follow_config(&self, mtm: MainThreadMarker) {
        if self.slides.is_here() && self.panel.isVisible() {
            self.panel.setFrame_display(place_on(mtm, self.panel.screen()).0, true);
        }
    }

    pub(super) fn resigned(&self, window: WindowId) {
        if !app().config().quick_terminal.autohide {
            return;
        }
        ide_core::main_soon(move || {
            let Some(window) = crate::window::by_id(window) else {
                return;
            };
            let Some(quick) = window.quick.get() else { return };
            let panel = &quick.panel;
            let ns_app = NSApplication::sharedApplication(window.mtm);
            let own_child = ns_app
                .keyWindow()
                .and_then(|key| key.parentWindow())
                .is_some_and(|parent| std::ptr::eq(&*parent, &**panel));
            if panel.isKeyWindow() || own_child || ns_app.modalWindow().is_some() || panel.attachedSheet().is_some() {
                return;
            }
            quick.slide_out(window.mtm, window.id());
        });
    }
}

impl Window {
    pub(crate) fn open_quick() -> Rc<Window> {
        let config = app().config();
        let window = Window::empty();
        let folder = session::start_folder(&config, None, config.window.inherit_directory.window);
        let workspace = window.add_workspace(folder.clone(), None);
        let tab = window.make_tab(folder, None);
        workspace.tabs.borrow_mut().push(tab.clone());
        workspace.select_tab(tab.id);
        window.workspaces.select(workspace.id);
        let quick = window
            .quick
            .get_or_init(|| Quick::new(window.mtm, window.id(), Some(tab.view())));
        quick.panel.setFrame_display(place(window.mtm).0, false);
        window.start_sessions(&tab);
        window
    }

    pub(crate) fn is_quick(&self) -> bool {
        self.quick.get().is_some()
    }

    pub(crate) fn quick_terminal(&self) -> Option<QuickTerminal<'_>> {
        let quick = self.quick.get()?;
        Some(QuickTerminal { window: self, quick })
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.quick.get().is_none_or(Quick::shown)
    }
}

impl QuickTerminal<'_> {
    pub(crate) fn in_front(&self) -> bool {
        self.quick.in_front()
    }

    pub(crate) fn slide_in(&self) {
        self.quick.slide_in(self.window.mtm);
        self.window.focus_active();
    }

    pub(crate) fn slide_out(&self) {
        self.quick.slide_out(self.window.mtm, self.window.id());
    }
}

fn place(mtm: MainThreadMarker) -> (NSRect, NSRect) {
    let pointer = NSEvent::mouseLocation();
    let screen = NSScreen::screens(mtm).iter().find(|screen| {
        let frame = screen.frame();
        pointer.x >= frame.origin.x
            && pointer.x <= frame.origin.x + frame.size.width
            && pointer.y >= frame.origin.y
            && pointer.y <= frame.origin.y + frame.size.height
    });
    place_on(mtm, screen)
}

fn place_on(mtm: MainThreadMarker, screen: Option<Retained<NSScreen>>) -> (NSRect, NSRect) {
    let screen = screen.or_else(|| NSScreen::mainScreen(mtm));
    let (visible, full) = screen.map_or(
        (
            NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), NSSize::new(1280.0, 800.0)),
            NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), NSSize::new(1280.0, 800.0)),
        ),
        |screen| (screen.visibleFrame(), screen.frame()),
    );
    let config = app().config();
    let quick = &config.quick_terminal;
    let (size, span) = quick.shares();
    let (shown, hidden) = frames(rect(visible), rect(full), Edge::from(quick.position), size, span);
    (ns_rect(shown), ns_rect(hidden))
}

fn rect(rect: NSRect) -> [f64; 4] {
    [rect.origin.x, rect.origin.y, rect.size.width, rect.size.height]
}

fn ns_rect([x, y, width, height]: [f64; 4]) -> NSRect {
    NSRect::new(objc2_foundation::NSPoint::new(x, y), NSSize::new(width, height))
}

fn reduce_motion(_mtm: MainThreadMarker) -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Honours reduced motion (F73).
fn animate(panel: &NSWindow, frame: NSRect, mtm: MainThreadMarker, done: Option<&RcBlock<dyn Fn()>>) {
    if reduce_motion(mtm) {
        panel.setFrame_display(frame, true);
        if let Some(done) = done {
            done.call(());
        }
        return;
    }
    let target = panel.retain();
    let changes = RcBlock::new(move |context: std::ptr::NonNull<NSAnimationContext>| {
        // SAFETY: AppKit hands the block its live context for the duration of the call.
        unsafe { context.as_ref() }.setDuration(SLIDE);
        target.animator().setFrame_display(frame, true);
    });
    NSAnimationContext::runAnimationGroup_completionHandler(&changes, done.map(|done| &**done));
}
