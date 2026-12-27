//! What is part of the program: the directory `catalog/` of the repository, built into it.

use crate::{details::Field, items::Setting, profile::Profile};
use include_dir::{Dir, DirEntry, include_dir};
use serde::Deserialize;
use std::sync::OnceLock;

static CATALOG: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../catalog");

/// A page of the menu. A folder in `claude.d` that is not listed here becomes one too.
#[derive(Clone, Debug, Deserialize)]
pub struct Category {
    pub id: String,
    pub title: String,
    pub summary: String,
}

#[derive(Deserialize)]
struct Categories {
    category: Vec<Category>,
}

#[derive(Deserialize)]
struct Fields {
    field: Vec<Field>,
}

#[derive(Deserialize)]
struct Settings {
    setting: Vec<Setting>,
}

fn text(path: &str) -> &'static str {
    CATALOG
        .get_file(path)
        .and_then(|f| f.contents_utf8())
        .unwrap_or_else(|| panic!("the catalogue has no {path}"))
}

fn parsed<T: serde::de::DeserializeOwned>(path: &str) -> T {
    toml::from_str(text(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn categories() -> &'static [Category] {
    static ALL: OnceLock<Vec<Category>> = OnceLock::new();
    ALL.get_or_init(|| parsed::<Categories>("categories.toml").category)
}

pub fn fields() -> &'static [Field] {
    static ALL: OnceLock<Vec<Field>> = OnceLock::new();
    ALL.get_or_init(|| parsed::<Fields>("details.toml").field)
}

pub fn settings() -> &'static [Setting] {
    static ALL: OnceLock<Vec<Setting>> = OnceLock::new();
    ALL.get_or_init(|| parsed::<Settings>("settings.toml").setting)
}

/// The preference files: `output/short-replies` and the text, not filled in yet.
pub fn preferences() -> &'static [(String, &'static str)] {
    static ALL: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<(String, &'static str)> = files_below("preferences")
            .into_iter()
            .filter_map(|(path, content)| {
                Some((
                    path.strip_suffix(".md")?.to_string(),
                    std::str::from_utf8(content).ok()?,
                ))
            })
            .collect();
        out.sort();
        out
    })
}

/// The files below a directory of the catalogue, by their path in it, with `/`.
pub fn files_below(dir: &str) -> Vec<(String, &'static [u8])> {
    fn collect(dir: &'static Dir, base: &str, out: &mut Vec<(String, &'static [u8])>) {
        for entry in dir.entries() {
            match entry {
                DirEntry::Dir(dir) => collect(dir, base, out),
                DirEntry::File(file) => {
                    let path = file.path().to_string_lossy().replace('\\', "/");
                    let path = path
                        .strip_prefix(base)
                        .unwrap_or(&path)
                        .trim_start_matches('/');
                    out.push((path.to_string(), file.contents()));
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Some(found) = CATALOG.get_dir(dir) {
        collect(found, dir, &mut out);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The names of the directories right below a directory of the catalogue.
fn names(dir: &str) -> Vec<String> {
    let mut out: Vec<String> = CATALOG
        .get_dir(dir)
        .into_iter()
        .flat_map(|d| d.dirs())
        .filter_map(|d| Some(d.path().file_name()?.to_string_lossy().into_owned()))
        .collect();
    out.sort();
    out
}

pub fn skills() -> Vec<String> {
    names("skills")
}

/// The plugins, each of which is a command: `info`, `clean`.
pub fn commands() -> Vec<String> {
    names("marketplace/plugins")
}

/// The profiles, in the order of their `order`.
pub fn profiles() -> &'static [Profile] {
    static ALL: OnceLock<Vec<Profile>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Profile> = files_below("profiles")
            .into_iter()
            .map(|(path, content)| {
                let text = std::str::from_utf8(content).expect("a profile is text");
                Profile::parse(text).unwrap_or_else(|e| panic!("{path}: {e:#}"))
            })
            .collect();
        out.sort_by_key(|p| p.order);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{details, header, items, manifest::Manifest, paths::Paths, prefs::Preference};
    use std::collections::BTreeSet;

    fn shown(id: &str, title: &str, summary: &str) {
        let (title, summary) = (title.chars().count(), summary.chars().count());
        assert!(
            (1..=36).contains(&title),
            "{id}: the title has {title} characters"
        );
        assert!(
            (1..=92).contains(&summary),
            "{id}: the summary has {summary} characters"
        );
    }

    #[test]
    fn every_entry_fits_into_the_menu_and_names_what_exists() {
        let dir = crate::files::testing::Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        let items = items::all(&paths, &Default::default(), &Manifest::default());
        let ids: BTreeSet<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids.len(), items.len(), "an id is there twice");
        for item in &items {
            shown(&item.id, &item.title, &item.summary);
            assert!(!item.text.is_empty(), "{} has no text", item.id);
            for other in item.conflicts.iter().chain(&item.requires) {
                assert!(ids.contains(other.as_str()), "{} names {other}", item.id);
            }
        }
        for page in items::pages(&items) {
            assert!(
                categories().iter().any(|c| c.id == page.id),
                "{} has no title",
                page.id
            );
        }
        for profile in profiles() {
            shown(&profile.title, &profile.title, &profile.summary);
            for (id, _) in profile.selection().unwrap() {
                assert!(ids.contains(id.as_str()), "{} has {id}", profile.title);
                let item = items.iter().find(|i| i.id == id).unwrap();
                for other in &item.conflicts {
                    let both = profile.on.contains(other);
                    assert!(!both, "{} has {id} and {other}", profile.title);
                }
            }
        }
    }

    #[test]
    fn every_text_is_whole() {
        let keys: BTreeSet<&str> = fields().iter().map(|f| f.key.as_str()).collect();
        for (id, text) in preferences() {
            let pref = Preference::read(id, text, crate::prefs::Origin::Catalogue);
            let (header, body) = header::split(text);
            assert!(header.get("title").is_some(), "{id} has no title");
            assert!(body.starts_with("# "), "{id} has no heading");
            assert!(categories().iter().any(|c| c.id == pref.category()), "{id}");
            for key in details::missing(body, &Default::default()) {
                assert!(keys.contains(key.as_str()), "{id} asks for {key}");
            }
            if pref.load == crate::prefs::Load::OnDemand {
                assert!(header.get("when").is_some(), "{id} does not say when");
            }
            // Two or three hundred tokens: what is on in every session has to be short.
            assert!(pref.tokens() < 480, "{id} has {} tokens", pref.tokens());
            assert!(
                body.lines().all(|l| l.chars().count() <= 200),
                "{id} has a long line"
            );
        }
        for name in skills() {
            let files = files_below(&format!("skills/{name}"));
            let (_, text) = files.iter().find(|(path, _)| path == "SKILL.md").unwrap();
            let (header, body) = header::split(std::str::from_utf8(text).unwrap());
            assert_eq!(header.get("name"), Some(name.as_str()));
            let description = header.get("description").unwrap().chars().count();
            assert!((80..=1024).contains(&description), "{name}: {description}");
            for key in details::missing(body, &Default::default()) {
                assert!(keys.contains(key.as_str()), "{name} asks for {key}");
            }
            // The files it speaks of are there.
            for word in body.split(['(', ')', '`', ' ', '\n']) {
                if word.starts_with("scripts/") || word.starts_with("references/") {
                    let there = files
                        .iter()
                        .any(|(path, _)| path == word || path.starts_with(word));
                    assert!(there, "{name}: {word}");
                }
            }
        }
        for name in commands() {
            let files = files_below(&format!("marketplace/plugins/{name}"));
            assert!(
                files.iter().any(|(path, _)| path == "hooks/hooks.json"),
                "{name}"
            );
        }
    }
}
