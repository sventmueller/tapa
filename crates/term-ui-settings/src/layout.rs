//! The look of macOS's own settings, as Dango's settings window has it: sections of a heading and a group, a rounded
//! box whose rows show their title at the leading edge, their control at the trailing one and their explanation in
//! grey under the title, with a line between each two.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSBox, NSButton, NSColor, NSFont, NSLayoutAttribute, NSLayoutConstraint, NSStackView, NSTextField,
    NSUserInterfaceItemIdentification, NSUserInterfaceLayoutOrientation, NSView,
};

use ide_ui_common::util::{activate, label, ns};

/// The room between a page's content and the edges of the area it shows in.
pub(crate) const MARGIN: f64 = 20.0;
/// The room above a page's content.
pub(crate) const TOP: f64 = 8.0;
/// The width of every group and every page's content, so the pages line up from one to the next.
pub(crate) const WIDTH: f64 = 560.0;
const PADDING: f64 = 12.0;
const INSET: f64 = 9.0;
const RADIUS: f64 = 8.0;
const COLUMN_GAP: f64 = 16.0;
/// The width left for a control or a value that stands next to a row's title.
pub(crate) const CONTROLS: f64 = WIDTH - 2.0 * PADDING - 150.0 - COLUMN_GAP;
/// The width of a text that stands under a row's title and control.
pub(crate) const TEXT: f64 = WIDTH - 2.0 * PADDING;
const LINE_GAP: f64 = 6.0;
/// The height of a row's line at the least, that of a pop-up button, so rows of one line are as tall whatever
/// control they hold.
const LINE_HEIGHT: f64 = 25.0;
const GAP: f64 = 10.0;
const AFTER_HEADING: f64 = 6.0;
const BEFORE_HEADING: f64 = 24.0;
const HEADING: &str = "settings.heading";
const ROW: &str = "settings.row";
const LINE: &str = "settings.line";
const EXTRA: &str = "settings.extra";
const GROUP: &str = "settings.group";

/// A section's heading.
pub(crate) fn heading(mtm: MainThreadMarker, text: &str) -> Retained<NSView> {
    let heading = label(mtm, &plain(text));
    heading.setFont(Some(&NSFont::boldSystemFontOfSize(NSFont::systemFontSize())));
    heading.setIdentifier(Some(&ns(HEADING)));
    heading.into_super().into_super()
}

/// `text` without the colon a title ended in: macOS's settings title their rows and sections without one, and the
/// translations keep the colon the same keys have elsewhere.
pub(crate) fn plain(text: &str) -> String {
    let text = text.trim_end();
    let text = text
        .strip_suffix(':')
        .or_else(|| text.strip_suffix('：'))
        .unwrap_or(text);
    text.trim_end().to_string()
}

/// The small grey text that explains a section or a control, wrapped at `width`.
pub(crate) fn note_field(mtm: MainThreadMarker, text: &str, width: f64) -> Retained<NSTextField> {
    let note = NSTextField::wrappingLabelWithString(&ns(text), mtm);
    note.setFont(Some(&ide_ui_common::style::small_system()));
    note.setTextColor(Some(&NSColor::secondaryLabelColor()));
    note.setPreferredMaxLayoutWidth(width);
    note.setSelectable(false);
    note
}

/// A row of a group: its title, what stands at its trailing edge, and the view in it the title lines up with. A row
/// made by [`Row::under`] goes under the row before it.
pub(crate) struct Row {
    title: Option<Retained<NSTextField>>,
    detail: Option<Retained<NSTextField>>,
    content: Retained<NSView>,
    baseline: Retained<NSView>,
    under: bool,
}

impl Row {
    /// `control` titled `title`, which VoiceOver also reads as the control's name when it is a control.
    pub(crate) fn new(mtm: MainThreadMarker, title: &str, control: &NSView) -> Row {
        let caption = NSTextField::wrappingLabelWithString(&ns(&plain(title)), mtm);
        if let Some(control) = control.downcast_ref::<objc2_app_kit::NSControl>()
            && control
                .downcast_ref::<NSTextField>()
                .is_none_or(NSTextField::isEditable)
        {
            ide_ui_common::util::set_title_element(control, &caption);
        }
        Row {
            title: Some(caption),
            detail: None,
            content: control.retain(),
            baseline: control.retain(),
            under: false,
        }
    }

    /// `view` under the row before it: a text at the leading edge, anything else at the trailing one.
    pub(crate) fn under(view: &NSView) -> Row {
        Row {
            title: None,
            detail: None,
            content: view.retain(),
            baseline: view.retain(),
            under: true,
        }
    }

    /// Whether `text` can go under the row's title, which it then explains.
    pub(crate) fn takes_detail(&self) -> bool {
        self.title.is_some() && self.detail.is_none() && !self.under
    }

    /// The row with `detail` in small grey type under its title.
    pub(crate) fn with_detail(self, detail: Retained<NSTextField>) -> Row {
        detail.setPreferredMaxLayoutWidth(CONTROLS);
        Row {
            detail: Some(detail),
            ..self
        }
    }
}

/// The rows in a group's box.
pub(crate) fn grid(mtm: MainThreadMarker, rows: &[Row]) -> Retained<NSView> {
    let group = NSStackView::new(mtm);
    group.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    group.setAlignment(NSLayoutAttribute::CenterX);
    group.setSpacing(ide_ui_common::style::space::NONE);
    group.setIdentifier(Some(&ns(GROUP)));
    fill(&group, rows);
    boxed(mtm, &group).into_super()
}

/// `content` in a group's rounded box, as wide as every group.
fn boxed(mtm: MainThreadMarker, content: &NSView) -> Retained<NSBox> {
    let frame = ide_ui_agent::framed(
        mtm,
        content,
        &NSColor::clearColor(),
        Some(&NSColor::quaternarySystemFillColor()),
        RADIUS,
        ide_ui_agent::insets(0.0, 0.0, 0.0, 0.0),
    );
    frame.widthAnchor().constraintEqualToConstant(WIDTH).setActive(true);
    frame
}

fn separator(mtm: MainThreadMarker) -> Retained<NSView> {
    let rule = ide_ui_agent::separator(mtm);
    rule.widthAnchor()
        .constraintEqualToConstant(WIDTH - 2.0 * PADDING)
        .setActive(true);
    rule.into_super()
}

fn fill(group: &NSStackView, rows: &[Row]) {
    let mtm = group.mtm();
    let mut last: Option<Retained<NSStackView>> = None;
    for row in rows {
        if row.under
            && let Some(view) = &last
        {
            add_under(view, &row.content);
            continue;
        }
        if last.is_some() {
            group.addArrangedSubview(&separator(mtm));
        }
        let view = row_view(mtm, row);
        group.addArrangedSubview(&view);
        view.widthAnchor()
            .constraintEqualToAnchor(&group.widthAnchor())
            .setActive(true);
        last = Some(view);
    }
    separate(group);
}

fn row_view(mtm: MainThreadMarker, row: &Row) -> Retained<NSStackView> {
    let line = NSView::new(mtm);
    line.setIdentifier(Some(&ns(LINE)));
    let content = &row.content;
    line.addSubview(content);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    let mut constraints = vec![
        content.trailingAnchor().constraintEqualToAnchor(&line.trailingAnchor()),
        content
            .topAnchor()
            .constraintGreaterThanOrEqualToAnchor(&line.topAnchor()),
        content
            .bottomAnchor()
            .constraintLessThanOrEqualToAnchor(&line.bottomAnchor()),
    ];
    match &row.title {
        Some(title) => constraints.extend(titled(&line, row, title)),
        None => constraints.push(
            content
                .leadingAnchor()
                .constraintGreaterThanOrEqualToAnchor(&line.leadingAnchor()),
        ),
    }
    // The line is as tall as the taller of its title and control, which the constraints above only bound.
    let tight = line.heightAnchor().constraintEqualToConstant(0.0);
    tight.setPriority(50.0);
    constraints.push(tight);
    constraints.push(line.heightAnchor().constraintGreaterThanOrEqualToConstant(LINE_HEIGHT));
    let middle = content.centerYAnchor().constraintEqualToAnchor(&line.centerYAnchor());
    middle.setPriority(250.0);
    constraints.push(middle);
    activate(constraints);
    let view = NSStackView::new(mtm);
    view.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    view.setAlignment(NSLayoutAttribute::Leading);
    view.setSpacing(LINE_GAP);
    view.setEdgeInsets(ide_ui_agent::insets(INSET, PADDING, INSET, PADDING));
    view.setIdentifier(Some(&ns(ROW)));
    view.addArrangedSubview(&line);
    line.widthAnchor()
        .constraintEqualToAnchor_constant(&view.widthAnchor(), -2.0 * PADDING)
        .setActive(true);
    view
}

fn titled(line: &NSView, row: &Row, title: &NSTextField) -> Vec<Retained<NSLayoutConstraint>> {
    let content = &row.content;
    let room = TEXT - COLUMN_GAP - content.fittingSize().width;
    title.setPreferredMaxLayoutWidth(room.max(120.0));
    let left: Retained<NSView> = match &row.detail {
        Some(detail) => {
            detail.setPreferredMaxLayoutWidth(room.max(120.0));
            let column = NSStackView::new(line.mtm());
            column.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
            column.setAlignment(NSLayoutAttribute::Leading);
            column.setSpacing(ide_ui_common::style::space::XXS);
            column.addArrangedSubview(title);
            column.addArrangedSubview(detail);
            column.into_super()
        }
        None => title.retain().into_super().into_super(),
    };
    line.addSubview(&left);
    left.setTranslatesAutoresizingMaskIntoConstraints(false);
    let baseline = &row.baseline;
    let level = if row.detail.is_none() && has_text(baseline) {
        title
            .firstBaselineAnchor()
            .constraintEqualToAnchor(&baseline.firstBaselineAnchor())
    } else {
        left.centerYAnchor().constraintEqualToAnchor(&baseline.centerYAnchor())
    };
    vec![
        left.leadingAnchor().constraintEqualToAnchor(&line.leadingAnchor()),
        left.topAnchor().constraintGreaterThanOrEqualToAnchor(&line.topAnchor()),
        left.bottomAnchor()
            .constraintLessThanOrEqualToAnchor(&line.bottomAnchor()),
        content
            .leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(&left.trailingAnchor(), COLUMN_GAP),
        level,
    ]
}

fn has_text(view: &NSView) -> bool {
    view.downcast_ref::<NSTextField>().is_some() || view.downcast_ref::<NSButton>().is_some()
}

fn is_text(view: &NSView) -> bool {
    view.downcast_ref::<NSTextField>()
        .is_some_and(|field| !field.isEditable())
}

fn add_under(row: &NSStackView, view: &NSView) {
    if is_text(view) {
        row.addArrangedSubview(view);
        return;
    }
    let holder = NSView::new(row.mtm());
    holder.setIdentifier(Some(&ns(EXTRA)));
    holder.addSubview(view);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate([
        view.trailingAnchor().constraintEqualToAnchor(&holder.trailingAnchor()),
        view.leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor(&holder.leadingAnchor()),
        view.topAnchor().constraintEqualToAnchor(&holder.topAnchor()),
        view.bottomAnchor().constraintEqualToAnchor(&holder.bottomAnchor()),
    ]);
    holder.setHidden(view.isHidden());
    row.addArrangedSubview(&holder);
    holder
        .widthAnchor()
        .constraintEqualToAnchor_constant(&row.widthAnchor(), -2.0 * PADDING)
        .setActive(true);
}

fn has_id(view: &NSView, id: &str) -> bool {
    view.identifier().is_some_and(|own| own.to_string() == id)
}

fn superview(view: &NSView) -> Option<Retained<NSView>> {
    // SAFETY: Asking a view for its superview on the main thread, where views live.
    unsafe { view.superview() }
}

/// Shows the lines of `group` only between two shown rows, and its box only while it shows a row.
fn separate(group: &NSStackView) {
    let views: Vec<Retained<NSView>> = group.arrangedSubviews().iter().collect();
    let mut row_before = false;
    for (n, view) in views.iter().enumerate() {
        if has_id(view, ROW) {
            row_before |= !view.isHidden();
            continue;
        }
        let row_after = views.get(n + 1).is_some_and(|next| !next.isHidden());
        view.setHidden(!(row_before && row_after));
    }
    let frame = superview(group)
        .and_then(|inner| superview(&inner))
        .filter(|frame| frame.downcast_ref::<NSBox>().is_some());
    if let Some(frame) = frame
        && frame.isHidden() == row_before
    {
        frame.setHidden(!row_before);
        if let Some(stack) = superview(&frame).and_then(|parent| parent.downcast::<NSStackView>().ok()) {
            space(&stack);
        }
    }
}

/// Shows or hides `view` and, when it is the control of a group's row, the row; under a row, what follows closes
/// up; in a [`stack`], the room before the next heading stays the same.
pub(crate) fn show(view: &NSView, shown: bool) {
    view.setHidden(!shown);
    let Some(parent) = superview(view) else { return };
    if has_id(&parent, EXTRA) {
        parent.setHidden(!shown);
    } else if has_id(&parent, LINE) {
        let Some(row) = superview(&parent) else { return };
        row.setHidden(!shown);
        if let Some(group) = superview(&row).and_then(|group| group.downcast::<NSStackView>().ok()) {
            separate(&group);
        }
    } else if !has_id(&parent, ROW)
        && let Some(stack) = parent.downcast_ref::<NSStackView>()
    {
        space(stack);
    }
}

/// The views one under another as a page's sections: close together, with room before each heading.
pub(crate) fn stack(mtm: MainThreadMarker, views: &[Retained<NSView>]) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack.setSpacing(GAP);
    for view in views {
        stack.addArrangedSubview(view);
    }
    space(&stack);
    stack
}

fn space(stack: &NSStackView) {
    let shown: Vec<Retained<NSView>> = stack
        .arrangedSubviews()
        .iter()
        .filter(|view| !view.isHidden())
        .collect();
    for (before, view) in shown.iter().zip(shown.iter().skip(1)) {
        let room = if has_id(before, HEADING) {
            AFTER_HEADING
        } else if has_id(view, HEADING) {
            BEFORE_HEADING
        } else {
            GAP
        };
        ide_ui_common::scale::set_room_after(stack, room, before);
    }
}

/// `content` with the page's margins around it, as wide as every page.
pub(crate) fn page(mtm: MainThreadMarker, content: &NSView) -> Retained<NSView> {
    let view = NSView::new(mtm);
    view.addSubview(content);
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate([
        content
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&view.leadingAnchor(), MARGIN),
        content
            .trailingAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&view.trailingAnchor(), -MARGIN),
        content
            .topAnchor()
            .constraintEqualToAnchor_constant(&view.topAnchor(), TOP),
        content
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&view.bottomAnchor(), -MARGIN),
        view.widthAnchor()
            .constraintGreaterThanOrEqualToConstant(WIDTH + 2.0 * MARGIN),
    ]);
    view
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn titles_lose_the_colon_of_every_language() {
        assert_eq!(plain("Modell:"), "Modell");
        assert_eq!(plain("Modèle\u{a0}:"), "Modèle");
        assert_eq!(plain("モデル："), "モデル");
        assert_eq!(plain("Agenten"), "Agenten");
    }
}
