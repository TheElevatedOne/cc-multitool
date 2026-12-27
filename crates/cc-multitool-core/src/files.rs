//! Reading and writing files so that nobody ever sees half of one.

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Unix seconds.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The text of a file, or nothing when it cannot be read.
pub fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// The file a path leads to: a settings file is often a link into a dotfiles repository, and
/// the link must stay one.
fn target(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Writes a file in one go: a new file next to it takes its place. Its permissions stay, and so
/// does a link that leads to it. Nothing is written when the content is there already.
pub fn write(path: &Path, content: &[u8]) -> Result<bool> {
    let path = target(path);
    if fs::read(&path).is_ok_and(|old| old == content) {
        return Ok(false);
    }
    let dir = path.parent().context("a file needs a directory")?;
    fs::create_dir_all(dir).with_context(|| format!("cannot make {}", dir.display()))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let next = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let done = (|| {
        fs::write(&next, content)?;
        if let Ok(old) = fs::metadata(&path) {
            fs::set_permissions(&next, old.permissions())?;
        }
        fs::rename(&next, &path).or_else(|error| {
            if move_away(&path) {
                fs::rename(&next, &path)
            } else {
                Err(error)
            }
        })
    })();
    if done.is_err() {
        let _ = fs::remove_file(&next);
    }
    done.with_context(|| format!("cannot write {}", path.display()))?;
    Ok(true)
}

/// Windows neither replaces nor removes a program that runs, but it can be moved: to the temporary
/// directory, or aside when that is on another drive.
#[cfg(windows)]
fn move_away(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = format!("{name}.{}-{}.old", now(), std::process::id());
    fs::rename(path, std::env::temp_dir().join(&name)).is_ok()
        || fs::rename(path, path.with_file_name(name)).is_ok()
}

#[cfg(not(windows))]
fn move_away(_path: &Path) -> bool {
    false
}

#[cfg(unix)]
pub fn make_program(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
pub fn make_program(_path: &Path) -> Result<()> {
    Ok(())
}

/// Removes a file, and then the directories above it that are empty, up to `stop`.
pub fn remove(path: &Path, stop: &Path) -> Result<()> {
    if path.symlink_metadata().is_ok() {
        fs::remove_file(path)
            .or_else(|error| if move_away(path) { Ok(()) } else { Err(error) })
            .with_context(|| format!("cannot remove {}", path.display()))?;
    }
    let mut dir = path.parent();
    while let Some(now) = dir {
        // Fails when something is left in it, which is what is wanted.
        if now == stop || !now.starts_with(stop) || fs::remove_dir(now).is_err() {
            break;
        }
        dir = now.parent();
    }
    Ok(())
}

pub fn hash(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn hash_of(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|c| hash(&c))
}

/// Every file below a directory, sorted. Hidden ones are left out.
pub fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if path.is_dir() {
                // A link to a directory above would never end.
                if !path.is_symlink() {
                    todo.push(path);
                }
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Roughly how many tokens a text costs: about four characters each.
pub fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

#[cfg(test)]
pub(crate) mod testing {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    /// A directory of its own for a test; it is gone when the test is over.
    pub struct Dir(pub PathBuf);

    impl Dir {
        pub fn new() -> Dir {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("cc-multitool-test-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{testing::Dir, *};

    #[test]
    fn a_file_is_written_once_and_removed_with_its_empty_directories() {
        let dir = Dir::new();
        let file = dir.0.join("a/b/c.md");
        assert!(write(&file, b"one").unwrap());
        assert!(!write(&file, b"one").unwrap());
        assert!(write(&file, b"two").unwrap());
        assert_eq!(read(&file).unwrap(), "two");
        assert_eq!(walk(&dir.0), std::slice::from_ref(&file));
        fs::write(dir.0.join("a/keep.md"), "x").unwrap();
        remove(&file, &dir.0).unwrap();
        assert!(!dir.0.join("a/b").exists());
        assert!(dir.0.join("a/keep.md").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_permissions_stay() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Dir::new();
        let (real, link) = (dir.0.join("real.json"), dir.0.join("settings.json"));
        fs::write(&real, "{}").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write(&link, b"{\"a\": 1}").unwrap();
        assert!(link.is_symlink());
        assert_eq!(read(&real).unwrap(), "{\"a\": 1}");
        assert_eq!(real.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_hash_is_the_usual_hex() {
        assert_eq!(
            hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
