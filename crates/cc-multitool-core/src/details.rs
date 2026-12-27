//! What differs from person to person: `{{key}}` in a text of the catalogue stands for one of
//! "Your details". `{{key|text}}` has a text for the case that nothing is filled in; without
//! one, the point of the list or the paragraph it stands in is left out.

use serde::Deserialize;
use std::collections::BTreeMap;

pub type Details = BTreeMap<String, String>;

/// One field of "Your details".
#[derive(Clone, Debug, Deserialize)]
pub struct Field {
    pub key: String,
    pub title: String,
    pub help: String,
    #[serde(default)]
    pub example: String,
}

/// The placeholders in a text: the key, and the text for the case that it is empty.
fn placeholders(text: &str) -> Vec<(&str, Option<&str>)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("{{") {
        rest = &rest[at + 2..];
        let Some(end) = rest.find("}}") else { break };
        let (key, other) = match rest[..end].split_once('|') {
            Some((key, other)) => (key, Some(other)),
            None => (&rest[..end], None),
        };
        // `${{ github.ref }}` of a workflow is not ours.
        if !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            out.push((key, other));
        }
        rest = &rest[end + 2..];
    }
    out
}

/// The fields a text asks for and that nobody has filled in.
pub fn missing(text: &str, details: &Details) -> Vec<String> {
    let mut out: Vec<String> = placeholders(text)
        .into_iter()
        .filter(|(key, other)| other.is_none() && value(details, key).is_none())
        .map(|(key, _)| key.to_string())
        .collect();
    out.sort();
    out.dedup();
    out
}

fn value<'a>(details: &'a Details, key: &str) -> Option<&'a str> {
    details
        .get(key)
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
}

/// Fills in one piece of text; nothing when a value is missing.
fn fill_piece(text: &str, details: &Details) -> Option<String> {
    let mut out = text.to_string();
    for (key, other) in placeholders(text) {
        let name = match other {
            Some(other) => format!("{{{{{key}|{other}}}}}"),
            None => format!("{{{{{key}}}}}"),
        };
        out = out.replace(&name, value(details, key).or(other)?);
    }
    Some(out)
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Whether a line starts a point of a list: `- x`, `* x`, `3. x`.
fn starts_point(line: &str) -> bool {
    let line = line.trim_start();
    if line.starts_with("- ") || line.starts_with("* ") {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && line[digits..].starts_with(". ")
}

/// Fills in a text. The header, when there is one, stays as it is.
pub fn fill(text: &str, details: &Details) -> String {
    if placeholders(text).is_empty() {
        return text.to_string();
    }
    let (_, body) = crate::header::split(text);
    let head = &text[..text.len() - body.len()];
    let mut out = String::from(head);
    let mut piece = String::new();
    // The points below one that was left out go with it.
    let mut below: Option<usize> = None;
    let mut fence = false;
    let mut flush = |piece: &mut String, out: &mut String| {
        if piece.is_empty() {
            return;
        }
        let first = piece.lines().next().unwrap_or("").to_string();
        let deep = indent(&first);
        let point = starts_point(&first);
        if below.is_some_and(|b| deep > b) {
            piece.clear();
            return;
        }
        below = None;
        match fill_piece(piece, details) {
            Some(text) => out.push_str(&text),
            None if point => below = Some(deep),
            None => {}
        }
        piece.clear();
    };
    for line in body.split_inclusive('\n') {
        let bare = line.trim();
        let is_fence = bare.starts_with("```");
        if fence || is_fence || bare.is_empty() || bare.starts_with('#') || starts_point(line) {
            flush(&mut piece, &mut out);
        }
        piece.push_str(line);
        if fence || is_fence || bare.is_empty() || bare.starts_with('#') {
            flush(&mut piece, &mut out);
        }
        if is_fence {
            fence = !fence;
        }
    }
    flush(&mut piece, &mut out);
    out
}

/// Whether a filled in text still says something: headings alone do not.
pub fn says_something(body: &str) -> bool {
    body.lines()
        .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details(list: &[(&str, &str)]) -> Details {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn a_value_is_filled_in() {
        let text = "---\ntitle: {{x}}\n---\n- In `{{dir}}/a` and {{dir}}.\n- {{user|nobody}}\n";
        assert_eq!(
            fill(text, &details(&[("dir", "~/p")])),
            "---\ntitle: {{x}}\n---\n- In `~/p/a` and ~/p.\n- nobody\n"
        );
    }

    #[test]
    fn a_point_without_its_value_is_left_out_with_all_below_it() {
        let text = "# T\n- one {{gone}}\n  more of one\n  - below one\n- two\n  - below two\n    {{gone}}\n- three\n\nA paragraph with\n{{gone}} in it.\n\nEnd.\n";
        assert_eq!(
            fill(text, &Details::new()),
            "# T\n- two\n- three\n\n\nEnd.\n"
        );
        assert_eq!(missing(text, &Details::new()), ["gone"]);
        assert!(missing(text, &details(&[("gone", "x")])).is_empty());
        // Only spaces is nothing.
        assert_eq!(missing(text, &details(&[("gone", "  ")])), ["gone"]);
    }

    #[test]
    fn what_a_workflow_writes_in_braces_stays() {
        let text = "run: ${{ github.ref_name }} {{Upper}} {{}} {{a";
        assert_eq!(fill(text, &Details::new()), text);
    }

    #[test]
    fn headings_alone_say_nothing() {
        assert!(!says_something("# A\n\n## B\n"));
        assert!(says_something("# A\n- b\n"));
    }
}
