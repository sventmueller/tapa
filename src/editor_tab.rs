//! The editor tabs (E22), for which the app is `ide-ui-editor`'s `Host`.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use block2::RcBlock;
use ide_core::guarded;
use ide_document::history::History;
use ide_document::recovery::{Recovery, RecoveryId, Sealer};
use ide_ui_common::text_view::EditorSerial;
use ide_ui_common::util::ns;
use ide_ui_common::workspace_host::{TabId, TabKind, Workspace as Handle, WorkspaceId};
use ide_ui_editor::{NoCopies, Settings, State, Style};
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel, NSView};
use objc2_foundation::NSURL;
use splat_i18n::t;
use term_seal::SealError;

use crate::state::{app, try_app};
use crate::tab::Tab;
use crate::window::Window;

thread_local! {
    static STATE: Rc<State> = Rc::new(State::default());
}

pub(crate) fn state() -> Rc<State> {
    STATE.with(Rc::clone)
}

/// The key and scheme of the restored state (E17), for one purpose.
struct Key([u8; term_seal::KEY_LEN], term_seal::Purpose);

impl Sealer for Key {
    fn seal(&self, plain: &[u8]) -> io::Result<Vec<u8>> {
        term_seal::seal(&self.0, self.1, plain).map_err(io::Error::other)
    }

    fn open(&self, sealed: &[u8]) -> io::Result<Vec<u8>> {
        term_seal::open(&self.0, self.1, sealed).map_err(io::Error::other)
    }
}

thread_local! {
    static HISTORY: std::cell::OnceCell<History> = const { std::cell::OnceCell::new() };
}

/// The local history (E347), sealed like the copies of unsaved text; none until the keychain gave the key.
fn local_history() -> Option<History> {
    if let Some(history) = HISTORY.with(|kept| kept.get().cloned()) {
        return Some(history);
    }
    let key = crate::restore::seal_key().ok()?;
    let history = state().local_history(|| {
        let history = History::sealed(
            ide_core::data_dir().join("history"),
            Arc::new(Key(key, term_seal::Purpose::History)),
        );
        history.sweep();
        history
    });
    HISTORY.with(|kept| {
        let _ = kept.set(history.clone());
    });
    Some(history)
}

struct EditorHost;

static HOST: EditorHost = EditorHost;

impl ide_ui_editor::StateHost for EditorHost {
    fn state(&self) -> Rc<State> {
        STATE.with(Rc::clone)
    }
}

impl ide_ui_editor::SettingsHost for EditorHost {
    fn style(&self) -> Style {
        Style {
            tab: TabKind::File,
            comparison: TabKind::File,
            canonical_paths: true,
            own_format_bar: true,
            fixed_insets: true,
            splat_in_context_menu: true,
            redraw_painted_lines: true,
        }
    }
    fn settings(&self) -> Settings {
        let editor = app().config().editor.clone();
        Settings {
            font_size: editor.font_size,
            vim_mode: editor.vim,
            vim_clipboard: editor.vim_clipboard,
            show_whitespace: editor.show_whitespace,
            wrap: editor.wrap,
            sticky_lines: if editor.sticky_scroll {
                Settings::default().sticky_lines
            } else {
                0
            },
        }
    }
    fn set_vim_mode(&self, on: bool) {
        write(term_config::key::EDITOR_VIM, on);
    }
    fn set_show_whitespace(&self, on: bool) {
        write(term_config::key::EDITOR_SHOW_WHITESPACE, on);
    }
    fn bracket_colors(&self) -> bool {
        app().config().editor.bracket_colors
    }
}

impl ide_ui_editor::CopiesHost for EditorHost {
    fn copies(&self) -> Result<Recovery, NoCopies> {
        match crate::restore::seal_key() {
            Ok(key) => Ok(Recovery::sealed(
                ide_core::data_dir().join("recovery"),
                Arc::new(Key(key, term_seal::Purpose::Recovery)),
            )),
            Err(SealError::Waiting | SealError::LaneRefused) => Err(NoCopies::Waiting),
            Err(error) => Err(NoCopies::Never(error.to_string())),
        }
    }
    fn history(&self) -> Option<History> {
        local_history()
    }
}

impl ide_ui_editor::DiskHost for EditorHost {
    fn store(&self, path: &Path) -> Option<Arc<dyn ide_document::Store>> {
        ide_ui_remote::store_of(path)
    }
    fn charset(&self, path: &Path) -> Option<ide_document::Charset> {
        crate::encodings::chosen(path)
    }
    fn set_charset(&self, path: &Path, charset: Option<ide_document::Charset>) {
        crate::encodings::choose(path, charset);
    }
}

impl ide_ui_editor::EventsHost for EditorHost {
    fn set_tab_dirty(&self, workspace: WorkspaceId, tab: TabId, dirty: bool) {
        if let Some((window, _)) = find(workspace)
            && let Some(tab) = window.hosted(workspace, tab)
        {
            tab.set_dirty(dirty);
        }
    }
    fn saved(&self, workspace: WorkspaceId, path: &Path, _renamed: bool) {
        if let Some((_, workspace)) = find(workspace)
            && path.starts_with(&workspace.base)
        {
            ide_ui_git::changed(&workspace.base);
        }
    }
    fn opened(&self, workspace: WorkspaceId, editor: EditorSerial, path: &Path) {
        crate::preview_tab::opened(workspace, editor, path);
    }
    fn edited(&self, editor: EditorSerial, path: Option<&Path>) {
        crate::preview_tab::edited(editor, path);
    }
    fn closing(&self, editor: EditorSerial) {
        crate::preview_tab::closing(editor);
    }
    fn stage_resolved(&self, workspace: WorkspaceId, path: &Path, content: Option<Vec<u8>>) {
        if find(workspace).is_some() {
            ide_ui_git::stage_resolved(&crate::panels::git_state(), &Handle::new(workspace), path, content);
        }
    }
}

impl ide_ui_editor::PreviewsHost for EditorHost {
    fn toggle_preview(&self, workspace: WorkspaceId, editor: EditorSerial) {
        crate::preview_tab::toggle(workspace, editor);
    }
    fn preview_shown(&self, editor: EditorSerial) -> bool {
        crate::preview_tab::shown(editor)
    }
}

impl ide_ui_editor::ToolsHost for EditorHost {}

fn write(place: term_config::Key, on: bool) {
    let written = crate::settings::apply(|doc| {
        doc.set(place, on);
        Ok(true)
    });
    if let Err(error) = written {
        ide_core::diag::report("an editor setting", error);
    }
}

/// Once, before the first window opens.
pub(crate) fn install() {
    ide_ui_editor::install(&HOST);
}

fn font_size() -> f64 {
    app().config().editor.font_size
}

fn find(workspace: WorkspaceId) -> Option<(Rc<Window>, Rc<crate::workspace::Workspace>)> {
    crate::window::with_workspace(workspace)
}

fn selected(window: &Window) -> Option<Handle> {
    if window.is_quick() {
        return None;
    }
    let workspace = window.selected_workspace()?;
    Some(Handle::new(workspace.id))
}

pub(crate) fn open_in(workspace: WorkspaceId, path: &Path, preview: bool) {
    if crate::preview_tab::open_document(workspace, path) {
        return;
    }
    ide_ui_editor::open_tab(&Handle::new(workspace), path, font_size(), preview);
}

#[cfg(feature = "selftest")]
pub(crate) fn open(window: &Window, path: &Path) {
    match selected(window) {
        Some(workspace) => open_in(workspace.id(), path, false),
        None => objc2_app_kit::NSBeep(),
    }
}

pub(crate) fn ask_and_open(window: &Window) {
    let (Some(workspace), Some(ns_window)) = (selected(window), window.front_ns_window()) else {
        return objc2_app_kit::NSBeep();
    };
    let panel = NSOpenPanel::openPanel(app().mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(true);
    panel.setPrompt(Some(&ns(t("Öffnen"))));
    if let Some(base) = workspace.project_root() {
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&ns(&base.to_string_lossy()))));
    }
    let chosen = panel.clone();
    let handler = RcBlock::new(move |response: NSModalResponse| {
        guarded((), || {
            if response != NSModalResponseOK {
                return;
            }
            let paths: Vec<PathBuf> = chosen
                .URLs()
                .iter()
                .filter_map(|url| url.path())
                .map(|path| PathBuf::from(path.to_string()))
                .collect();
            for path in paths {
                open_in(workspace.id(), &path, false);
            }
        });
    });
    panel.beginSheetModalForWindow_completionHandler(&ns_window, &handler);
}

pub(crate) fn new_file(window: &Window) {
    match selected(window) {
        Some(workspace) => ide_ui_editor::new_untitled(&workspace, font_size()),
        None => objc2_app_kit::NSBeep(),
    }
}

pub(crate) fn save_all() {
    ide_ui_editor::save_every(Box::new(|_| ()));
}

pub(crate) fn kept(workspace: WorkspaceId, tab: &Tab) -> Option<PathBuf> {
    tab.as_hosted().filter(|hosted| hosted.kind() == TabKind::File)?;
    let (path, _) = ide_ui_editor::tab_document(&Handle::new(workspace), tab.id)?;
    path
}

pub(crate) fn reopen(window: &Rc<Window>, workspace: WorkspaceId, path: &Path) -> Option<TabId> {
    if !path.is_file() {
        return None;
    }
    let document = ide_document::Document::open(path).ok()?;
    let host = NSView::new(app().mtm);
    let key = ide_ui_editor::tab_key(path);
    let title = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let id = window.add_hosted(workspace, TabKind::File, Some(key), &title, host.clone())?;
    let handle = Handle::new(workspace);
    ide_ui_editor::attach_restored(&handle, id, &host, document, font_size(), RecoveryId::new());
    Some(id)
}

pub(crate) fn offer_recovered() {
    if crate::restore::seal_key() == Err(SealError::Waiting) {
        crate::restore::when_key(|| ide_core::main_soon(|| guarded((), open_recovered)));
        return;
    }
    open_recovered();
}

fn open_recovered() {
    let pending = ide_ui_editor::pending_copies();
    if pending.is_empty() {
        return;
    }
    let Some(app) = try_app() else { return };
    let front = app.front().and_then(|window| selected(&window));
    let windows = app.windows();
    for copy in pending {
        let holder = copy.path.as_ref().or(copy.project.as_ref()).and_then(|path| {
            windows.iter().find_map(|window| {
                let workspace = window
                    .workspaces()
                    .into_iter()
                    .find(|workspace| path.starts_with(&workspace.base))?;
                Some(Handle::new(workspace.id))
            })
        });
        if let Some(workspace) = holder.or(front) {
            ide_ui_editor::bring_back(&workspace, &copy.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ide_core::testing::Scratch;

    fn key(byte: u8) -> Arc<Key> {
        Arc::new(Key([byte; term_seal::KEY_LEN], term_seal::Purpose::Recovery))
    }

    #[test]
    fn no_file_of_a_copy_holds_its_text_path_or_title_in_plain_text() {
        let dir = Scratch::new("recovery-sealed");
        let path = dir.path().join("geheime-notizen.txt");
        std::fs::write(&path, "der alte Stand der Datei\n").unwrap();
        let mut document = ide_document::Document::open(&path).unwrap();
        document
            .apply(ide_document::Edit {
                range_utf16: 0..0,
                text: "Kennwort hunter2 ".into(),
            })
            .unwrap();
        let recovery = Recovery::sealed(dir.path().join("recovery"), key(5));
        let id = RecoveryId::new();
        recovery
            .store(
                &id,
                &document.snapshot(),
                Some("Notizen"),
                Some(std::path::Path::new("/projekte/geheim")),
            )
            .unwrap();
        let mut files = 0;
        for entry in std::fs::read_dir(recovery.dir()).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            files += 1;
            for plain in [
                "hunter2",
                "der alte Stand",
                "geheime-notizen",
                "Notizen",
                "/projekte/geheim",
                "version",
            ] {
                assert!(
                    !bytes.windows(plain.len()).any(|part| part == plain.as_bytes()),
                    "{plain} lies on disk in plain text"
                );
            }
        }
        assert_eq!(files, 3, "text, base and description");
        let back = recovery.restore(&id).unwrap();
        assert_eq!(back.pending.title.as_deref(), Some("Notizen"));
        assert_eq!(
            back.into_document().text().to_string(),
            "Kennwort hunter2 der alte Stand der Datei\n"
        );

        let other = Recovery::sealed(recovery.dir().to_path_buf(), key(6));
        assert!(other.pending().unwrap().is_empty(), "another key opens nothing");
        assert_eq!(other.damaged().unwrap(), std::slice::from_ref(&id));
        assert_eq!(
            other.restore(&id).err().map(|error| error.kind()),
            Some(io::ErrorKind::InvalidData)
        );
    }
}
