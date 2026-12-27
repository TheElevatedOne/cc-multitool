//! A copy of every file a run is going to change, made before it does.

use crate::{files, paths::Paths};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// So many are kept.
const KEEP: usize = 10;

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    path: PathBuf,
    /// The copy in the backup; none when the file was not there.
    copy: Option<String>,
}

fn dir(paths: &Paths) -> PathBuf {
    paths.state.join("backups")
}

/// The names of the backups, the oldest first.
pub fn list(paths: &Paths) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("index.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort_by_cached_key(|name| parts(name));
    out
}

/// The time in a name, and which one of that second it is: `2026-01-31_10-20-30_2`.
fn parts(name: &str) -> (String, u32) {
    let (stamp, number) = name
        .split_at_checked("2026-01-31_10-20-30".len())
        .unwrap_or((name, ""));
    let number = number.trim_start_matches('_').parse().unwrap_or(1);
    (stamp.to_string(), number)
}

#[cfg(unix)]
fn only_mine(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn only_mine(_dir: &Path) {}

/// Copies the files, and notes those that are not there yet. Returns the name of the backup.
pub fn make(paths: &Paths, touched: &BTreeSet<PathBuf>) -> Result<String> {
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let same = list(paths).last().map(|name| parts(name));
    let name = match same {
        Some((last, number)) if last == stamp => format!("{stamp}_{}", number + 1),
        _ => stamp,
    };
    let to = dir(paths).join(&name);
    fs::create_dir_all(&to).with_context(|| format!("cannot make {}", to.display()))?;
    only_mine(&dir(paths));
    let mut index = Vec::new();
    for (n, path) in touched.iter().enumerate() {
        let copy = if path.is_file() {
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let copy = format!("{n:03}-{file}");
            fs::copy(path, to.join(&copy))
                .with_context(|| format!("cannot copy {}", path.display()))?;
            Some(copy)
        } else {
            None
        };
        index.push(Entry {
            path: path.clone(),
            copy,
        });
    }
    files::write(
        &to.join("index.json"),
        serde_json::to_string_pretty(&index)?.as_bytes(),
    )?;
    let all = list(paths);
    for old in all.iter().take(all.len().saturating_sub(KEEP)) {
        let _ = fs::remove_dir_all(dir(paths).join(old));
    }
    Ok(name)
}

/// Puts the files of a backup back, and removes those that were not there. Returns what was done.
pub fn restore(paths: &Paths, name: Option<&str>) -> Result<Vec<String>> {
    let all = list(paths);
    let name = match name {
        Some(name) => all
            .iter()
            .find(|n| *n == name)
            .with_context(|| format!("there is no backup {name}"))?,
        None => all.last().context("there is no backup")?,
    };
    let from = dir(paths).join(name);
    let index: Vec<Entry> = serde_json::from_str(
        &files::read(&from.join("index.json")).context("the backup cannot be read")?,
    )?;
    let mut done = Vec::new();
    let mut touched = BTreeSet::new();
    for entry in &index {
        touched.insert(entry.path.clone());
        if entry.copy.as_ref().is_some_and(|c| !from.join(c).is_file()) {
            bail!("the backup {name} is not complete, nothing was changed");
        }
    }
    // What is there now can be had back too.
    let now = make(paths, &touched)?;
    for entry in index {
        let shown = paths.tilde(&entry.path);
        match entry.copy {
            Some(copy) => {
                if files::write(&entry.path, &fs::read(from.join(copy))?)? {
                    done.push(format!("put back {shown}"));
                }
            }
            None if entry.path.exists() => {
                files::remove(&entry.path, &paths.home)?;
                done.push(format!("removed {shown}, it was not there"));
            }
            None => {}
        }
    }
    done.push(format!("The state from before this is the backup {now}."));
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_is_the_last_also_within_a_second() {
        let home = files::testing::Dir::new();
        let paths = Paths::of(home.0.clone(), None);
        let file = home.0.join("a.md");
        for n in 0..25 {
            files::write(&file, n.to_string().as_bytes()).unwrap();
            let name = make(&paths, &BTreeSet::from([file.clone()])).unwrap();
            assert_eq!(list(&paths).last(), Some(&name));
        }
        assert_eq!(list(&paths).len(), KEEP);
        files::write(&file, b"changed").unwrap();
        restore(&paths, None).unwrap();
        assert_eq!(files::read(&file).unwrap(), "24");
    }

    #[test]
    fn files_come_back_and_new_ones_go() {
        let home = files::testing::Dir::new();
        let paths = Paths::of(home.0.clone(), None);
        let (old, new) = (home.0.join("a/old.md"), home.0.join("b/new.md"));
        files::write(&old, b"before").unwrap();
        let name = make(&paths, &BTreeSet::from([old.clone(), new.clone()])).unwrap();
        files::write(&old, b"after").unwrap();
        files::write(&new, b"new").unwrap();
        assert_eq!(list(&paths), std::slice::from_ref(&name));
        restore(&paths, Some(&name)).unwrap();
        assert_eq!(files::read(&old).unwrap(), "before");
        assert!(!home.0.join("b").exists());
        // The last one is what was there before the restore.
        restore(&paths, None).unwrap();
        assert_eq!(files::read(&old).unwrap(), "after");
        assert_eq!(files::read(&new).unwrap(), "new");
        assert!(restore(&paths, Some("x")).is_err());
    }
}
