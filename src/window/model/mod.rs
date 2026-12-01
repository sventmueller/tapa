//! The decisions of a window without AppKit, in the style of `term-panes`: what a close asks and ends, how windows come
//! together as tab groups, which tab and workspace come forward, what a restore keeps and opens again, which panel
//! shows, what the sidebars follow, and when the windows of a workspace off screen go. The window carries them out on
//! its native windows.

pub(super) mod away;
pub(super) mod closing;
pub(super) mod frames;
pub(super) mod groups;
pub(super) mod panels;
pub(super) mod reports;
pub(super) mod restore;
pub(super) mod sidebar;
pub(super) mod tabs;
pub(super) mod workspaces;
