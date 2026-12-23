//! The shape rules of the sources: no Rust file over 1000 lines, no type over the bounds of [`crate::shape`], the
//! product's name only in `term-product` (E19), no dependency that no code uses, every method the Objective-C runtime
//! calls guarded ([`crate::callbacks`]), every file written whole ([`crate::file_writes`]), the gate of the crates shared with Dango ([`crate::shared`]) and the calls they
//! need of their host ([`crate::host_duties`]).

use std::path::{Path, PathBuf};

use crate::{Error, files, root};

const MOST_LINES: usize = 1000;

pub(crate) fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
    files_with(dir, &["rs"], into);
}

fn files_with(dir: &Path, extensions: &[&str], into: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if name == "target" || name == "vendor" || name == "fuzz" || name.to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            files_with(&path, extensions, into);
        } else if path
            .extension()
            .is_some_and(|ext| extensions.iter().any(|wanted| ext == *wanted))
        {
            into.push(path);
        }
    }
}

pub(crate) fn check() -> Result<(), Error> {
    let mut files = Vec::new();
    for dir in ["src", "crates", "xtask"] {
        rust_files(&root().join(dir), &mut files);
    }
    let mut broken = Vec::new();
    for file in &files {
        let text = files::read_to_string(file)?;
        let lines = text.lines().count();
        if lines > MOST_LINES {
            broken.push(format!("{}: {lines} lines, at most {MOST_LINES}", file.display()));
        }
    }
    broken.extend(crate::shape::broken(&root(), &files)?);
    broken.extend(product_names()?);
    broken.extend(crate::callbacks::broken(&root(), &files)?);
    broken.extend(crate::file_writes::broken(&root(), &files)?);
    broken.extend(crate::deps::unused()?);
    broken.extend(crate::shared::broken()?);
    broken.extend(crate::host_duties::broken()?);
    if broken.is_empty() {
        println!("structure: {} files fine", files.len());
        Ok(())
    } else {
        Err(broken.join("\n").into())
    }
}

/// Outside `term-product` (E19), in code or in a shell script, comments aside.
fn product_names() -> Result<Vec<String>, Error> {
    let mut files = Vec::new();
    for dir in ["src", "crates"] {
        files_with(&root().join(dir), &["rs", "sh", "zsh", "bash", "fish"], &mut files);
    }
    let own = root().join("crates/term-product");
    let mut broken = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(&own)) {
        let text = files::read_to_string(file)?;
        let comment = if file.extension().is_some_and(|ext| ext == "rs") {
            "//"
        } else {
            "#"
        };
        for (line, code) in crate::shape::product_names(&text, term_product::NAME, comment) {
            broken.push(format!(
                "{}:{line}: the product's name outside term-product (E19): {code}",
                file.display()
            ));
        }
    }
    Ok(broken)
}
