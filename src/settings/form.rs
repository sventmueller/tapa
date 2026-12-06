//! The settings window's controls, each bound to a field of the file; a control's tag is its field's place in the list.

use std::cell::RefCell;
use std::rc::Rc;

use ide_ui_common::{
    style::space,
    util::{label, ns, set_action},
};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSButton, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSFont, NSGridCellPlacement, NSGridView,
    NSPopUpButton, NSScrollView, NSTextField, NSView,
};
use objc2_foundation::{NSArray, NSRect};
use term_config::{Config, Document};

/// A control's value; for a pop-up, the chosen item's value rather than its title.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shown {
    Bool(bool),
    Text(String),
}

impl Shown {
    pub(crate) fn text(&self) -> &str {
        match self {
            Shown::Text(text) => text,
            Shown::Bool(_) => "",
        }
    }

    pub(crate) fn on(&self) -> bool {
        matches!(self, Shown::Bool(true))
    }
}

pub(crate) type Read = Box<dyn Fn(&Config) -> Shown>;
/// `false` when the file did not change.
pub(crate) type Write = Rc<dyn Fn(&mut Document, &Shown) -> Result<bool, String>>;
/// Title and value of each item.
pub(crate) type Items = Box<dyn Fn(&Config) -> Vec<(String, String)>>;
type When = Box<dyn Fn(&Config) -> bool>;

enum Control {
    Check(Retained<NSButton>),
    Text(Retained<NSTextField>),
    Label(Retained<NSTextField>),
    Popup {
        button: Retained<NSPopUpButton>,
        items: Items,
        values: RefCell<Vec<String>>,
    },
}

struct Field {
    control: Control,
    read: Read,
    write: Option<Write>,
    enabled: Option<When>,
}

pub(crate) struct Fields {
    mtm: MainThreadMarker,
    target: Retained<AnyObject>,
    list: RefCell<Vec<Field>>,
}

impl Fields {
    pub(crate) fn new(mtm: MainThreadMarker, target: Retained<AnyObject>) -> Fields {
        Fields {
            mtm,
            target,
            list: RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn mtm(&self) -> MainThreadMarker {
        self.mtm
    }

    pub(crate) fn target(&self) -> &AnyObject {
        &self.target
    }

    fn add(&self, control: Control, read: Read, write: Option<Write>) -> isize {
        let mut list = self.list.borrow_mut();
        let tag = isize::try_from(list.len()).unwrap_or(isize::MAX);
        let ns_control: Option<&NSControl> = match &control {
            Control::Check(button) => Some(button),
            Control::Text(field) => Some(field),
            Control::Popup { button, .. } => Some(button),
            Control::Label(_) => None,
        };
        if let Some(ns_control) = ns_control {
            ns_control.setTag(tag);
            set_action(ns_control, &self.target, sel!(termSettingsChanged:));
        }
        list.push(Field {
            control,
            read,
            write,
            enabled: None,
        });
        tag
    }

    pub(crate) fn enable_when(&self, tag: isize, when: impl Fn(&Config) -> bool + 'static) {
        let mut list = self.list.borrow_mut();
        if let Some(field) = usize::try_from(tag).ok().and_then(|at| list.get_mut(at)) {
            field.enabled = Some(Box::new(when));
        }
    }

    pub(crate) fn check(&self, title: &str, read: Read, write: Write) -> (Retained<NSButton>, isize) {
        // SAFETY: A nil target and no action until `add` gives it both.
        let button = unsafe { NSButton::checkboxWithTitle_target_action(&ns(title), None, None, self.mtm) };
        let tag = self.add(Control::Check(button.clone()), read, Some(write));
        (button, tag)
    }

    pub(crate) fn text(&self, width: f64, read: Read, write: Write) -> (Retained<NSTextField>, isize) {
        let field = NSTextField::textFieldWithString(&ns(""), self.mtm);
        if let Some(cell) = field.cell() {
            cell.setSendsActionOnEndEditing(true);
        }
        field.widthAnchor().constraintEqualToConstant(width).setActive(true);
        let tag = self.add(Control::Text(field.clone()), read, Some(write));
        (field, tag)
    }

    pub(crate) fn note(&self, read: Read) -> Retained<NSTextField> {
        let note = secondary(self.mtm, "");
        self.add(Control::Label(note.clone()), read, None);
        note
    }

    pub(crate) fn popup(&self, items: Items, read: Read, write: Write) -> (Retained<NSPopUpButton>, isize) {
        let button = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(self.mtm), NSRect::ZERO, false);
        let control = Control::Popup {
            button: button.clone(),
            items,
            values: RefCell::new(Vec::new()),
        };
        let tag = self.add(control, read, Some(write));
        (button, tag)
    }

    /// `None` while the control still shows what `config` says, so a text field that only lost the keyboard does not turn an inherited value into an own one.
    pub(crate) fn taken(&self, tag: isize, config: &Config) -> Option<(Shown, Write)> {
        let list = self.list.borrow();
        let field = list.get(usize::try_from(tag).ok()?)?;
        let shown = match &field.control {
            Control::Check(button) => Shown::Bool(button.state() == NSControlStateValueOn),
            Control::Text(text) => Shown::Text(text.stringValue().to_string()),
            Control::Label(_) => return None,
            Control::Popup { button, values, .. } => {
                let at = usize::try_from(button.indexOfSelectedItem()).ok()?;
                Shown::Text(values.borrow().get(at)?.clone())
            }
        };
        if shown == (field.read)(config) {
            return None;
        }
        Some((shown, field.write.clone()?))
    }

    /// `force` names the field refreshed even while the user types in it.
    pub(crate) fn refresh(&self, config: &Config, force: Option<isize>) {
        for (at, field) in self.list.borrow().iter().enumerate() {
            let forced = force.is_some_and(|tag| usize::try_from(tag).ok() == Some(at));
            let shown = (field.read)(config);
            let enabled = field.enabled.as_ref().is_none_or(|when| when(config));
            match &field.control {
                Control::Check(button) => {
                    button.setState(if shown.on() {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                    button.setEnabled(enabled);
                }
                Control::Text(text) => {
                    text.setEnabled(enabled);
                    if forced || text.currentEditor().is_none() {
                        text.setStringValue(&ns(shown.text()));
                    }
                }
                Control::Label(note) => {
                    note.setStringValue(&ns(shown.text()));
                    hide_row(note, shown.text().is_empty());
                }
                Control::Popup { button, items, values } => {
                    self.fill(button, &items(config), values, shown.text());
                    button.setEnabled(enabled);
                }
            }
        }
    }

    /// A value the file names that is not among `items` gets an item of its own, so the pop-up never shows something the file does not say.
    fn fill(&self, button: &NSPopUpButton, items: &[(String, String)], values: &RefCell<Vec<String>>, chosen: &str) {
        let mut items = items.to_vec();
        if !items.iter().any(|(_, value)| value == chosen) {
            items.push((chosen.to_string(), chosen.to_string()));
        }
        let wanted: Vec<String> = items.iter().map(|(_, value)| value.clone()).collect();
        if *values.borrow() != wanted {
            button.removeAllItems();
            if let Some(menu) = button.menu() {
                for (title, _) in &items {
                    menu.addItem(&ide_ui_common::util::item(self.mtm, title, None, ""));
                }
            }
            *values.borrow_mut() = wanted;
        }
        if let Some(at) = values.borrow().iter().position(|value| value == chosen) {
            button.selectItemAtIndex(isize::try_from(at).unwrap_or(0));
        }
    }
}

const HINT_WIDTH: f64 = 340.0;
/// The narrowest a form's column of titles gets, so that the panes line up their controls.
const TITLES: f64 = 150.0;
pub(crate) const MAX_HEIGHT: f64 = 600.0;

pub(crate) fn secondary(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let hint = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    hint.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
    hint.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
    hint.setPreferredMaxLayoutWidth(HINT_WIDTH);
    hint.setSelectable(false);
    hint
}

enum Line {
    Row(Option<Retained<NSTextField>>, Retained<NSView>),
    Heading(Retained<NSTextField>),
    Wide(Retained<NSView>),
}

pub(crate) struct Form {
    mtm: MainThreadMarker,
    rows: Vec<Line>,
    gaps: Vec<usize>,
    hints: Vec<usize>,
}

impl Form {
    pub(crate) fn new(mtm: MainThreadMarker) -> Form {
        Form {
            mtm,
            rows: Vec::new(),
            gaps: Vec::new(),
            hints: Vec::new(),
        }
    }

    /// VoiceOver names an editable control by its title.
    pub(crate) fn row(&mut self, title: &str, view: &NSView) {
        let title = (!title.is_empty()).then(|| label(self.mtm, title));
        let named = view.downcast_ref::<NSPopUpButton>().is_some()
            || view.downcast_ref::<NSTextField>().is_some_and(NSTextField::isEditable);
        if let (Some(title), Some(control)) = (&title, view.downcast_ref::<NSControl>())
            && named
        {
            ide_ui_common::util::set_title_element(control, title);
        }
        self.rows.push(Line::Row(title, view.retain()));
    }

    pub(crate) fn gap(&mut self) {
        self.gaps.push(self.rows.len());
    }

    pub(crate) fn heading(&mut self, title: &str) {
        let heading = label(self.mtm, title);
        heading.setFont(Some(&NSFont::boldSystemFontOfSize(NSFont::systemFontSize())));
        self.gaps.push(self.rows.len());
        self.rows.push(Line::Heading(heading));
    }

    pub(crate) fn wide(&mut self, view: &NSView) {
        self.rows.push(Line::Wide(view.retain()));
    }

    pub(crate) fn hint(&mut self, text: &str) {
        let hint = secondary(self.mtm, text);
        self.under(&hint);
    }

    pub(crate) fn under(&mut self, view: &NSView) {
        self.hints.push(self.rows.len());
        self.rows.push(Line::Row(None, view.retain()));
    }

    pub(crate) fn build(self) -> Retained<NSGridView> {
        let empty = || objc2_app_kit::NSGridCell::emptyContentView(self.mtm);
        let mut widest: f64 = TITLES;
        let rows: Vec<Retained<NSArray<NSView>>> = self
            .rows
            .iter()
            .map(|line| match line {
                Line::Row(title, view) => {
                    let title = title.clone().map_or_else(empty, |title| {
                        widest = widest.max(title.fittingSize().width);
                        Retained::into_super(Retained::into_super(title))
                    });
                    NSArray::from_retained_slice(&[title, view.clone()])
                }
                Line::Heading(heading) => NSArray::from_retained_slice(&[
                    Retained::into_super(Retained::into_super(heading.clone())),
                    empty(),
                ]),
                Line::Wide(view) => NSArray::from_retained_slice(&[view.clone(), empty()]),
            })
            .collect();
        let grid = NSGridView::gridViewWithViews(&NSArray::from_retained_slice(&rows), self.mtm);
        grid.setRowSpacing(space::M);
        grid.setColumnSpacing(space::M);
        grid.columnAtIndex(0).setXPlacement(NSGridCellPlacement::Trailing);
        grid.columnAtIndex(0).setWidth(widest.ceil());
        grid.columnAtIndex(1).setXPlacement(NSGridCellPlacement::Leading);
        grid.setRowAlignment(objc2_app_kit::NSGridRowAlignment::FirstBaseline);
        for (at, line) in self.rows.iter().enumerate() {
            if matches!(line, Line::Heading(_) | Line::Wide(_)) {
                let row = grid.rowAtIndex(isize::try_from(at).unwrap_or(0));
                row.mergeCellsInRange(objc2_foundation::NSRange::new(0, 2));
                row.cellAtIndex(0).setXPlacement(NSGridCellPlacement::Leading);
            }
        }
        for &at in self.gaps.iter().filter(|at| **at > 0 && **at < self.rows.len()) {
            grid.rowAtIndex(isize::try_from(at).unwrap_or(0))
                .setTopPadding(space::GROUP - space::M);
        }
        for &at in &self.hints {
            grid.rowAtIndex(isize::try_from(at).unwrap_or(0))
                .setTopPadding(-space::XS);
        }
        grid
    }
}

pub(crate) fn scrolling(view: &NSView) -> Retained<NSView> {
    let height = view.fittingSize().height;
    if height <= MAX_HEIGHT {
        return view.retain();
    }
    let width = view.fittingSize().width;
    let scroll = NSScrollView::new(view.mtm());
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);
    scroll.setDocumentView(Some(view));
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    let clip = scroll.contentView();
    ide_ui_common::util::activate([
        view.topAnchor().constraintEqualToAnchor(&clip.topAnchor()),
        view.leadingAnchor().constraintEqualToAnchor(&clip.leadingAnchor()),
        scroll.heightAnchor().constraintEqualToConstant(MAX_HEIGHT),
        scroll.widthAnchor().constraintEqualToConstant(width + SCROLLER),
    ]);
    Retained::into_super(scroll)
}

const SCROLLER: f64 = 16.0;

/// Hides its form row too, so an empty note leaves no gap.
fn hide_row(view: &NSView, hidden: bool) {
    view.setHidden(hidden);
    // SAFETY: Read on the main thread, where the view tree keeps the parent alive while the call runs.
    let parent = unsafe { view.superview() };
    let grid = parent.and_then(|parent| parent.downcast::<NSGridView>().ok());
    if let Some(cell) = grid.and_then(|grid| grid.cellForView(view))
        && let Some(row) = cell.row()
    {
        row.setHidden(hidden);
    }
}
