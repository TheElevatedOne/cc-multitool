//! The preferences: those of the catalogue and the user's own files in `claude.d`.

use crate::{
    catalog,
    details::{self, Details},
    files, header,
    manifest::Manifest,
    paths::Paths,
};

/// The category of files that lie in `claude.d` itself.
pub const OWN: &str = "own";

/// How the file of a preference gets to Claude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Load {
    /// With every session.
    Always,
    /// CLAUDE.md names the file and the work it is for; it is read before such work.
    OnDemand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// As the catalogue has it.
    Catalogue,
    /// From the catalogue, but the user has changed the file: it is left alone.
    Changed,
    /// The user's own file.
    Own,
}

#[derive(Clone, Debug)]
pub struct Preference {
    /// The path in `claude.d` without `.md`: `output/short-replies`.
    pub id: String,
    pub title: String,
    pub summary: String,
    /// The way it is loaded when it is switched on and nothing else is said.
    pub load: Load,
    /// The work it is for: `writing Rust code`.
    pub when: String,
    /// Files and programs that show that such work has begun.
    pub paths: Vec<String>,
    pub commands: Vec<String>,
    /// Sent again in long sessions.
    pub repeat: bool,
    pub needs: Vec<String>,
    /// Preferences that say the opposite.
    pub conflicts: Vec<String>,
    /// What is switched on with it: `skill/learn-preferences`.
    pub requires: Vec<String>,
    pub order: i32,
    /// The file as it is, or as it will be.
    pub text: String,
    pub origin: Origin,
    /// The details that are not filled in. Some points are left out then.
    pub missing: Vec<String>,
}

impl Preference {
    pub fn category(&self) -> &str {
        self.id.split_once('/').map_or(OWN, |(dir, _)| dir)
    }

    pub fn body(&self) -> &str {
        header::split(&self.text).1
    }

    /// What it costs in a session that loads it.
    pub fn tokens(&self) -> usize {
        files::tokens(self.body())
    }

    /// Why it cannot be switched on: all it says depends on a detail that is not filled in.
    pub fn empty(&self) -> bool {
        !details::says_something(self.body())
    }

    /// The line CLAUDE.md has for it when it is read on demand.
    pub fn occasion(&self) -> &str {
        [&self.when, &self.summary, &self.title]
            .into_iter()
            .find(|t| !t.is_empty())
            .map_or("", |t| t.trim_end_matches('.'))
    }

    pub fn read(id: &str, text: &str, origin: Origin) -> Preference {
        let (header, body) = header::split(text);
        let heading = body
            .lines()
            .find_map(|l| l.strip_prefix("# "))
            .map(|l| l.trim().to_string());
        let first = body
            .lines()
            .map(|l| l.trim().trim_start_matches("- ").trim())
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or("");
        let when = header.get("when").unwrap_or("").to_string();
        Preference {
            id: id.to_string(),
            title: header
                .get("title")
                .map(str::to_string)
                .or(heading)
                .unwrap_or_else(|| readable(id.rsplit('/').next().unwrap_or(id))),
            summary: header
                .get("summary")
                .map(str::to_string)
                .unwrap_or_else(|| shortened(first, 90)),
            load: match header.get("load") {
                Some("on-demand" | "demand") => Load::OnDemand,
                _ => Load::Always,
            },
            when,
            paths: header.list("paths"),
            commands: header.list("commands"),
            repeat: header.is("repeat"),
            needs: header.list("needs"),
            conflicts: header.list("conflicts"),
            requires: header.list("requires"),
            order: header
                .get("order")
                .and_then(|o| o.parse().ok())
                .unwrap_or(1000),
            text: text.to_string(),
            origin,
            missing: Vec::new(),
        }
    }
}

/// `short-replies` → `Short replies`.
pub fn readable(name: &str) -> String {
    let text = name.replace(['-', '_'], " ");
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => text,
    }
}

pub fn shortened(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// `Short replies!` → `short-replies`.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The text of a new file of the user, with a header for what is not in the text itself.
pub fn written(
    id: &str,
    text: &str,
    title: Option<&str>,
    when: Option<&str>,
    paths: Option<&str>,
) -> String {
    let (given, body) = header::split(text);
    let line = |key: &str, value: Option<&str>| {
        value
            .or_else(|| given.get(key))
            .map(|v| format!("{key}: {}\n", v.replace(['\n', '\r'], " ").trim()))
            .unwrap_or_default()
    };
    // Patterns begin with `*`, which means something else in a header without quotes.
    let quoted = paths.map(|p| format!("\"{}\"", p.replace('"', "")));
    let mut head = [
        line("title", title),
        line("when", when),
        line("paths", quoted.as_deref()),
        line("commands", None),
        line("repeat", None),
    ]
    .concat();
    if when.is_some() {
        head.push_str("load: on-demand\n");
    }
    if !head.is_empty() {
        head = format!("---\n{head}---\n");
    }
    let body = body.trim();
    let name = readable(id.rsplit('/').next().unwrap_or(id));
    // A file is read among others: a heading says what it is about.
    let heading = if body.starts_with('#') {
        String::new()
    } else {
        format!("# {}\n\n", title.unwrap_or(&name))
    };
    format!("{head}{heading}{body}\n")
}

/// Whether a name can be the id of a preference: `category/name`, nothing that leads elsewhere.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.contains('\\')
        && id
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && part.trim() == part)
}

/// Every preference there is, by category and order. Files are looked for each time, so a new
/// one shows up by itself.
pub fn all(paths: &Paths, details: &Details, manifest: &Manifest) -> Vec<Preference> {
    let mut out = Vec::new();
    let dir = paths.claude_d();
    for (id, raw) in catalog::preferences() {
        let text = details::fill(raw, details);
        let file = dir.join(format!("{id}.md"));
        let changed = files::read(&file).filter(|now| {
            *now != text && manifest.hash(&paths.tilde(&file)) != Some(&files::hash(now.as_bytes()))
        });
        let mut pref = match changed {
            Some(now) => Preference::read(id, &now, Origin::Changed),
            None => Preference::read(id, &text, Origin::Catalogue),
        };
        if pref.origin == Origin::Catalogue {
            pref.missing = details::missing(header::split(raw).1, details);
        }
        out.push(pref);
    }
    for file in files::walk(&dir) {
        let Ok(path) = file.strip_prefix(&dir) else {
            continue;
        };
        let path = path.to_string_lossy().replace('\\', "/");
        let Some(id) = path.strip_suffix(".md") else {
            continue;
        };
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        if let Some(text) = files::read(&file) {
            out.push(Preference::read(id, &text, Origin::Own));
        }
    }
    let place = |category: &str| {
        catalog::categories()
            .iter()
            .position(|c| c.id == category)
            .unwrap_or(usize::MAX)
    };
    out.sort_by(|a, b| {
        (place(a.category()), a.category(), a.order, &a.title).cmp(&(
            place(b.category()),
            b.category(),
            b.order,
            &b.title,
        ))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_file_says_what_it_is_and_when_it_counts() {
        assert_eq!(
            written("git/signed", "- sign commits", None, None, None),
            "# Signed\n\n- sign commits\n"
        );
        let text = written(
            "x/y",
            "# Go\n- use gofmt",
            Some("Go"),
            Some("writing Go"),
            Some("*.go, go.mod"),
        );
        let pref = Preference::read("x/y", &text, Origin::Own);
        assert_eq!((pref.title.as_str(), pref.load), ("Go", Load::OnDemand));
        assert_eq!(pref.paths, ["*.go", "go.mod"]);
        assert_eq!(pref.body(), "# Go\n- use gofmt\n");
    }

    #[test]
    fn a_file_without_a_header_explains_itself() {
        let own = Preference::read(
            "zig/build-rules",
            "- Use the build system of Zig.\n",
            Origin::Own,
        );
        assert_eq!(
            (own.title.as_str(), own.category()),
            ("Build rules", "zig")
        );
        assert_eq!(own.summary, "Use the build system of Zig.");
        assert_eq!(own.load, Load::Always);
        assert_eq!(own.occasion(), "Use the build system of Zig");
        let own = Preference::read("x", "# My rule\n\nText.", Origin::Own);
        assert_eq!((own.title.as_str(), own.category()), ("My rule", OWN));
    }

    #[test]
    fn names_are_checked_and_made() {
        assert!(valid_id("output/short-replies") && valid_id("x"));
        for id in ["", "a//b", "../x", "a/.b", "a\\b", "/a", "a/ b"] {
            assert!(!valid_id(id), "{id}");
        }
        assert_eq!(slug("3. Git & publishing (load it)"), "3-git-publishing-load-it");
        assert_eq!(shortened("abcdef", 4), "abc…");
    }
}
