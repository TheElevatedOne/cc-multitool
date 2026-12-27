//! The commands `/info` and `/clean`: plugins from a marketplace that lies in the data directory.
//! Claude Code itself enters and removes them.

use crate::{catalog, files, paths::Paths, paths::which, settings};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

/// The name of the marketplace: `info@cc-multitool`.
pub const MARKETPLACE: &str = "cc-multitool";

/// The first version of Claude Code whose plugins can bring a command of this kind.
pub const NEEDS: (u32, u32, u32) = (2, 1, 287);

pub struct About {
    pub summary: String,
    pub text: String,
}

/// What the catalogue says about a command.
pub fn about(name: &str) -> About {
    let files = catalog::files_below(&format!("marketplace/plugins/{name}"));
    let read = |path: &str| {
        files
            .iter()
            .find(|(p, _)| p == path)
            .and_then(|(_, content)| std::str::from_utf8(content).ok())
            .unwrap_or("")
    };
    let plugin: Value =
        serde_json::from_str(read(".claude-plugin/plugin.json")).unwrap_or_default();
    About {
        summary: plugin["description"].as_str().unwrap_or("").to_string(),
        text: read("README.md").trim().to_string(),
    }
}

/// Another plugin that brings the same command and is switched on.
pub fn same_name(paths: &Paths, name: &str) -> Option<String> {
    let (settings, _) = settings::load(&paths.settings_json()).ok()?;
    settings["enabledPlugins"]
        .as_object()?
        .iter()
        .filter(|(_, on)| **on == true)
        .map(|(id, _)| id)
        .find(|id| {
            id.split_once('@')
                .is_some_and(|(n, from)| n == name && from != MARKETPLACE)
        })
        .cloned()
}

pub fn is_on(settings: &Value, name: &str) -> bool {
    settings["enabledPlugins"][format!("{name}@{MARKETPLACE}")] == true
}

/// Where the marketplace lies.
pub fn dir(paths: &Paths) -> PathBuf {
    paths.data.join("marketplace")
}

/// Claude Code: on the PATH, or where its installer puts it.
pub fn claude(paths: &Paths) -> Option<PathBuf> {
    which("claude").or_else(|| {
        let exe = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        [
            paths.bin().join(exe),
            paths.claude.join("local").join(exe),
            PathBuf::from("/opt/homebrew/bin/claude"),
        ]
        .into_iter()
        .find(|p| p.is_file())
    })
}

/// The version of Claude Code.
pub fn version(paths: &Paths) -> Option<(u32, u32, u32)> {
    let out = Command::new(claude(paths)?)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    numbers(&String::from_utf8_lossy(&out.stdout))
}

/// `2.1.358 (Claude Code)` → (2, 1, 358).
pub fn numbers(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().unwrap_or(0));
    Some((
        parts.next()?,
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ))
}

fn run(paths: &Paths, args: &[&str]) -> Result<String> {
    let claude = claude(paths).context(
        "Claude Code was not found. Install it, then run `cc-multitool update` to add the commands",
    )?;
    let done = Command::new(claude)
        .arg("plugin")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("claude did not start")?;
    let out = String::from_utf8_lossy(&done.stdout).into_owned();
    if !done.status.success() {
        let text = format!("{out}{}", String::from_utf8_lossy(&done.stderr));
        let last = text.trim().lines().last().unwrap_or("it failed");
        bail!(
            "claude plugin {}: {}",
            args.join(" "),
            crate::prefs::shortened(last, 300)
        );
    }
    Ok(out)
}

fn listed(paths: &Paths, args: &[&str], key: &str, name: &str) -> bool {
    run(paths, args)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|list| list.as_array().cloned())
        .is_some_and(|list| list.iter().any(|entry| entry[key] == name))
}

/// Switches a command on. The files of the marketplace are there already.
pub fn add(paths: &Paths, name: &str) -> Result<()> {
    if let Some(have) = version(paths)
        && have < NEEDS
    {
        let (a, b, c) = NEEDS;
        bail!("/{name} needs Claude Code {a}.{b}.{c} or newer: run `claude update`");
    }
    if !listed(
        paths,
        &["marketplace", "list", "--json"],
        "name",
        MARKETPLACE,
    ) {
        let dir = dir(paths);
        run(paths, &["marketplace", "add", &dir.to_string_lossy()])?;
    }
    let id = format!("{name}@{MARKETPLACE}");
    let what = if listed(paths, &["list", "--json"], "id", &id) {
        "enable"
    } else {
        "install"
    };
    run(paths, &[what, &id])?;
    Ok(())
}

/// Switches a command off, and forgets the marketplace with the last one.
pub fn remove(paths: &Paths, name: &str, last: bool) -> Result<()> {
    run(paths, &["uninstall", &format!("{name}@{MARKETPLACE}")])?;
    if last {
        run(paths, &["marketplace", "remove", MARKETPLACE])?;
        // Claude Code keeps an old copy for a week; nothing uses it any more.
        let cache = paths.claude.join("plugins/cache").join(MARKETPLACE);
        let _ = std::fs::remove_dir_all(cache);
    }
    Ok(())
}

/// The files of the marketplace, with the place each belongs in.
pub fn files(paths: &Paths) -> Vec<(PathBuf, &'static [u8])> {
    catalog::files_below("marketplace")
        .into_iter()
        .map(|(path, content)| (dir(paths).join(path), content))
        .collect()
}

/// Whether the files on the disk are those of this version.
pub fn current(paths: &Paths) -> bool {
    files(paths)
        .iter()
        .all(|(path, content)| files::hash_of(path) == Some(files::hash(content)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert_eq!(numbers("2.1.358 (Claude Code)"), Some((2, 1, 358)));
        assert!(numbers("2.1.99").unwrap() < NEEDS && numbers("3.0").unwrap() > NEEDS);
        assert_eq!(numbers("none"), None);
    }

    #[test]
    fn a_command_of_another_plugin_is_seen() {
        let dir = Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        assert_eq!(same_name(&paths, "info"), None);
        crate::files::write(
            &paths.settings_json(),
            br#"{"enabledPlugins": {"info@local": true, "clean@local": false, "info@cc-multitool": true}}"#,
        )
        .unwrap();
        assert_eq!(same_name(&paths, "info").as_deref(), Some("info@local"));
        assert_eq!(same_name(&paths, "clean"), None);
        let (settings, _) = settings::load(&paths.settings_json()).unwrap();
        assert!(is_on(&settings, "info") && !is_on(&settings, "clean"));
    }
}
