//! Every method the Objective-C runtime calls runs inside `guarded(..)` or `contained(..)`, so that a panic cannot
//! unwind through the system's frames; a body that only reads its own state or calls the method it overrides may go
//! without, as it cannot panic.

use std::path::Path;

/// The calls a method may make outside a guard.
const UNGUARDED: [&str; 8] = [
    "ivars",
    "clone",
    "set",
    "replace",
    "get",
    "mainQueue",
    "fresh_loop",
    "Some",
];

/// The methods of `text` the runtime calls whose bodies do more than `UNGUARDED` allows, by their line.
pub(crate) fn unguarded(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let attribute = line.trim_start();
        if !(attribute.starts_with("#[unsafe(method(") || attribute.starts_with("#[unsafe(method_id(")) {
            continue;
        }
        let Some(signature) = (at + 1..lines.len()).find(|&next| lines[next].trim_start().starts_with("fn ")) else {
            continue;
        };
        let body = body(&lines[signature..]);
        if !safe(&body) {
            let name = lines[signature].trim_start().trim_start_matches("fn ");
            let name = name.split('(').next().unwrap_or(name);
            found.push((signature + 1, name.to_string()));
        }
    }
    found
}

/// The code between the signature's opening brace and the one that closes it, comments left out.
fn body(lines: &[&str]) -> String {
    let mut depth = 0usize;
    let mut started = false;
    let mut out = String::new();
    for line in lines {
        let code = line.split("//").next().unwrap_or_default();
        for ch in code.chars() {
            match ch {
                '{' => {
                    if started {
                        out.push(ch);
                    }
                    started = true;
                    depth += 1;
                }
                '}' => {
                    depth = depth.saturating_sub(1);
                    if started && depth == 0 {
                        return out;
                    }
                    out.push(ch);
                }
                _ if started => out.push(ch),
                _ => {}
            }
        }
        out.push('\n');
    }
    out
}

fn safe(body: &str) -> bool {
    let trimmed = body.trim_start();
    for guard in ["guarded(", "contained("] {
        if let Some(at) = trimmed.find(guard) {
            let before = &trimmed[..at];
            if before.chars().all(|ch| ch.is_alphanumeric() || "_:= ".contains(ch)) {
                return true;
            }
        }
    }
    let code = without_super_calls(body);
    calls(&code).iter().all(|name| UNGUARDED.contains(&name.as_str()))
}

/// `msg_send![super(self), …]` forwards to the overridden method, which is AppKit's own.
fn without_super_calls(body: &str) -> String {
    let mut code = body.to_string();
    while let Some(start) = code.find("msg_send![super(") {
        let end = code[start..].find(']').map_or(code.len(), |end| start + end + 1);
        code.replace_range(start..end, "");
    }
    code
}

/// The names called in `code`, each word right before a `(`.
fn calls(code: &str) -> Vec<String> {
    let mut names = Vec::new();
    let chars: Vec<char> = code.chars().collect();
    for (at, ch) in chars.iter().enumerate() {
        if *ch != '(' {
            continue;
        }
        let mut start = at;
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        let name: String = chars[start..at].iter().collect();
        if !name.is_empty() && name != "unsafe" {
            names.push(name);
        }
    }
    names
}

/// The problems of the app's sources below `root`.
pub(crate) fn broken(root: &Path, files: &[std::path::PathBuf]) -> Result<Vec<String>, String> {
    let mut broken = Vec::new();
    for file in files.iter().filter(|file| !file.starts_with(root.join("xtask"))) {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        for (line, name) in unguarded(&text) {
            broken.push(format!(
                "{}:{line}: `{name}`, which the Objective-C runtime calls, does more outside `guarded(..)` than \
                 reading its own state, so a panic in it would unwind through the system's frames",
                file.display()
            ));
        }
    }
    Ok(broken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guarded_body_or_one_that_only_reads_passes() {
        let text = r#"
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _sender: &NSWindow) -> bool {
            // A panic keeps the window.
            guarded(false, || self.may_close())
        }

        #[unsafe(method(willPresent:))]
        fn will_present(&self) {
            let shown = guarded(None, || self.shown());
            done(shown);
        }

        #[unsafe(method_id(windowWillReturnUndoManager:))]
        fn undo(&self, _window: &NSWindow) -> Option<Retained<NSUndoManager>> {
            Some(self.ivars().undo.clone())
        }

        #[unsafe(method(selectNextKeyView:))]
        fn next(&self, sender: Option<&AnyObject>) {
            self.fresh_loop();
            let () = unsafe { msg_send![super(self), selectNextKeyView: sender] };
        }

        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
        "#;
        assert_eq!(unguarded(text), Vec::new());
    }

    #[test]
    fn a_body_that_calls_out_without_a_guard_is_named() {
        let text = r#"
        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn defaults(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSString>> {
            self.identifiers(crate::agent::accounts::enabled())
        }

        #[unsafe(method(go:))]
        fn go(&self) {
            if self.ivars().on.get() { crate::run(); }
        }
        "#;
        let found: Vec<String> = unguarded(text).into_iter().map(|(_, name)| name).collect();
        assert_eq!(found, ["defaults", "go"]);
    }
}
