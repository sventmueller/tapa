//! A tab whose view a UI crate made and handed over through the workspace host (E3, E21, E22).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use ide_ui_common::ground;
use ide_ui_common::workspace_host::{AgentStatus, TabId, TabKind};
use ide_ui_workspaces::{Entry, Kind, Status};
use objc2::rc::Retained;
use objc2_app_kit::{NSColor, NSView};

pub(crate) struct Hosted {
    card: Card,
    view: Retained<NSView>,
    tint: RefCell<Option<Retained<NSColor>>>,
    four: RefCell<Option<[Retained<NSColor>; 4]>>,
}

impl Hosted {
    pub(crate) fn new(
        kind: TabKind,
        key: Option<String>,
        title: &str,
        view: Retained<NSView>,
        folder: PathBuf,
    ) -> Hosted {
        Hosted {
            card: Card::new(kind, key, title, folder),
            view: on_ground(&view),
            tint: RefCell::new(None),
            four: RefCell::new(None),
        }
    }

    pub(crate) fn set_tint(&self, tint: &NSColor) {
        *self.tint.borrow_mut() = Some(objc2::Message::retain(tint));
    }

    pub(crate) fn set_four_colours(&self, colors: [Retained<NSColor>; 4]) {
        *self.four.borrow_mut() = Some(colors);
    }

    pub(crate) fn colours(&self) -> (Option<Retained<NSColor>>, Option<[Retained<NSColor>; 4]>) {
        (self.tint.borrow().clone(), self.four.borrow().clone())
    }

    pub(crate) fn view(&self) -> Retained<NSView> {
        self.view.clone()
    }

    /// Ends what the crate runs in it.
    pub(crate) fn close(&self) {
        self.view.removeFromSuperview();
    }
}

/// `view` before the ground its window may let the desktop show through.
fn on_ground(view: &NSView) -> Retained<NSView> {
    let holder = NSView::new(objc2::MainThreadOnly::mtm(view));
    holder.addSubview(view);
    ide_ui_common::util::pin_edges(view, &holder);
    ground::lay(&holder, ground::Part::Documents);
    holder
}

impl std::ops::Deref for Hosted {
    type Target = Card;

    fn deref(&self) -> &Card {
        &self.card
    }
}

pub(crate) struct Card {
    kind: TabKind,
    key: RefCell<Option<String>>,
    title: RefCell<String>,
    icon: ide_ui_icons::Icon,
    status: Cell<AgentStatus>,
    folder: PathBuf,
    dirty: Cell<bool>,
}

impl Card {
    fn new(kind: TabKind, key: Option<String>, title: &str, folder: PathBuf) -> Card {
        Card {
            kind,
            key: RefCell::new(key),
            icon: icon(kind, title),
            title: RefCell::new(title.to_string()),
            status: Cell::new(AgentStatus::Idle),
            folder,
            dirty: Cell::new(false),
        }
    }

    pub(crate) fn kind(&self) -> TabKind {
        self.kind
    }

    pub(crate) fn key(&self) -> Option<String> {
        self.key.borrow().clone()
    }

    pub(crate) fn set_key(&self, key: Option<String>) {
        *self.key.borrow_mut() = key;
    }

    pub(crate) fn set_dirty(&self, dirty: bool) -> bool {
        self.dirty.replace(dirty) != dirty
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty.get()
    }

    pub(crate) fn title(&self) -> String {
        self.title.borrow().clone()
    }

    pub(crate) fn set_title(&self, title: &str) -> bool {
        let changed = *self.title.borrow() != title;
        if changed {
            *self.title.borrow_mut() = title.to_string();
        }
        changed
    }

    pub(crate) fn status(&self) -> AgentStatus {
        self.status.get()
    }

    pub(crate) fn set_status(&self, status: AgentStatus) -> bool {
        self.status.replace(status) != status
    }

    pub(crate) fn entry(&self, id: TabId) -> Entry {
        Entry {
            id: id.get(),
            kind: kind(self.kind),
            icon: self.icon,
            others: Vec::new(),
            title: Some(self.title()),
            place: crate::remote::place_of(&self.folder, None),
            folder: self.folder.clone(),
            branch: None,
            last_command: None,
            status: status(self.status()),
            progress: None,
            notice: None,
            reports: false,
        }
    }

    pub(crate) fn busy(&self) -> Vec<String> {
        match self.status() {
            AgentStatus::Running | AgentStatus::Waiting => vec![self.title()],
            AgentStatus::Idle | AgentStatus::Failed | AgentStatus::Attention => Vec::new(),
        }
    }

    pub(crate) fn seen(&self) {
        if self.status() == AgentStatus::Attention {
            self.status.set(AgentStatus::Idle);
        }
    }
}

fn kind(kind: TabKind) -> Kind {
    match kind {
        TabKind::Terminal => Kind::Terminal,
        TabKind::Agent => Kind::Agent,
        TabKind::Browser => Kind::Browser,
        TabKind::File
        | TabKind::Log
        | TabKind::Welcome
        | TabKind::Editor
        | TabKind::Diff
        | TabKind::Plan
        | TabKind::Preview
        | TabKind::Console
        | TabKind::Leitstand
        | TabKind::Order => Kind::File,
    }
}

/// Waiting for an approval shows apart from attention (F132).
pub(crate) fn status(status: AgentStatus) -> Status {
    match status {
        AgentStatus::Idle => Status::Idle,
        AgentStatus::Running => Status::Running,
        AgentStatus::Waiting => Status::Waiting,
        AgentStatus::Failed => Status::Failed,
        AgentStatus::Attention => Status::Attention,
    }
}

fn icon(kind: TabKind, title: &str) -> ide_ui_icons::Icon {
    match kind {
        TabKind::Agent => {}
        TabKind::Browser => return ide_ui_icons::BROWSER,
        TabKind::File | TabKind::Editor | TabKind::Diff | TabKind::Preview => {
            return ide_ui_icons::icon_of(title);
        }
        TabKind::Terminal
        | TabKind::Log
        | TabKind::Welcome
        | TabKind::Plan
        | TabKind::Console
        | TabKind::Leitstand
        | TabKind::Order => return ide_ui_icons::PROGRAM,
    }
    let first = title.split_whitespace().next().unwrap_or_default().to_lowercase();
    let program = match first.as_str() {
        "antigravity" => "agy",
        other => other,
    };
    ide_ui_icons::program_icon(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_waiting_for_approval_shows_apart_and_counts_as_busy() {
        assert_eq!(status(AgentStatus::Waiting), Status::Waiting);
        assert!(Status::Waiting.urgency() > Status::Attention.urgency());
        assert_eq!(kind(TabKind::Agent), Kind::Agent);
        assert_eq!(icon(TabKind::Agent, "Claude"), ide_ui_icons::program_icon("claude"));
    }

    #[test]
    fn a_card_tells_what_changed_and_an_agent_at_work_is_busy() {
        let card = Card::new(
            TabKind::Agent,
            Some("agent:1".into()),
            "Antigravity",
            PathBuf::from("/nowhere/tapa"),
        );
        assert_eq!(card.icon, ide_ui_icons::program_icon("agy"));
        assert_eq!((card.kind(), card.key().as_deref()), (TabKind::Agent, Some("agent:1")));
        card.set_key(None);
        assert_eq!(card.key(), None);
        assert!(!card.set_title("Antigravity") && card.set_title("Fixing the parser"));
        assert!(card.busy().is_empty());
        assert!(card.set_status(AgentStatus::Running) && !card.set_status(AgentStatus::Running));
        assert_eq!(card.busy(), ["Fixing the parser"]);
        card.set_status(AgentStatus::Attention);
        card.seen();
        assert_eq!(card.status(), AgentStatus::Idle, "seen, it needs nothing more");
        assert!(card.set_dirty(true) && card.is_dirty() && !card.set_dirty(true));
        let entry = card.entry(TabId::new(4));
        assert_eq!((entry.id, entry.kind, entry.status), (4, Kind::Agent, Status::Idle));
        assert_eq!(entry.title.as_deref(), Some("Fixing the parser"));
        assert_eq!(entry.folder, PathBuf::from("/nowhere/tapa"));
    }

    #[test]
    fn each_kind_finds_its_place_and_symbol() {
        assert_eq!(kind(TabKind::Browser), Kind::Browser);
        assert_eq!(kind(TabKind::Terminal), Kind::Terminal);
        assert_eq!(kind(TabKind::Diff), Kind::File);
        assert_eq!(icon(TabKind::Browser, "x"), ide_ui_icons::BROWSER);
        assert_eq!(icon(TabKind::Log, "x"), ide_ui_icons::PROGRAM);
        assert_eq!(icon(TabKind::File, "main.rs"), ide_ui_icons::icon_of("main.rs"));
        for (agent, dot) in [
            (AgentStatus::Idle, Status::Idle),
            (AgentStatus::Running, Status::Running),
            (AgentStatus::Failed, Status::Failed),
            (AgentStatus::Attention, Status::Attention),
        ] {
            assert_eq!(status(agent), dot);
        }
    }
}
