//! Documents as they read in the app (E22): a Markdown editor's preview beside its text, and tabs for pictures, PDF
//! files and what Quick Look shows; `ide-ui-preview` builds them, the hosts of the editor and the file list call in
//! here.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_ui_common::text_view::EditorSerial;
use ide_ui_common::workspace_host::{TabId, TabKind, WorkspaceId};
use ide_ui_editor::find_editor;
use ide_ui_preview::{Pictures, State, Style};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSTextView, NSView};

use crate::state::app;

/// The size of the editors' text at which a preview shows splat's own.
const DEFAULT_FONT_SIZE: f64 = 13.0;

thread_local! {
    static STATE: Rc<State> = Rc::new(State::default());
}

fn state() -> Rc<State> {
    STATE.with(Rc::clone)
}

/// The app as the previews' host.
struct PreviewHost;

static HOST: PreviewHost = PreviewHost;

impl ide_ui_preview::Host for PreviewHost {
    fn state(&self) -> Rc<State> {
        state()
    }

    fn style(&self) -> Style {
        Style {
            pictures: Pictures::Decoder,
            document_tab: TabKind::File,
            default_font_size: DEFAULT_FONT_SIZE,
        }
    }

    fn text_view(&self, editor: EditorSerial) -> Option<Retained<NSTextView>> {
        find_editor(editor).map(Retained::into_super)
    }

    fn text(&self, editor: EditorSerial) -> Option<ide_document::Text> {
        Some(find_editor(editor)?.document().text().clone())
    }

    fn path(&self, editor: EditorSerial) -> Option<PathBuf> {
        find_editor(editor)?.document().path().map(Path::to_path_buf)
    }

    fn font_size(&self, _editor: EditorSerial) -> f64 {
        app().config().editor.font_size
    }

    fn top_byte(&self, editor: EditorSerial) -> Option<usize> {
        ide_ui_editor::top_byte(&*find_editor(editor)?)
    }

    fn byte_y(&self, editor: EditorSerial, byte: usize, near: bool) -> Option<f64> {
        let view = find_editor(editor)?;
        if near {
            ide_ui_editor::byte_y_near(&view, byte)
        } else {
            ide_ui_editor::byte_y(&view, byte)
        }
    }

    fn show_beside(
        &self,
        _workspace: WorkspaceId,
        editor: EditorSerial,
        _title: &str,
        page: Retained<NSView>,
    ) -> Option<TabId> {
        if let Some(view) = find_editor(editor) {
            ide_ui_editor::set_beside(&view, Some(&page));
        }
        None
    }

    fn hide_beside(&self, editor: EditorSerial) {
        if let Some(view) = find_editor(editor) {
            ide_ui_editor::set_beside(&view, None);
        }
    }

    fn document_key(&self, path: &Path) -> String {
        format!("view:{}", ide_ui_editor::tab_key(path))
    }

    fn drawing_key(&self, path: &Path) -> String {
        format!("drawing:{}", ide_ui_editor::tab_key(path))
    }
}

/// Installs the previews' host and tells the render path where its page lies; once, before the first window opens.
pub(crate) fn start(mtm: MainThreadMarker) {
    ide_ui_preview::install(&HOST);
    ide_ui_preview::start(mtm);
}

/// The settings changed: the previews follow the editors' text size.
pub(crate) fn settings_changed() {
    ide_ui_preview::font_size_changed(&state(), app().config().editor.font_size);
}

/// The user opened `path` in `editor`; a preview opens only when asked for.
pub(crate) fn opened(_workspace: WorkspaceId, _editor: EditorSerial, _path: &Path) {}

/// The text of `editor` changed, which its preview follows.
pub(crate) fn edited(editor: EditorSerial, _path: Option<&Path>) {
    ide_ui_preview::edited(&state(), editor);
}

/// "Vorschau daneben ein-/ausblenden" in the Markdown document of `editor`.
pub(crate) fn toggle(workspace: WorkspaceId, editor: EditorSerial) {
    ide_ui_preview::toggle_beside(&state(), workspace, editor);
}

/// Whether a preview shows beside `editor`.
pub(crate) fn shown(editor: EditorSerial) -> bool {
    ide_ui_preview::is_followed(&state(), editor)
}

/// The editor `editor` is about to close, and its preview with it.
pub(crate) fn closing(editor: EditorSerial) {
    ide_ui_preview::editor_closing(&state(), editor);
}

/// "Als Vorschau öffnen": the drawing of the SVG file `path`, decoded by the sandboxed service.
pub(crate) fn open_as_preview(workspace: WorkspaceId, path: &Path) {
    ide_ui_preview::open_drawing(workspace, path);
}

/// Opens `path` in a tab that shows it when it is a picture, a PDF or what Quick Look shows; `false` for a file an
/// editor should take.
pub(crate) fn open_document(workspace: WorkspaceId, path: &Path) -> bool {
    ide_ui_preview::open_document(workspace, path, false)
}
