//! The header of a preference file: lines `key: value` between two `---`, as skills and rules
//! have it. Claude Code takes it out before Claude sees the file, so it costs nothing.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Header {
    fields: BTreeMap<String, String>,
}

impl Header {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    /// `a, b`, `[a, b]` or lines `- a`. A comma in braces belongs to a pattern: `*.{ts,tsx}`.
    pub fn list(&self, key: &str) -> Vec<String> {
        let text = self.get(key).unwrap_or("").trim();
        let text = text
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .unwrap_or(text);
        let (mut out, mut now, mut depth) = (Vec::new(), String::new(), 0);
        for c in text.chars() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth <= 0 => {
                    out.push(std::mem::take(&mut now));
                    continue;
                }
                _ => {}
            }
            now.push(c);
        }
        out.push(now);
        out.iter()
            .map(|t| unquote(t).to_string())
            .filter(|t| !t.is_empty())
            .collect()
    }

    pub fn is(&self, key: &str) -> bool {
        matches!(self.get(key), Some("true" | "yes" | "on"))
    }
}

fn unquote(text: &str) -> &str {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return inner;
        }
    }
    text
}

/// The header of a text and what follows it. A text without one has an empty header.
pub fn split(text: &str) -> (Header, &str) {
    let none = (Header::default(), text);
    let start = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = start
        .strip_prefix("---\n")
        .or_else(|| start.strip_prefix("---\r\n"))
    else {
        return none;
    };
    let mut fields = BTreeMap::new();
    let mut last: Option<String> = None;
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        let line = line.trim_end();
        if line == "---" {
            return (
                Header { fields },
                rest[at..].trim_start_matches(['\r', '\n']),
            );
        }
        let item = line.trim_start().strip_prefix("- ");
        if let (Some(item), Some(key)) = (item, &last) {
            let value: &mut String = fields.entry(key.clone()).or_default();
            if !value.is_empty() {
                value.push_str(", ");
            }
            value.push_str(unquote(item));
        } else if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_lowercase();
            // `paths: ["*.rs"]` keeps its quotes for `list`; a whole text in quotes loses them.
            fields.insert(key.clone(), unquote(value).to_string());
            last = Some(key);
        }
    }
    none
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_and_lists_are_read() {
        let (header, body) = split(
            "---\ntitle: \"Rust: how\"\npaths: [\"*.rs\", 'Cargo.toml']\nrepeat: true\nneeds:\n  - linux\n  - gh\n---\n\n# Rust\ntext\n",
        );
        assert_eq!(header.get("title"), Some("Rust: how"));
        assert_eq!(header.list("paths"), ["*.rs", "Cargo.toml"]);
        assert_eq!(header.list("needs"), ["linux", "gh"]);
        assert!(header.is("repeat") && !header.is("title"));
        assert_eq!(body, "# Rust\ntext\n");
    }

    #[test]
    fn a_comma_in_braces_does_not_split() {
        let (header, _) = split("---\npaths: *.{ts,tsx}, package.json\n---\n");
        assert_eq!(header.list("paths"), ["*.{ts,tsx}", "package.json"]);
    }

    #[test]
    fn a_text_without_a_header_is_all_body() {
        for text in ["# A\n---\nb: c\n---\n", "", "---\nnever: closed\n"] {
            let (header, body) = split(text);
            assert_eq!(header, Header::default());
            assert_eq!(body, text);
        }
    }
}
