//! A split of the tree as an `NSSplitView`, whose delegate writes the shares back when the user drags a divider.

use std::rc::{Rc, Weak};

use ide_layout::panes::SplitId;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSSplitView, NSSplitViewDelegate, NSSplitViewDividerStyle, NSView};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSRect};

use crate::Inner;

/// The least a pane keeps beside a divider the user drags, in points.
const LEAST: f64 = 80.0;

pub(crate) struct State {
    split: SplitId,
    side_by_side: bool,
    shares: Vec<f64>,
    panes: Weak<Inner>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `Delegate` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermSplitDelegate"]
    #[ivars = std::cell::RefCell<State>]
    pub(crate) struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSSplitViewDelegate for Delegate {
        #[unsafe(method(splitViewDidResizeSubviews:))]
        fn did_resize(&self, notification: &NSNotification) {
            ide_core::guarded((), || self.resized(notification));
        }

        #[unsafe(method(splitView:constrainMinCoordinate:ofSubviewAt:))]
        fn constrain_min(&self, _view: &NSSplitView, proposed: f64, _index: isize) -> f64 {
            proposed + LEAST
        }

        #[unsafe(method(splitView:constrainMaxCoordinate:ofSubviewAt:))]
        fn constrain_max(&self, _view: &NSSplitView, proposed: f64, _index: isize) -> f64 {
            proposed - LEAST
        }
    }
);

impl Delegate {
    fn resized(&self, notification: &NSNotification) {
        let Some(view) = notification
            .object()
            .and_then(|object| object.downcast::<NSSplitView>().ok())
        else {
            return;
        };
        let mut state = self.ivars().borrow_mut();
        let Some(panes) = state.panes.upgrade() else {
            return;
        };
        if panes.building.get() {
            return;
        }
        let lengths: Vec<f64> = view
            .subviews()
            .iter()
            .map(|child| {
                let size = child.frame().size;
                if state.side_by_side { size.width } else { size.height }
            })
            .collect();
        let Some(shares) = crate::model::shares_of(&lengths, state.shares.len()) else {
            return;
        };
        state.shares.clone_from(&shares);
        let split = state.split;
        drop(state);
        panes.tree.borrow_mut().set_shares(split, &shares);
    }
}

/// The caller keeps the delegate alive.
pub(crate) fn make(
    mtm: MainThreadMarker,
    split: SplitId,
    side_by_side: bool,
    shares: &[f64],
    children: &[Retained<NSView>],
    panes: &Rc<Inner>,
) -> (Retained<NSView>, Retained<Delegate>) {
    let view = NSSplitView::new(mtm);
    view.setVertical(side_by_side);
    view.setDividerStyle(NSSplitViewDividerStyle::Thin);
    view.setFrame(NSRect::new(
        objc2_foundation::NSPoint::ZERO,
        objc2_foundation::NSSize::new(1000.0, 1000.0),
    ));
    for child in children {
        view.addSubview(child);
    }
    let delegate = Delegate::alloc(mtm).set_ivars(std::cell::RefCell::new(State {
        split,
        side_by_side,
        shares: shares.to_vec(),
        panes: Rc::downgrade(panes),
    }));
    // SAFETY: NSObject's designated initializer, called once on the newly allocated object.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    view.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    (Retained::into_super(view), delegate)
}

pub(crate) fn apply_shares(view: &NSView) {
    let Some(split) = view.downcast_ref::<NSSplitView>() else {
        return;
    };
    split.adjustSubviews();
    let shares = split
        .delegate()
        .and_then(|delegate| {
            let object: &objc2::runtime::AnyObject = delegate.as_ref();
            object
                .downcast_ref::<Delegate>()
                .map(|d| d.ivars().borrow().shares.clone())
        })
        .unwrap_or_default();
    let size = split.bounds().size;
    let length = if split.isVertical() { size.width } else { size.height };
    let children = split.subviews();
    let positions = crate::model::divider_positions(&shares, children.len(), length, split.dividerThickness());
    for (index, position) in positions.into_iter().enumerate() {
        split.setPosition_ofDividerAtIndex(position, isize::try_from(index).unwrap_or(0));
    }
    for child in children.iter() {
        apply_shares(&child);
    }
}
