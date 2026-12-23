//! The folder in iCloud Drive and the files in it, through `NSFileCoordinator`, since iCloud fetches evicted files only
//! when they are read.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use block2::RcBlock;
use ide_core::guarded;
use ide_ui_common::util::ns;
use objc2::AllocAnyThread;
use objc2_foundation::{
    NSError, NSFileCoordinator, NSFileCoordinatorReadingOptions, NSFileCoordinatorWritingOptions, NSFileManager, NSURL,
};

use crate::SyncError;

pub(crate) fn icloud_drive() -> PathBuf {
    ide_core::paths::home().join("Library/Mobile Documents/com~apple~CloudDocs")
}

/// Named like the data folder, so debug and release builds keep apart and the product's name stays out (E19).
pub(crate) fn icloud_folder() -> PathBuf {
    let name = ide_core::paths::data_dir().file_name().map_or_else(
        || ide_core::identity().bundle_id.clone().into(),
        std::ffi::OsStr::to_os_string,
    );
    icloud_drive().join(name)
}

pub(crate) fn icloud_on() -> bool {
    NSFileManager::defaultManager().ubiquityIdentityToken().is_some() && icloud_drive().is_dir()
}

/// This Mac's id from the file at `path`, made there once and never synced.
pub(crate) fn device_id(path: &Path) -> io::Result<String> {
    if let Some(kept) = ide_core::atomic_write::read(path)? {
        let id = String::from_utf8(kept).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        return Ok(id.trim().to_string());
    }
    let mut bytes = [0u8; 8];
    io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut bytes)?;
    let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    ide_core::atomic_write::write(path, id.as_bytes())?;
    Ok(id)
}

/// `None` only where there is no such file.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, SyncError> {
    let outcome: RefCell<Option<io::Result<Vec<u8>>>> = RefCell::new(None);
    let block = RcBlock::new(|at: NonNull<NSURL>| {
        guarded((), || {
            // SAFETY: The coordinator hands a valid URL for the call.
            if let Some(path) = unsafe { at.as_ref() }.path() {
                *outcome.borrow_mut() = Some(std::fs::read(path.to_string()));
            }
        });
    });
    let coordinator = NSFileCoordinator::initWithFilePresenter(NSFileCoordinator::alloc(), None);
    let mut error = None;
    coordinator.coordinateReadingItemAtURL_options_error_byAccessor(
        &NSURL::fileURLWithPath(&ns(&path.to_string_lossy())),
        NSFileCoordinatorReadingOptions::empty(),
        Some(&mut error),
        &block,
    );
    drop(block);
    match outcome.into_inner() {
        Some(Ok(bytes)) => Ok(Some(bytes)),
        Some(Err(why)) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Some(Err(why)) => Err(SyncError::Io(why)),
        None => Err(refused(error, SyncError::NotRead)),
    }
}

pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), SyncError> {
    let outcome: RefCell<Option<io::Result<()>>> = RefCell::new(None);
    let block = RcBlock::new(|at: NonNull<NSURL>| {
        guarded((), || {
            // SAFETY: The coordinator hands a valid URL for the call.
            if let Some(path) = unsafe { at.as_ref() }.path() {
                let path = PathBuf::from(path.to_string());
                *outcome.borrow_mut() = Some(ide_core::atomic_write::write(&path, bytes));
            }
        });
    });
    let coordinator = NSFileCoordinator::initWithFilePresenter(NSFileCoordinator::alloc(), None);
    let mut error = None;
    coordinator.coordinateWritingItemAtURL_options_error_byAccessor(
        &NSURL::fileURLWithPath(&ns(&path.to_string_lossy())),
        NSFileCoordinatorWritingOptions::ForReplacing,
        Some(&mut error),
        &block,
    );
    drop(block);
    match outcome.into_inner() {
        Some(written) => written.map_err(SyncError::Io),
        None => Err(refused(error, SyncError::NotWritten)),
    }
}

fn refused(error: Option<objc2::rc::Retained<NSError>>, otherwise: SyncError) -> SyncError {
    error.map_or(otherwise, |error| {
        SyncError::Coordinator(error.localizedDescription().to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_macs_id_is_made_once_and_never_replaced_when_it_cannot_be_read() {
        let dir = ide_core::testing::scratch("device-id");
        let path = dir.join("data/device-id");
        let id = device_id(&path).unwrap();
        assert_eq!(id.len(), 16);
        assert_eq!(device_id(&path).unwrap(), id);

        let folder = dir.join("not-a-file");
        std::fs::create_dir(&folder).unwrap();
        assert!(device_id(&folder).is_err());
        assert!(folder.is_dir());
    }

    #[test]
    fn a_missing_file_is_told_from_one_that_cannot_be_read() {
        let dir = ide_core::testing::scratch("sync-read");
        assert_eq!(read(&dir.join("none.json")).unwrap(), None);
        write(&dir.join("some.json"), b"{}").unwrap();
        assert_eq!(read(&dir.join("some.json")).unwrap().as_deref(), Some(b"{}".as_slice()));
        std::fs::create_dir(dir.join("folder.json")).unwrap();
        assert!(matches!(read(&dir.join("folder.json")), Err(SyncError::Io(_))));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no scratch file stays");
    }
}
