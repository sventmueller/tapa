//! The folders workspaces were last opened in (E22), kept unsealed beside the restored state, as paths are no secret
//! worth sealing.

use std::path::{Path, PathBuf};

const MOST: usize = 10;
const FILE: &str = "recent-folders.json";

pub(crate) fn folders() -> Vec<PathBuf> {
    read(&crate::restore::folder().join(FILE))
        .into_iter()
        .filter(|folder| folder.is_dir())
        .collect()
}

pub(crate) fn used(folder: &Path) {
    let dir = crate::restore::folder();
    let path = dir.join(FILE);
    let list = with(read(&path), folder);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_vec(&list)
        && let Err(error) = ide_core::atomic_write::write(&path, &json)
    {
        ide_core::diag::report("storing the recent folders", &error);
    }
}

fn read(path: &Path) -> Vec<PathBuf> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn with(mut list: Vec<PathBuf>, folder: &Path) -> Vec<PathBuf> {
    list.retain(|known| known != folder);
    list.insert(0, folder.to_path_buf());
    list.truncate(MOST);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_used_again_moves_to_the_front_and_the_list_stays_short() {
        let list = with(vec!["/a".into(), "/b".into()], Path::new("/b"));
        assert_eq!(list, [PathBuf::from("/b"), PathBuf::from("/a")]);
        let mut long = Vec::new();
        for n in 0..20 {
            long = with(long, Path::new(&format!("/{n}")));
        }
        assert_eq!(long.len(), MOST);
        assert_eq!(long[0], PathBuf::from("/19"));
    }

    #[test]
    fn a_list_that_is_not_there_or_not_json_reads_as_empty() {
        let dir = std::env::temp_dir().join(format!("tapa-recent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        assert!(read(&path).is_empty());
        std::fs::write(&path, b"{").unwrap();
        assert!(read(&path).is_empty());
        std::fs::write(&path, br#"["/a","/b"]"#).unwrap();
        assert_eq!(read(&path), [PathBuf::from("/a"), PathBuf::from("/b")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
