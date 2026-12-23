//! The page of splat's hidden renderer of formulas and diagrams, copied into the bundle's resources without the
//! libraries of splat's formula field, the large libraries packed as `splat_render::scheme` unpacks them.

use std::path::Path;

use crate::{Error, files};

const PAGE: &str = "render.html";

pub(crate) const FORMULA_FIELD: [&str; 4] = [
    "mathlive.min.js",
    "mathlive-fonts",
    "mathfield-page.js",
    "LICENSE-mathlive",
];

pub(crate) fn copy(splat: &Path, resources: &Path) -> Result<(), Error> {
    crate::files::create_dir_all(resources)?;
    copy_file(&splat.join(PAGE), &resources.join(PAGE))?;
    let (from, to) = (splat.join("js"), resources.join("js"));
    crate::files::create_dir_all(&to)?;
    for entry in files::read_dir(&from)? {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || FORMULA_FIELD.contains(&name.as_str()) {
            continue;
        }
        copy_any(&entry.path(), &to.join(&name))?;
    }
    crate::packing::pack_scripts(&to)
}

fn copy_any(from: &Path, to: &Path) -> Result<(), Error> {
    if !from.is_dir() {
        return copy_file(from, to);
    }
    crate::files::create_dir_all(to)?;
    for entry in files::read_dir(from)?.flatten() {
        if entry.file_name() == crate::bundle::FINDER_STORE {
            continue;
        }
        copy_any(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<(), Error> {
    Ok(std::fs::copy(from, to)
        .map(drop)
        .map_err(|e| format!("{}: {e}", from.display()))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_comes_without_the_formula_field() {
        let base = std::env::temp_dir().join(format!("tapa-render-page-{}", std::process::id()));
        let (splat, resources) = (base.join("splat"), base.join("app"));
        std::fs::create_dir_all(splat.join("js/mathjax")).unwrap();
        std::fs::write(splat.join(PAGE), "<html>").unwrap();
        std::fs::write(splat.join("js/render.js"), "").unwrap();
        std::fs::write(splat.join("js/mathjax/tex.js"), "").unwrap();
        std::fs::write(splat.join("js/mathjax/.DS_Store"), "").unwrap();
        std::fs::write(splat.join("js/mathlive.min.js"), "").unwrap();
        copy(&splat, &resources).unwrap();
        assert!(resources.join(PAGE).exists() && resources.join("js/mathjax/tex.js").exists());
        assert!(!resources.join("js/mathlive.min.js").exists());
        assert!(!resources.join("js/mathjax/.DS_Store").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
