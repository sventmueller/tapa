//! The file list of a workspace's sidebar entry in the app (E22): the app is `ide-ui-files`' `Host` for where a file
//! opens and what follows a change on disk.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ide_ui_common::workspace_host::WorkspaceId;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::NSMenuItem;

thread_local! {
    static STATE: Rc<ide_ui_files::State> = Rc::new(ide_ui_files::State::default());
}

/// The file lists' state in the running app.
pub(crate) fn state() -> Rc<ide_ui_files::State> {
    STATE.with(Rc::clone)
}

/// The app as the file lists' host.
struct FilesHost;

static HOST: FilesHost = FilesHost;

impl ide_ui_files::Host for FilesHost {
    fn state(&self) -> Rc<ide_ui_files::State> {
        state()
    }

    fn style(&self) -> ide_ui_files::Style {
        ide_ui_files::Style {
            panes: false,
            outdent: 6.0,
        }
    }

    fn open_file(&self, workspace: WorkspaceId, path: &Path, preview: bool) {
        crate::editor_tab::open_in(workspace, path, preview);
    }

    fn store(&self, root: &Path) -> Option<std::sync::Arc<dyn ide_document::Store>> {
        ide_ui_remote::store_of(root)
    }

    fn open_as_preview(&self, workspace: WorkspaceId, path: &Path) {
        crate::preview_tab::open_as_preview(workspace, path);
    }

    fn open_in_browser_tab(&self, workspace: WorkspaceId, path: &Path) {
        let url = objc2_foundation::NSURL::fileURLWithPath(&ide_ui_common::util::ns(&path.to_string_lossy()));
        let address = url.absoluteString().map(|address| address.to_string());
        let _ = ide_ui_browser::open_tab(crate::state::app().mtm, workspace, address.as_deref());
    }

    fn menu_item(&self, mtm: MainThreadMarker, path: &Path) -> Option<Retained<NSMenuItem>> {
        ide_ui_editor::open_in_splat_item(mtm, path)
    }

    fn files_changed(&self, dirs: &[PathBuf]) {
        ide_ui_editor::files_changed(dirs);
    }

    fn git_changed(&self, root: &Path) {
        ide_ui_editor::git_changed(root);
    }

    fn changed(&self, root: &Path) {
        ide_ui_git::changed(root);
    }

    fn show_ignored(&self) -> bool {
        crate::state::app().config().files.show_ignored
    }
}

/// Hands the file lists their host; once, before the first window opens.
pub(crate) fn install() {
    ide_ui_files::install(&HOST);
}
