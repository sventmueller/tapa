//! The small JSON files the app keeps for itself: one that cannot be read stays as it is, so nothing is written over
//! what a newer version or a damaged disk left there.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// What the file at `path` holds, the default without one; `None` for a file that cannot be read.
pub(crate) fn read<T: DeserializeOwned + Default>(path: &Path, what: &str) -> Option<T> {
    match ide_core::atomic_write::read_json(path) {
        Ok(found) => Some(found.unwrap_or_default()),
        Err(error) => {
            ide_core::diag::report(what, &error);
            None
        }
    }
}

/// Writes `value` to the file at `path` unless that holds something that cannot be read; whether it did.
pub(crate) fn write<T: Serialize + DeserializeOwned + Default>(path: &Path, value: &T, what: &str) -> bool {
    if read::<T>(path, what).is_none() {
        return false;
    }
    let written = ide_core::atomic_write::write_json(path, value);
    if let Err(error) = &written {
        ide_core::diag::report(what, error);
    }
    written.is_ok()
}

/// Has `change` change what the file at `path` holds and writes it back if that says so; whether the file holds it now.
pub(crate) fn update<T: Serialize + DeserializeOwned + Default>(
    path: &Path,
    what: &str,
    change: impl FnOnce(&mut T) -> bool,
) -> bool {
    let Some(mut value) = read::<T>(path, what) else {
        return false;
    };
    if !change(&mut value) {
        return true;
    }
    let written = ide_core::atomic_write::write_json(path, &value);
    if let Err(error) = &written {
        ide_core::diag::report(what, error);
    }
    written.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_cannot_be_read_is_neither_reset_nor_written_over() {
        let dir = ide_core::testing::scratch("kept");
        let path = dir.join("list.json");
        assert_eq!(read::<Vec<u8>>(&path, "a list"), Some(Vec::new()), "no file yet");
        assert!(write(&path, &vec![1_u8], "a list"));
        assert!(update(&path, "a list", |list: &mut Vec<u8>| {
            list.push(2);
            true
        }));
        assert_eq!(read::<Vec<u8>>(&path, "a list"), Some(vec![1, 2]));

        let damaged = br#"{"written": "by a newer version"}"#;
        std::fs::write(&path, damaged).unwrap();
        assert_eq!(read::<Vec<u8>>(&path, "a list"), None);
        assert!(!write(&path, &vec![3_u8], "a list"));
        assert!(!update(&path, "a list", |_: &mut Vec<u8>| panic!("nothing was read")));
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
        assert_eq!(std::fs::read(ide_core::atomic_write::bad_copy(&path)).unwrap(), damaged);
    }
}
