//! What can be found out about "Your details", so that nobody has to type it.

use crate::{details::Details, files, paths::Paths};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

/// Folders people keep their projects in, however they are capitalised.
const USUAL: [&str; 9] = [
    "projects",
    "code",
    "dev",
    "developer",
    "src",
    "git",
    "repos",
    "workspace",
    "work",
];

/// The folder in `dir` that has the first of these names, written the way it is on the disk.
fn folder(dir: &Path, names: &[&str]) -> Option<String> {
    let all: Vec<String> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let named = |name: &&str| all.iter().find(|n| n.to_lowercase() == **name).cloned();
    names.iter().find_map(named)
}

/// Values for fields, as far as this computer says something about them.
pub fn all(paths: &Paths) -> Details {
    let settings = paths
        .config
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let mut out = Details::new();
    let mut put = |key: &str, value: Option<String>| {
        if let Some(value) = value {
            out.insert(key.into(), value);
        }
    };
    put("projects_dir", projects(paths));
    put(
        "github_user",
        ["gh", "GitHub CLI"]
            .iter()
            .find_map(|dir| github_user(&files::read(&settings.join(dir).join("hosts.yml"))?)),
    );
    let dirs = files::read(&settings.join("user-dirs.dirs")).unwrap_or_default();
    let pictures = user_dir(&dirs, "PICTURES", paths).unwrap_or_else(|| "~/Pictures".into());
    let screenshots = folder(&paths.expand(&pictures), &["screenshots"]);
    put(
        "screenshots_dir",
        screenshots.map(|name| format!("{pictures}/{name}")),
    );
    let videos = user_dir(&dirs, "VIDEOS", paths).unwrap_or_else(|| {
        if cfg!(target_os = "macos") {
            "~/Movies"
        } else {
            "~/Videos"
        }
        .into()
    });
    put(
        "recordings_dir",
        Some(videos).filter(|dir| paths.expand(dir).is_dir()),
    );
    out
}

/// The folder right below the home folder that most projects of Claude Code are in, or one with a
/// usual name.
fn projects(paths: &Paths) -> Option<String> {
    let known: Value = files::read(&paths.claude_json)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for path in known["projects"]
        .as_object()
        .into_iter()
        .flat_map(|p| p.keys())
    {
        let Ok(below) = Path::new(path).strip_prefix(&paths.home) else {
            continue;
        };
        let mut parts = below.components();
        if let (Some(first), Some(_)) = (parts.next(), parts.next()) {
            let first = first.as_os_str().to_string_lossy();
            if !first.starts_with('.') {
                *count.entry(first.into_owned()).or_default() += 1;
            }
        }
    }
    let most = count
        .into_iter()
        .filter(|(name, _)| paths.home.join(name).is_dir())
        .max_by_key(|(_, n)| *n)
        .filter(|(_, n)| *n > 1);
    most.map(|(name, _)| name)
        .or_else(|| folder(&paths.home, &USUAL))
        .map(|name| format!("~/{name}"))
}

/// The account in the settings of `gh`. The file can hold a token too; nothing else is read from it.
fn github_user(hosts: &str) -> Option<String> {
    let mut here = false;
    for line in hosts.lines() {
        if !line.starts_with(char::is_whitespace) {
            here = line.trim_end() == "github.com:";
        } else if here && let Some(user) = line.trim().strip_prefix("user:") {
            return Some(user.trim().trim_matches(['"', '\'']).to_string())
                .filter(|u| !u.is_empty());
        }
    }
    None
}

/// `XDG_PICTURES_DIR="$HOME/pictures"` → `~/pictures`
fn user_dir(dirs: &str, name: &str, paths: &Paths) -> Option<String> {
    let start = format!("XDG_{name}_DIR=");
    let value = dirs.lines().find_map(|l| l.trim().strip_prefix(&start))?;
    let value = value.trim().trim_matches('"');
    let value = match value.strip_prefix("$HOME") {
        Some(rest) => format!("~{rest}"),
        None => paths.tilde(Path::new(value)),
    };
    let value = value.trim_end_matches('/').to_string();
    (value != "~").then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{testing::Dir, write};
    use std::fs;

    #[test]
    fn details_are_found_on_the_computer() {
        let dir = Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        assert!(all(&paths).is_empty());
        fs::create_dir_all(dir.0.join("repos/a")).unwrap();
        assert_eq!(all(&paths)["projects_dir"], "~/repos");
        fs::create_dir_all(dir.0.join("things/pics/screenshots")).unwrap();
        fs::create_dir_all(dir.0.join("workdir")).unwrap();
        let project = |name: &str| dir.0.join(name).to_string_lossy().into_owned();
        let projects = serde_json::json!({"projects": {
            project("workdir/rust/a"): {}, project("workdir/b"): {}, project("repos/a"): {},
            project(".config/x"): {}, "/tmp/x/y": {},
        }});
        write(&paths.claude_json, projects.to_string().as_bytes()).unwrap();
        let settings = dir.0.join(".config");
        if cfg!(windows) {
            return;
        }
        write(
            &settings.join("gh/hosts.yml"),
            b"example.org:\n    user: other\ngithub.com:\n    users:\n        octo:\n    oauth_token: gho_x\n    user: octo\n",
        )
        .unwrap();
        write(
            &settings.join("user-dirs.dirs"),
            b"# x\nXDG_PICTURES_DIR=\"$HOME/things/pics\"\nXDG_VIDEOS_DIR=\"$HOME/\"\n",
        )
        .unwrap();
        let found = all(&paths);
        assert_eq!(found["projects_dir"], "~/workdir");
        assert_eq!(found["github_user"], "octo");
        assert_eq!(found["screenshots_dir"], "~/things/pics/screenshots");
        assert!(!found.contains_key("recordings_dir"));
    }
}
