//! The built-in themes (F162): the Ghostty folder of the iTerm2-Color-Schemes collection (MIT), copied into the app's
//! resources with its license; nothing is fetched while building.

use std::path::Path;

use crate::{Error, files, root};

pub(crate) fn import(source: &Path) -> Result<(), Error> {
    let target = root().join("resources/themes");
    crate::files::create_dir_all(&target)?;
    let mut count = 0;
    for entry in files::read_dir(source)?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let text = crate::files::read_to_string(&path)?;
        if !(text.contains("background") && text.contains("foreground")) {
            continue;
        }
        crate::files::write(target.join(entry.file_name()), text)?;
        count += 1;
    }
    let license = source.parent().map(|checkout| checkout.join("LICENSE"));
    if let Some(license) = license.filter(|license| license.exists()) {
        crate::files::copy(license, root().join("resources/themes-LICENSE"))?;
    }
    println!("themes: {count} copied");
    Ok(())
}
