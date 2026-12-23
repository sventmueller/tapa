//! The settings window's controls, each bound to a field of the file; a control's tag is its field's place in the list.

use ide_core::explain::Explained;
use std::cell::RefCell;
use std::rc::Rc;

use ide_ui_common::util::{ns, set_action};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, Message, sel};
use objc2_app_kit::{
    NSAccessibility, NSControl, NSControlSize, NSControlStateValueOff, NSControlStateValueOn, NSFont, NSPopUpButton,
    NSStackView, NSSwitch, NSTextField, NSView,
};
use objc2_foundation::NSRect;

use super::layout::{self, Row};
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
pub(crate) type Write = Rc<dyn Fn(&mut Document, &Shown) -> Result<bool, Explained>>;
/// Title and value of each item.
pub(crate) type Items = Box<dyn Fn(&Config) -> Vec<(String, String)>>;
type When = Box<dyn Fn(&Config) -> bool>;

enum Control {
    Check(Retained<NSSwitch>),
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

    /// A switch named `title`, which a form row shows as its title.
    pub(crate) fn check(&self, title: &str, read: Read, write: Write) -> (Retained<NSSwitch>, isize) {
        let switch = NSSwitch::new(self.mtm);
        switch.setControlSize(NSControlSize::Small);
        switch.setAccessibilityLabel(Some(&ns(title)));
        let tag = self.add(Control::Check(switch.clone()), read, Some(write));
        (switch, tag)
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
                    layout::show(note, !shown.text().is_empty());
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

pub(crate) fn secondary(mtm: MainThreadMarker, text: &str) -> Retained<NSTextField> {
    let hint = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    hint.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
    hint.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
    hint.setPreferredMaxLayoutWidth(HINT_WIDTH);
    hint.setSelectable(false);
    hint
}

enum Line {
    Row(Option<String>, Retained<NSView>),
    Under(Retained<NSView>),
    Hint(String),
    Heading(String),
    Gap,
    Wide(Retained<NSView>),
}

/// A pane's rows in the order the pane adds them, laid out by [`Form::build`] as sections of rounded groups.
pub(crate) struct Form {
    mtm: MainThreadMarker,
    lines: Vec<Line>,
}

impl Form {
    pub(crate) fn new(mtm: MainThreadMarker) -> Form {
        Form { mtm, lines: Vec::new() }
    }

    /// A switch shows its own name as the row's title; a `title` beside it heads the switches that follow.
    pub(crate) fn row(&mut self, title: &str, view: &NSView) {
        let title = (!title.is_empty()).then(|| title.to_string());
        self.lines.push(Line::Row(title, view.retain()));
    }

    /// Starts a new group.
    pub(crate) fn gap(&mut self) {
        self.lines.push(Line::Gap);
    }

    pub(crate) fn heading(&mut self, title: &str) {
        self.lines.push(Line::Heading(title.to_string()));
    }

    /// A view as wide as the page, outside the groups.
    pub(crate) fn wide(&mut self, view: &NSView) {
        self.lines.push(Line::Wide(view.retain()));
    }

    /// Explains the row before it, in grey under its title.
    pub(crate) fn hint(&mut self, text: &str) {
        self.lines.push(Line::Hint(text.to_string()));
    }

    /// A view under the row before it.
    pub(crate) fn under(&mut self, view: &NSView) {
        self.lines.push(Line::Under(view.retain()));
    }

    pub(crate) fn build(self) -> Retained<NSStackView> {
        let mtm = self.mtm;
        let mut sections: Vec<Retained<NSView>> = Vec::new();
        let mut rows: Vec<Row> = Vec::new();
        let flush = |rows: &mut Vec<Row>, sections: &mut Vec<Retained<NSView>>| {
            if !rows.is_empty() {
                sections.push(layout::grid(mtm, rows));
                rows.clear();
            }
        };
        for line in self.lines {
            match line {
                Line::Row(title, view) => {
                    if let Some(name) = switch_name(&view) {
                        if let Some(title) = title.filter(|title| layout::plain(title) != name) {
                            flush(&mut rows, &mut sections);
                            sections.push(layout::heading(mtm, &title));
                        }
                        rows.push(Row::new(mtm, &name, &view));
                    } else if let Some(title) = title {
                        rows.push(Row::new(mtm, &title, &view));
                    } else {
                        rows.push(Row::under(&view));
                    }
                }
                Line::Under(view) => rows.push(Row::under(&view)),
                Line::Hint(text) => {
                    let note = layout::note_field(mtm, &text, layout::TEXT);
                    match rows.pop() {
                        Some(row) if row.takes_detail() => rows.push(row.with_detail(note)),
                        Some(row) => rows.extend([row, Row::under(&note)]),
                        None => sections.push(Retained::into_super(Retained::into_super(note))),
                    }
                }
                Line::Heading(title) => {
                    flush(&mut rows, &mut sections);
                    sections.push(layout::heading(mtm, &title));
                }
                Line::Gap => flush(&mut rows, &mut sections),
                Line::Wide(view) => {
                    flush(&mut rows, &mut sections);
                    sections.push(view);
                }
            }
        }
        flush(&mut rows, &mut sections);
        layout::stack(mtm, &sections)
    }
}

/// The name a switch of [`Fields::check`] carries for its row.
fn switch_name(view: &NSView) -> Option<String> {
    let switch = view.downcast_ref::<NSSwitch>()?;
    switch.accessibilityLabel().map(|name| name.to_string())
}
