//! The Objective-C side of an agent tab: the timeline's data source and delegate, the composer's delegate, and the
//! target of every control in the tab. Each call finds the tab by its key and hands over.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSControl, NSControlTextEditingDelegate, NSMenuItem, NSTableColumn, NSTableRowView, NSTableView,
    NSTableViewDataSource, NSTableViewDelegate, NSTextDelegate, NSTextView, NSTextViewDelegate, NSView,
};
use objc2_foundation::{NSNotification, NSObjectProtocol};
use objc2_quartz_core::CADisplayLink;

use super::cards::{Part, unpack};
use super::tab::AgentTab;
use crate::AgentKey;
use crate::common::util::guarded;

pub(crate) struct TargetIvars {
    key: AgentKey,
}

/// The tag of the control or menu item that sent an action.
pub(crate) fn tag(sender: Option<&AnyObject>) -> isize {
    let Some(sender) = sender else { return -1 };
    if let Some(item) = sender.downcast_ref::<NSMenuItem>() {
        return item.tag();
    }
    sender.downcast_ref::<NSControl>().map_or(-1, |control| control.tag())
}

fn row(row: isize) -> usize {
    usize::try_from(row).unwrap_or(usize::MAX)
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `AgentTarget` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TermAgentAgentTarget"]
    #[ivars = TargetIvars]
    pub(crate) struct AgentTarget;

    unsafe impl NSObjectProtocol for AgentTarget {}

    unsafe impl NSControlTextEditingDelegate for AgentTarget {}

    unsafe impl NSTableViewDataSource for AgentTarget {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn rows(&self, _table: &NSTableView) -> isize {
            guarded(0, || {
                self.tab().map_or(0, |tab| isize::try_from(tab.timeline().table_rows()).unwrap_or(0))
            })
        }
    }

    unsafe impl NSTableViewDelegate for AgentTarget {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, _table: &NSTableView, _column: Option<&NSTableColumn>, index: isize) -> Option<Retained<NSView>> {
            guarded(None, || self.tab()?.timeline().cell(row(index)))
        }

        #[unsafe(method(tableView:heightOfRow:))]
        fn height_of(&self, _table: &NSTableView, index: isize) -> f64 {
            guarded(20.0, || self.tab().map_or(20.0, |tab| tab.timeline().row_height(row(index))))
        }

        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_view(&self, _table: &NSTableView, index: isize) -> Option<Retained<NSTableRowView>> {
            guarded(None, || Some(self.tab()?.timeline().row_view(row(index))))
        }
    }

    unsafe impl NSTextDelegate for AgentTarget {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, _notification: &NSNotification) {
            guarded((), || {
                if let Some(tab) = self.tab() {
                    tab.composer_changed();
                }
            });
        }
    }

    unsafe impl NSTextViewDelegate for AgentTarget {
        #[unsafe(method(textView:doCommandBySelector:))]
        fn do_command(&self, _view: &NSTextView, command: Sel) -> bool {
            guarded(false, || self.tab().is_some_and(|tab| tab.composer_command(command)))
        }
    }

    impl AgentTarget {
        #[unsafe(method(termAgentGlide:))]
        fn glide(&self, link: &CADisplayLink) {
            guarded((), || {
                if let Some(tab) = self.tab() {
                    tab.timeline().glide_frame(link);
                }
            });
        }

        #[unsafe(method(termAgentToggle:))]
        fn toggle(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, what| {
                if let Some(part) = Part::from_tag(what) {
                    tab.timeline().toggle(id, part);
                }
            });
        }



        #[unsafe(method(termAgentPermission:))]
        fn permission(&self, sender: Option<&AnyObject>) {
            let view = sender.and_then(|s| s.downcast_ref::<NSView>()).map(NSView::retain);
            self.on_entry(sender, |tab, id, what| tab.request(id).permission(what, view.as_deref()));
        }

        #[unsafe(method(termAgentAllowRule:))]
        fn allow_rule(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, what| tab.request(id).allow_rule(usize::from(what)));
        }

        #[unsafe(method(termAgentAnswer:))]
        fn answer(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, what| tab.request(id).answer(what >> 4, what & 0xf));
        }

        #[unsafe(method(termAgentAnswerOther:))]
        fn answer_other(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, what| tab.request(id).answer_other(what));
        }

        #[unsafe(method(termAgentPlan:))]
        fn plan(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, what| tab.request(id).plan(what));
        }








        #[unsafe(method(termAgentStopTask:))]
        fn stop_task(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, _| tab.request(id).stop_task_of());
        }

        #[unsafe(method(termAgentBackground:))]
        fn background(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, _| tab.request(id).move_to_background());
        }

        #[unsafe(method(termAgentShowOutput:))]
        fn show_output(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, _| tab.request(id).show_output_of());
        }

        #[unsafe(method(termAgentOpenPath:))]
        fn open_path(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, _| tab.open_path_of(id));
        }

        #[unsafe(method(termAgentSignIn:))]
        fn sign_in(&self, sender: Option<&AnyObject>) {
            let index = usize::try_from(tag(sender)).unwrap_or(0);
            self.on_tab(|tab| tab.sign_in(index));
        }


        #[unsafe(method(termAgentSend:))]
        fn send(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::send_or_stop);
        }

        #[unsafe(method(termAgentAttach:))]
        fn attach(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::attach);
        }

        #[unsafe(method(termAgentSlash:))]
        fn slash(&self, sender: Option<&AnyObject>) {
            self.on_menu(sender, |tab, view| tab.menus.slash(tab, view));
        }

        #[unsafe(method(termAgentPickCommand:))]
        fn pick_command(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.menus.pick_command(tab, index));
        }

        #[unsafe(method(termAgentModelMenu:))]
        fn model_menu(&self, sender: Option<&AnyObject>) {
            self.on_menu(sender, |tab, view| tab.menus.model(tab, view));
        }

        #[unsafe(method(termAgentPickModel:))]
        fn pick_model(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.menus.pick_model(tab, index));
        }

        #[unsafe(method(termAgentPickEffort:))]
        fn pick_effort(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.menus.pick_effort(tab, index));
        }

        #[unsafe(method(termAgentModeMenu:))]
        fn mode_menu(&self, sender: Option<&AnyObject>) {
            self.on_menu(sender, |tab, view| tab.menus.mode(tab, view));
        }

        #[unsafe(method(termAgentPickMode:))]
        fn pick_mode(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.menus.pick_mode(tab, index));
        }

        #[unsafe(method(termAgentSandbox:))]
        fn sandbox(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::toggle_sandbox);
        }

        #[unsafe(method(termAgentRemoveAttachment:))]
        fn remove_attachment(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, AgentTab::remove_attachment);
        }

        #[unsafe(method(termAgentRemoveQueued:))]
        fn remove_queued(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, AgentTab::remove_queued);
        }

        #[unsafe(method(termAgentBookmark:))]
        fn bookmark(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::toggle_bookmark);
        }

        #[unsafe(method(termAgentHistory:))]
        fn history(&self, sender: Option<&AnyObject>) {
            self.on_menu(sender, |tab, view| tab.menus.history(tab, view));
        }

        #[unsafe(method(termAgentOpenPast:))]
        fn open_past(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.menus.open_past(tab, index));
        }

        #[unsafe(method(termAgentNewSession:))]
        fn new_session(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::new_session);
        }

        #[unsafe(method(termAgentRename:))]
        fn rename(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::rename);
        }

        #[unsafe(method(termAgentSuggest:))]
        fn suggest(&self, sender: Option<&AnyObject>) {
            self.on_index(sender, |tab, index| tab.suggestions.pick(tab, index));
        }

        #[unsafe(method(termAgentUseSelection:))]
        fn use_selection(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::use_selection);
        }

        #[unsafe(method(termAgentSubagentList:))]
        fn subagent_list(&self, sender: Option<&AnyObject>) {
            let view = sender.and_then(|s| s.downcast_ref::<NSView>()).map(NSView::retain);
            self.on_tab(|tab| tab.show_work(crate::work::Part::Subagents, view.as_deref()));
        }

        #[unsafe(method(termAgentBackgroundList:))]
        fn background_list(&self, sender: Option<&AnyObject>) {
            let view = sender.and_then(|s| s.downcast_ref::<NSView>()).map(NSView::retain);
            self.on_tab(|tab| tab.show_work(crate::work::Part::Background, view.as_deref()));
        }

        #[unsafe(method(termAgentRemoteControl:))]
        fn remote_control(&self, sender: Option<&AnyObject>) {
            self.on_menu(sender, AgentTab::remote_control);
        }

        #[unsafe(method(termAgentRemoteControlAction:))]
        fn remote_control_action(&self, sender: Option<&AnyObject>) {
            let action = tag(sender);
            self.on_tab(|tab| tab.menus.remote_action(tab, action));
        }

        #[unsafe(method(termAgentFocusView:))]
        fn focus_view(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::toggle_focus_view);
        }

        #[unsafe(method(termAgentCopy:))]
        fn copy(&self, sender: Option<&AnyObject>) {
            self.on_entry(sender, |tab, id, _| tab.copy_entry(id));
            if let Some(button) = sender.and_then(|s| s.downcast_ref::<objc2_app_kit::NSButton>()) {
                crate::common::util::acknowledge(button, "checkmark", splat_i18n::t("Kopiert"));
            }
        }

        #[unsafe(method(termAgentTrust:))]
        fn trust(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::trust_workspace);
        }

        #[unsafe(method(termAgentRetry:))]
        fn retry(&self, _sender: Option<&AnyObject>) {
            self.on_tab(AgentTab::retry);
        }

        #[unsafe(method(termAgentInstall:))]
        fn install(&self, _sender: Option<&AnyObject>) {
            self.on_tab(|tab| tab.launcher.install_agent(tab));
        }

    }
);

impl AgentTarget {
    pub(crate) fn new(mtm: MainThreadMarker, key: AgentKey) -> Retained<AgentTarget> {
        let this = Self::alloc(mtm).set_ivars(TargetIvars { key });
        // SAFETY: NSObject's initializer, called once on the newly allocated object.
        unsafe { msg_send![super(this), init] }
    }

    fn tab(&self) -> Option<std::rc::Rc<AgentTab>> {
        super::get(self.ivars().key)
    }

    fn on_tab(&self, f: impl FnOnce(&AgentTab)) {
        guarded((), || {
            if let Some(tab) = self.tab() {
                f(&tab);
            }
        });
    }

    fn on_entry(&self, sender: Option<&AnyObject>, f: impl FnOnce(&AgentTab, u64, u8)) {
        guarded((), || {
            if let (Some(tab), Some((id, what))) = (self.tab(), unpack(tag(sender))) {
                f(&tab, id, what);
            }
        });
    }

    fn on_index(&self, sender: Option<&AnyObject>, f: impl FnOnce(&AgentTab, usize)) {
        guarded((), || {
            if let (Some(tab), Ok(index)) = (self.tab(), usize::try_from(tag(sender))) {
                f(&tab, index);
            }
        });
    }

    fn on_menu(&self, sender: Option<&AnyObject>, f: impl FnOnce(&AgentTab, &NSView)) {
        guarded((), || {
            let view = sender.and_then(|s| s.downcast_ref::<NSView>());
            if let (Some(tab), Some(view)) = (self.tab(), view) {
                f(&tab, view);
            }
        });
    }
}
