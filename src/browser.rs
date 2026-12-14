//! The browser tabs (E22), for which the app is `ide-ui-browser`'s `Host`.

use std::cell::OnceCell;
use std::rc::Rc;

use ide_ui_common::workspace_host::{TabId, TabKind, WorkspaceId};

use crate::state::app;
use crate::tab::Tab;
use crate::window::Window;

struct BrowserHost;

static HOST: BrowserHost = BrowserHost;

thread_local! {
    static STATE: OnceCell<Rc<ide_ui_browser::State>> = const { OnceCell::new() };
}

pub(crate) fn state() -> Rc<ide_ui_browser::State> {
    STATE.with(|state| state.get_or_init(Rc::default).clone())
}

impl ide_ui_browser::Host for BrowserHost {
    fn state(&self) -> Rc<ide_ui_browser::State> {
        state()
    }

    fn search_engine(&self) -> term_config::SearchEngine {
        app().config().browser.search_engine
    }

    fn is_selftest(&self) -> bool {
        cfg!(feature = "selftest") && std::env::var_os("TAPA_SELFTEST").is_some()
    }
}

/// Once, before the first window opens.
pub(crate) fn install() {
    ide_ui_browser::install(&HOST);
}

pub(crate) fn open(window: &Window, url: Option<&str>) {
    let Some(workspace) = window.selected_workspace() else {
        return;
    };
    if window.is_quick() {
        return objc2_app_kit::NSBeep();
    }
    let _ = ide_ui_browser::open_tab(app().mtm, WorkspaceId::new(workspace.id), url);
}

pub(crate) fn kept(workspace: u64, tab: &Tab) -> Option<String> {
    tab.as_hosted().filter(|hosted| hosted.kind() == TabKind::Browser)?;
    ide_ui_browser::url_of_tab(WorkspaceId::new(workspace), TabId::new(tab.id))
}

/// Loads only once it first shows.
pub(crate) fn reopen(workspace: u64, url: &str) -> Option<u64> {
    ide_ui_browser::open_restored_tab(app().mtm, WorkspaceId::new(workspace), url).map(TabId::get)
}
