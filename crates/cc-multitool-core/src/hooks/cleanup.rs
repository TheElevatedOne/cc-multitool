//! Deletes large files that sessions have left in Claude's temporary directories.

use super::{Answer, Here};
use crate::{files, files::now};
use anyhow::Result;
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// The number of the user, as in `/tmp/claude-1000`.
#[cfg(unix)]
fn uid(home: &Path) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(home).ok().map(|m| m.uid())
}

#[cfg(not(unix))]
fn uid(_home: &Path) -> Option<u32> {
    None
}

/// Claude Code's own directories, and no other.
fn directories(home: &Path) -> Vec<PathBuf> {
    let base = env::var_os("CLAUDE_CODE_TMPDIR").map(PathBuf::from);
    let mut bases: Vec<PathBuf> = base.into_iter().chain([env::temp_dir()]).collect();
    if cfg!(unix) {
        bases.push("/tmp".into());
    }
    if cfg!(target_os = "macos") {
        bases.push("/private/tmp".into());
    }
    let mut out: Vec<PathBuf> = bases
        .iter()
        .flat_map(|base| {
            let numbered = uid(home).map(|uid| base.join(format!("claude-{uid}")));
            [Some(base.join("claude")), numbered]
        })
        .flatten()
        .filter(|dir| dir.is_dir() && !dir.is_symlink())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Deletes the files in a directory that are larger than `size` and older than `age`, then the
/// directories that are empty and as old. Links are not followed.
fn clean(dir: &Path, size: u64, age: Duration) -> u64 {
    let mut freed = 0;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        let old = [meta.modified(), meta.accessed()]
            .into_iter()
            .flatten()
            .all(|t| t.elapsed().is_ok_and(|e| e > age));
        if meta.is_dir() {
            freed += clean(&path, size, age);
            if old {
                // Fails when something is left in it.
                let _ = fs::remove_dir(&path);
            }
        } else if meta.is_file() && meta.len() > size && old && fs::remove_file(&path).is_ok() {
            freed += meta.len();
        }
    }
    freed
}

pub fn run(here: &Here) -> Result<Answer> {
    let stamp = here.paths.state.join("cleaned");
    let last = files::read(&stamp).and_then(|t| t.trim().parse().ok());
    if last.is_some_and(|last: i64| now() - last < 86_400) {
        return Ok(Answer::Nothing);
    }
    files::write(&stamp, now().to_string().as_bytes())?;
    let limits = &here.config.cleanup;
    let age = Duration::from_secs(limits.min_hours.max(1) * 3600);
    for dir in directories(&here.paths.home) {
        clean(&dir, limits.min_mb * 1024 * 1024, age);
    }
    Ok(Answer::Nothing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;
    use std::time::SystemTime;

    #[test]
    fn only_large_old_files_go() {
        let dir = Dir::new();
        let make = |name: &str, size: usize, hours: u64| {
            let path = dir.0.join(name);
            files::write(&path, &vec![0; size]).unwrap();
            let time = SystemTime::now() - Duration::from_secs(hours * 3600);
            let times = fs::FileTimes::new().set_accessed(time).set_modified(time);
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_times(times)
                .unwrap();
            path
        };
        let gone = make("s/old-large", 2000, 30);
        let kept = [
            make("s/old-small", 10, 30),
            make("s/new-large", 2000, 1),
            make("t/new", 1, 0),
        ];
        assert_eq!(clean(&dir.0, 1000, Duration::from_secs(24 * 3600)), 2000);
        assert!(!gone.exists() && kept.iter().all(|k| k.exists()));
    }
}
