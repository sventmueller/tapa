//! The shape of types (B7): the line cap of files can be met by spreading one type's `impl` over many files, so the
//! methods of a type are counted over its whole crate, and the fields of a struct are counted too. Methods inside
//! `define_class!` stay out of the count, as AppKit needs them on the class itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The most inherent methods a type may have within its crate.
pub(crate) const MOST_METHODS: usize = 100;

/// The most named fields a struct may have.
pub(crate) const MOST_FIELDS: usize = 30;

/// The crate `file` belongs to: the folder below `crates/`, else the top folder below `root`.
pub(crate) fn crate_of(root: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(root).unwrap_or(file);
    let mut parts = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned());
    match parts.next() {
        Some(first) if first == "crates" => parts.next().unwrap_or(first),
        Some(first) => first,
        None => String::new(),
    }
}

/// The lines of `text` that `define_class!` does not enclose, as `(line, text)`.
fn outside_define_class(text: &str) -> Vec<(usize, &str)> {
    let mut kept = Vec::new();
    let mut depth = 0i64;
    for (number, line) in text.lines().enumerate() {
        if depth == 0 && line.contains("define_class!(") {
            depth = brackets(line);
            continue;
        }
        if depth > 0 {
            depth += brackets(line);
            continue;
        }
        kept.push((number, line));
    }
    kept
}

/// How many more brackets `line` opens than it closes, outside strings and comments.
fn brackets(line: &str) -> i64 {
    let code = line.split("//").next().unwrap_or(line);
    let mut balance = 0;
    let mut in_string = false;
    let mut escaped = false;
    for c in code.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '(' | '{' | '[' if !in_string => balance += 1,
            ')' | '}' | ']' if !in_string => balance -= 1,
            _ => {}
        }
    }
    balance
}

/// The type an inherent `impl` header names, `None` for a trait's `impl` or another line.
fn inherent_impl(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("impl")?;
    if !line.trim_end().ends_with('{') || line.contains(" for ") {
        return None;
    }
    let rest = if let Some(generics) = rest.strip_prefix('<') {
        let mut depth = 1;
        let end = generics.char_indices().find_map(|(at, c)| {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(at)
        })?;
        &generics[end + 1..]
    } else if rest.starts_with(' ') {
        rest
    } else {
        return None;
    };
    let name = rest.trim_start();
    let end = name
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(name.len());
    (end > 0).then(|| &name[..end])
}

/// Whether `line` declares a method at `indent`.
fn method(line: &str, indent: usize) -> bool {
    let Some(rest) = line.strip_prefix(&" ".repeat(indent)) else {
        return false;
    };
    if rest.starts_with(' ') {
        return false;
    }
    let mut rest = rest;
    if let Some(after) = rest.strip_prefix("pub") {
        rest = match after.strip_prefix('(') {
            Some(scope) => scope.split_once(')').map_or("", |(_, after)| after),
            None => after,
        }
        .trim_start();
    }
    for qualifier in ["const ", "async ", "unsafe ", "extern \"C\" "] {
        rest = rest.strip_prefix(qualifier).unwrap_or(rest);
    }
    rest.starts_with("fn ")
}

/// The type a struct with named fields declares on `line`, with its indentation.
fn named_struct(line: &str) -> Option<(&str, usize)> {
    let indent = line.len() - line.trim_start().len();
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        rest = match after.strip_prefix('(') {
            Some(scope) => scope.split_once(')').map_or("", |(_, after)| after),
            None => after,
        }
        .trim_start();
    }
    let rest = rest.strip_prefix("struct ")?;
    if !line.trim_end().ends_with('{') {
        return None;
    }
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| (&rest[..end], indent))
}

/// Whether `line` is a named field at `indent`.
fn field(line: &str, indent: usize) -> bool {
    let Some(rest) = line.strip_prefix(&" ".repeat(indent)) else {
        return false;
    };
    let mut rest = rest;
    if let Some(after) = rest.strip_prefix("pub") {
        rest = match after.strip_prefix('(') {
            Some(scope) => scope.split_once(')').map_or("", |(_, after)| after),
            None => after,
        }
        .trim_start();
    }
    let end = rest
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .unwrap_or(0);
    end > 0 && rest[end..].trim_start().starts_with(':') && !rest[end..].trim_start().starts_with("::")
}

/// Counts in `text` the methods of each inherent `impl` into `methods` and returns the structs over `MOST_FIELDS`
/// with their field count and line.
fn count(text: &str, methods: &mut BTreeMap<String, usize>) -> Vec<(String, usize, usize)> {
    let lines = outside_define_class(text);
    let mut wide = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let (number, line) = lines[at];
        let indent = line.len() - line.trim_start().len();
        let closing = format!("{}}}", " ".repeat(indent));
        if let Some(name) = inherent_impl(line) {
            at += 1;
            while at < lines.len() && !lines[at].1.starts_with(&closing) {
                if method(lines[at].1, indent + 4) {
                    *methods.entry(name.to_string()).or_default() += 1;
                }
                at += 1;
            }
        } else if let Some((name, indent)) = named_struct(line) {
            let closing = format!("{}}}", " ".repeat(indent));
            let mut fields = 0;
            at += 1;
            while at < lines.len() && !lines[at].1.starts_with(&closing) {
                if field(lines[at].1, indent + 4) {
                    fields += 1;
                }
                at += 1;
            }
            if fields > MOST_FIELDS {
                wide.push((name.to_string(), fields, number + 1));
            }
        }
        at += 1;
    }
    wide
}

/// Every type in `files` with more than `MOST_METHODS` inherent methods in its crate or more than `MOST_FIELDS`
/// fields, as a line for the report.
pub(crate) fn broken(root: &Path, files: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut methods: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut broken = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let krate = crate_of(root, file);
        let mut counted = BTreeMap::new();
        for (name, fields, line) in count(&text, &mut counted) {
            broken.push(format!(
                "{}:{line}: struct {name} has {fields} fields, at most {MOST_FIELDS}; split it by what its parts do",
                file.display()
            ));
        }
        for (name, n) in counted {
            *methods.entry((krate.clone(), name)).or_default() += n;
        }
    }
    for ((krate, name), n) in methods {
        if n > MOST_METHODS {
            broken.push(format!(
                "{krate}: {name} has {n} inherent methods, at most {MOST_METHODS}; give its parts types of their own"
            ));
        }
    }
    Ok(broken)
}

/// Every line of `text` outside comments that holds the product's name `name` (E19), as `(line, text)`.
pub(crate) fn product_names<'a>(text: &'a str, name: &str, comment: &str) -> Vec<(usize, &'a str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with(comment) && line.contains(name))
        .map(|(number, line)| (number + 1, line.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_are_counted_over_every_impl_of_a_type_and_not_inside_define_class() {
        let text = "\
define_class!(
    struct View;
    impl View {
        fn drawRect(&self) {}
    }
);

impl View {
    pub(crate) fn a(&self) {}
    pub fn b(&self) {
        fn inner() {}
    }
}

impl<T: Clone> Other<T> {
    const fn c() {}
    pub(super) unsafe fn d() {}
}

impl Display for View {
    fn fmt(&self) {}
}
";
        let mut methods = BTreeMap::new();
        count(text, &mut methods);
        assert_eq!(methods.get("View"), Some(&2));
        assert_eq!(methods.get("Other"), Some(&2));
        assert_eq!(methods.len(), 2);
    }

    #[test]
    fn a_struct_with_too_many_fields_is_found_and_a_tuple_struct_is_not() {
        let mut text = String::from("pub struct Wide {\n");
        for index in 0..=MOST_FIELDS {
            text.push_str(&format!("    /// Doc: with a colon.\n    pub(crate) f{index}: u8,\n"));
        }
        text.push_str("}\nstruct Narrow {\n    a: u8,\n}\nstruct Tuple(u8);\n");
        let wide = count(&text, &mut BTreeMap::new());
        assert_eq!(wide, [("Wide".to_string(), MOST_FIELDS + 1, 1)]);
    }

    #[test]
    fn the_product_name_is_found_in_code_and_not_in_comments() {
        let text = "// Tapa's own\nlet x = \"Tapa Dark\";\n/// About Tapa\n";
        assert_eq!(product_names(text, "Tapa", "//"), [(2, "let x = \"Tapa Dark\";")]);
    }

    #[test]
    fn a_crate_is_its_folder_below_crates() {
        let root = Path::new("/r");
        assert_eq!(
            crate_of(root, Path::new("/r/crates/ide-ui-terminal/src/view.rs")),
            "ide-ui-terminal"
        );
        assert_eq!(crate_of(root, Path::new("/r/src/window/mod.rs")), "src");
    }
}
