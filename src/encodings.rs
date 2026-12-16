//! The encoding the user chose for each file (E346), kept unsealed beside the restored state like the recent folders.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

use ide_document::Charset;

const FILE: &str = "file-encodings.json";

thread_local! {
    static CHOSEN: RefCell<Option<BTreeMap<String, String>>> = const { RefCell::new(None) };
}

/// The encoding chosen for `path`; a file without one opens as UTF-8 or UTF-16.
pub(crate) fn chosen(path: &Path) -> Option<Charset> {
    with_chosen(|chosen| {
        chosen
            .get(path.to_string_lossy().as_ref())
            .and_then(|name| Charset::named(name))
    })
}

/// Keeps `charset` for `path`, or forgets the choice for `None`.
pub(crate) fn choose(path: &Path, charset: Option<Charset>) {
    let json = with_chosen(|chosen| {
        let key = path.to_string_lossy().into_owned();
        match charset {
            Some(charset) => chosen.insert(key, charset.name().to_string()),
            None => chosen.remove(&key),
        };
        serde_json::to_vec(chosen)
    });
    let Ok(json) = json else { return };
    let dir = crate::restore::folder();
    let queued = ide_core::lane::DISK.try_run(move || {
        let _ = std::fs::create_dir_all(&dir);
        if let Err(error) = ide_core::atomic_write::write(&dir.join(FILE), &json) {
            ide_core::diag::report("keeping the encoding of a file", &error);
        }
    });
    if let Err(refused) = queued {
        ide_core::diag::report("keeping the encoding of a file", format!("{refused:?}"));
    }
}

fn with_chosen<R>(then: impl FnOnce(&mut BTreeMap<String, String>) -> R) -> R {
    CHOSEN.with(|kept| {
        let mut kept = kept.borrow_mut();
        let chosen = kept.get_or_insert_with(|| read(&crate::restore::folder().join(FILE)));
        then(chosen)
    })
}

fn read(path: &Path) -> BTreeMap<String, String> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_is_not_there_or_not_json_reads_as_empty() {
        let dir = ide_core::testing::Scratch::new("file-encodings");
        let path = dir.path().join(FILE);
        assert!(read(&path).is_empty());
        std::fs::write(&path, b"[").unwrap();
        assert!(read(&path).is_empty());
        std::fs::write(&path, br#"{"/a.txt":"windows-1252"}"#).unwrap();
        assert_eq!(read(&path).get("/a.txt").map(String::as_str), Some("windows-1252"));
    }
}
