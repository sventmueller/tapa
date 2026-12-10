//! The iPhone companion app, which shows and steers this Mac's workspaces over iCloud.

use serde::{Deserialize, Serialize};

/// Whether the iPhone may see and steer this Mac.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Iphone {
    /// Writes the workspaces, terminals and agent threads to iCloud and carries out the iPhone's commands; off, the
    /// app writes nothing there and reads no commands.
    pub enabled: bool,
}
