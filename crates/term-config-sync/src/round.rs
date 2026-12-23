//! A round of the sync: [`decide`] only reads, and [`keep`] writes this Mac's file once the app applied the decision.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ide_core::explain::Explain;
use ide_settings_sync::{DeviceFile, Inputs, Round};
use serde_json::{Map, Value};

use crate::{SyncError, folder, values};

pub(crate) struct Decision {
    pub(crate) round: Round,
    /// The values of this Mac it was made from.
    pub(crate) local: Map<String, Value>,
    /// This Mac's file and what it holds now.
    own: PathBuf,
    held: Option<Vec<u8>>,
}

pub(crate) fn decide(folder: &Path, device: &str, config: &Path) -> Result<Decision, SyncError> {
    let own_path = folder.join(format!("{device}.json"));
    let mut others = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(SyncError::Io)?.flatten() {
        let path = entry.path();
        if path == own_path || path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        match folder::read(&path) {
            Ok(Some(bytes)) => others.extend(
                serde_json::from_slice::<DeviceFile>(&bytes)
                    .ok()
                    .filter(|file| file.device != device),
            ),
            Ok(None) => {}
            Err(why) => ide_core::diag::report("reading another Mac's settings", why.explain()),
        }
    }
    let held = folder::read(&own_path)?;
    // Without its own file this Mac counts as new, and older values of the others would win over what is set here.
    let own = held
        .as_deref()
        .map(|bytes| match serde_json::from_slice::<DeviceFile>(bytes) {
            Ok(file) if file.device == device => Ok(file),
            _ => Err(SyncError::OwnFile(own_path.clone())),
        })
        .transpose()?;
    let text = match std::fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(SyncError::Io(error)),
    };
    let local = values::flatten(&text).map_err(SyncError::Settings)?;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let inputs = Inputs {
        device,
        others: &others,
        local: &local,
        shared: &values::shared,
        schema: u64::from(term_config::VERSION),
        migrate: &values::migrate,
        now,
    };
    Ok(Decision {
        round: ide_settings_sync::round(own, &inputs),
        local,
        own: own_path,
        held,
    })
}

pub(crate) fn keep(decision: &Decision) -> Result<(), SyncError> {
    let bytes = serde_json::to_vec_pretty(&decision.round.own).map_err(SyncError::Encode)?;
    // Writing an unchanged file would wake this Mac's own presenter into another round.
    if decision.held.as_deref() == Some(bytes.as_slice()) {
        return Ok(());
    }
    folder::write(&decision.own, &bytes)
}
