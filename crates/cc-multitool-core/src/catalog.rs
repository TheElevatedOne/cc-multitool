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
