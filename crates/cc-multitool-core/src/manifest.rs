//! What this program has put on the computer: only that is changed or removed again.

use crate::{files, paths::Paths};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Manifest {
    /// The version that wrote it.
    pub version: String,
    /// The files that were written, `~/...`, and the hash of what was written.
    pub files: BTreeMap<String, String>,
    pub claude_md: Option<ClaudeMd>,
    /// settings.json was not there before.
    pub settings_created: bool,
    /// What the settings were before, by their id.
    pub settings: BTreeMap<String, Before>,
    pub tools: BTreeMap<String, Tool>,
    /// What was chosen and waits for Claude Code to be installed, by its id.
    pub waiting: BTreeSet<String>,
    /// The directories that were not there before the first installation, `~/...`.
    pub directories: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ClaudeMd {
    /// CLAUDE.md was not there before.
    pub created: bool,
    /// What stands between the user's text and the block.
    pub separator: String,
}

/// What a setting was before it was changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Before {
    /// The key was not there.
    Absent,
    Value(Value),
    /// The key is a list: these were added to it.
    Added(Vec<Value>),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tool {
    pub version: String,
    /// The files that came with it, `~/...`.
    pub files: Vec<String>,
}

impl Manifest {
    fn file(paths: &Paths) -> PathBuf {
        paths.state.join("manifest.json")
    }

    /// A manifest that cannot be read counts as none: then everything found is the user's own.
    pub fn load(paths: &Paths) -> Manifest {
        files::read(&Manifest::file(paths))
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&mut self, paths: &Paths) -> Result<()> {
        self.version = crate::VERSION.into();
        let text = serde_json::to_string_pretty(self).context("the manifest")?;
        files::write(&Manifest::file(paths), text.as_bytes())?;
        Ok(())
    }

    pub fn hash(&self, path: &str) -> Option<&String> {
        self.files.get(path)
    }

    /// Whether a file is as it was written: neither the user's own nor changed by them.
    pub fn untouched(&self, paths: &Paths, path: &std::path::Path) -> bool {
        self.hash(&paths.tilde(path))
            .is_some_and(|hash| files::hash_of(path).as_ref() == Some(hash))
    }

    /// Writes a file and remembers it.
    pub fn write(&mut self, paths: &Paths, path: &std::path::Path, content: &[u8]) -> Result<()> {
        files::write(path, content)?;
        self.files.insert(paths.tilde(path), files::hash(content));
        Ok(())
    }

    /// Removes a file that was written here and that the user has not changed. Says whether it is gone.
    pub fn remove(&mut self, paths: &Paths, path: &std::path::Path) -> Result<bool> {
        let gone = if self.untouched(paths, path) {
            // Folders that are empty then go too, up to those that were there before.
            let stop = [&paths.claude, &paths.data, &paths.local]
                .into_iter()
                .find(|dir| path.starts_with(dir))
                .unwrap_or(&paths.home);
            files::remove(path, stop)?;
            true
        } else {
            !path.exists()
        };
        self.files.remove(&paths.tilde(path));
        Ok(gone)
    }
}

/// The text a file had before the first change, kept to be put back when everything else is undone.
pub fn keep_original(paths: &Paths, name: &str, text: &str) -> Result<()> {
    let file = paths.state.join("original").join(name);
    if !file.exists() {
        files::write(&file, text.as_bytes())?;
    }
    Ok(())
}

pub fn original(paths: &Paths, name: &str) -> Option<String> {
    files::read(&paths.state.join("original").join(name))
}
