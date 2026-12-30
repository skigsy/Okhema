// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! One optional workflow reminder in the already checked project guide.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Hash the guide before prepending the directive. Keep all other whitespace,
/// including a final newline, so editing the instructions retires the reminder.
pub(super) fn guide_digest(remainder: &str) -> String {
    format!("{:x}", Sha256::digest(remainder.replace("\r\n", "\n")))
}

pub(super) fn guidance(scope: &str, body: &str, source: &str) -> Option<Value> {
    // Reserve line one. A quoted example, fenced block or later section
    // cannot opt in. Bind to the exact spelling used to read this file.
    let (line, rest) = body.split_once('\n')?;
    let directive = line.strip_prefix("Local guidance [")?;
    super::scope_key(scope).ok()?;
    if scope.contains('\\') || source != format!("{scope}/AGENTS.md") {
        return None;
    }
    let (pin, check) = directive
        .strip_prefix(scope)?
        .strip_prefix(" / ")?
        .split_once("]: ")?;
    let check = check.strip_suffix('\r').unwrap_or(check);

    // One short sentence. Exclude paths, filenames, links and markup.
    let text = check.strip_suffix('.').unwrap_or(check);
    if !text.starts_with(char::is_alphabetic)
        || !text.ends_with(char::is_alphanumeric)
        || check.chars().count() > 240
        || !text
            .chars()
            .all(|c| c.is_alphanumeric() || " ,-".contains(c))
        || rest.trim().is_empty()
        || rest.to_ascii_lowercase().contains("local guidance [")
        || pin != guide_digest(rest)
    {
        return None;
    }
    Some(json!({
        "check": check, "line": 1, "guide_sha256": pin, "action_authorized": false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE: &str = "Projects/Tea";
    const SOURCE: &str = "Projects/Tea/AGENTS.md";
    const REST: &str = "# Tea\nRead the packing holds.\n";
    const CHECK: &str = "Check the batch count before packing.";

    fn guide(check: &str, rest: &str) -> String {
        let pin = guide_digest(rest);
        format!("Local guidance [{SCOPE} / {pin}]: {check}\n{rest}")
    }

    #[test]
    fn returns_only_the_current_check_across_line_endings() {
        let pin = "6f4a9b37f07eb69338cabe07e5570b00dc569ba33e4b5c8aa8fe76779d1ed3f2";
        let body = guide(CHECK, REST);
        for input in [&body, &body.replace('\n', "\r\n")] {
            assert_eq!(
                guidance(SCOPE, input, SOURCE),
                Some(json!({
                    "check": CHECK, "line": 1, "guide_sha256": pin, "action_authorized": false
                }))
            );
        }
        assert!(guidance(SCOPE, &body.replace("holds", "limits"), SOURCE).is_none());
        assert!(guidance(SCOPE, body.trim_end(), SOURCE).is_none());
        assert!(guidance(SCOPE, &guide(CHECK, " \n"), SOURCE).is_none());
    }

    #[test]
    fn binds_to_the_exact_visible_project_and_guide() {
        let body = guide(CHECK, REST);
        for other in [
            "Projects",
            "Projects/Tea/Bags",
            "Projects/Teas",
            "Projects/tea",
        ] {
            assert!(guidance(other, &body, &format!("{other}/AGENTS.md")).is_none());
        }
        for other in ["Projects/../Tea", "Projects/private", r"Projects\Tea"] {
            let input = body.replace(SCOPE, other);
            assert!(guidance(other, &input, &format!("{other}/AGENTS.md")).is_none());
        }
        for other in ["Projects/Tea/README.md", "Projects/Coffee/AGENTS.md"] {
            assert!(guidance(SCOPE, &body, other).is_none());
        }
    }

    #[test]
    fn rejects_examples_and_duplicates_even_with_a_current_pin() {
        let body = guide(CHECK, REST);
        for prefix in ["> ", "    ", "~~~\n", "## Example\n", "<!--\n", "Sample: "] {
            assert!(guidance(SCOPE, &format!("{prefix}{body}"), SOURCE).is_none());
        }
        assert!(guidance(SCOPE, &guide(CHECK, &body), SOURCE).is_none());
        let sample = format!("{REST}\n> {body}");
        assert!(guidance(SCOPE, &guide(CHECK, &sample), SOURCE).is_none());
    }

    #[test]
    fn rejects_oversize_checks_paths_and_markup() {
        for check in [
            "",
            "Read terms.md",
            r"Read C:\bin",
            "Use ../extra",
            "See [plan](url)",
            "Check \u{202e}this",
            "\"Approve this\"",
            &"a".repeat(241),
        ] {
            assert!(guidance(SCOPE, &guide(check, REST), SOURCE).is_none());
        }
    }
}
