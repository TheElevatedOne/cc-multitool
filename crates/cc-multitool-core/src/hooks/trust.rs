//! Trusts the repositories below the projects folder, so that Claude Code does not ask for each.

use super::Here;
use crate::{files, paths::Paths};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// How far below the projects folder a project may lie: `category/project/part`.
const DEPTH: usize = 3;

/// The folder itself and the repositories in it. Claude Code asks once per repository.
fn projects(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if hidden || path.is_symlink() || !path.is_dir() {
            continue;
        }
        if path.join(".git").exists() {
            out.push(path.clone());
        }
        if depth > 1 {
            projects(&path, depth - 1, out);
        }
    }
}

/// Where it is written down which folders were not trusted before.
fn list(paths: &Paths) -> PathBuf {
    paths.state.join("trusted.json")
}

fn name(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn load(paths: &Paths) -> Result<Value> {
    let text = files::read(&paths.claude_json).unwrap_or_else(|| "{}".into());
    serde_json::from_str(&text)
        .with_context(|| format!("{} is not valid", paths.claude_json.display()))
}

/// The projects that Claude Code would still ask about.
pub fn untrusted(here: &Here) -> Result<Vec<String>> {
    let Some(dir) = here
        .config
        .details
        .get("projects_dir")
        .filter(|d| !d.trim().is_empty())
    else {
        return Ok(Vec::new());
    };
    let dir = here.paths.expand(dir);
    // Never the home directory, or everything would be trusted.
    if !dir.is_dir() || here.paths.home.starts_with(&dir) {
        return Ok(Vec::new());
    }
    let mut all = vec![dir.clone()];
    projects(&dir, DEPTH, &mut all);
    let settings = load(here.paths)?;
    let new = all.iter().map(|p| name(p));
    Ok(new
        .filter(|p| settings["projects"][p]["hasTrustDialogAccepted"] != true)
        .collect())
}

/// Marks what is not trusted yet. Returns the folders that are new.
pub fn run(here: &Here) -> Result<Vec<String>> {
    let new = untrusted(here)?;
    if new.is_empty() {
        return Ok(new);
    }
    let mut settings = load(here.paths)?;
    for path in &new {
        let project = &mut settings["projects"][path];
        if !project.is_object() {
            *project = json!({});
        }
        project["hasTrustDialogAccepted"] = json!(true);
    }
    let mut known: Vec<String> = files::read(&list(here.paths))
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    known.extend(new.iter().cloned());
    files::write(&list(here.paths), serde_json::to_string(&known)?.as_bytes())?;
    save(here.paths, &settings)?;
    Ok(new)
}

fn save(paths: &Paths, settings: &Value) -> Result<()> {
    let text = serde_json::to_string_pretty(settings)?;
    files::write(&paths.claude_json, text.as_bytes())?;
    Ok(())
}

/// Takes the marks back that were made here: Claude Code asks about those folders again.
pub fn undo(paths: &Paths) -> Result<()> {
    let Some(known) = files::read(&list(paths)) else {
        return Ok(());
    };
    let known: Vec<String> = serde_json::from_str(&known)?;
    let mut settings = load(paths)?;
    if let Some(projects) = settings["projects"].as_object_mut() {
        for path in &known {
            let Some(project) = projects.get_mut(path).and_then(Value::as_object_mut) else {
                continue;
            };
            project.shift_remove("hasTrustDialogAccepted");
            if project.is_empty() {
                projects.shift_remove(path);
            }
        }
    }
    save(paths, &settings)?;
    files::remove(&list(paths), &paths.state)
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};

    #[test]
    fn repositories_below_the_projects_folder_are_trusted_and_nothing_else() {
        let mut home = Home::new();
        for dir in ["work/a", "work/c/b", "work/c/d/e", "work/c/d/e/f", "other"] {
            home.write(&format!("{dir}/.git/HEAD"), "x");
        }
        home.write("work/plain/x", "x");
        let trusted = |home: &Home| {
            let here = Here {
                paths: &home.paths,
                config: &home.config,
            };
            let base = home.paths.home.to_string_lossy().replace('\\', "/");
            let mut new: Vec<String> = run(&here)
                .unwrap()
                .iter()
                .map(|p| p.replace(&format!("{base}/"), ""))
                .collect();
            new.sort();
            new
        };
        assert!(trusted(&home).is_empty());
        let set = |home: &mut Home, dir: &str| {
            home.config
                .details
                .insert("projects_dir".into(), dir.into());
        };
        set(&mut home, "~");
        assert!(trusted(&home).is_empty());
        set(&mut home, "~/work");
        assert_eq!(trusted(&home), ["work", "work/a", "work/c/b", "work/c/d/e"]);
        assert!(trusted(&home).is_empty());
        let text = files::read(&home.paths.claude_json).unwrap();
        assert!(!text.contains("other") && !text.contains("plain"));
        undo(&home.paths).unwrap();
        let text = files::read(&home.paths.claude_json).unwrap();
        assert!(!text.contains("work"));
        assert_eq!(trusted(&home).len(), 4);
    }
}
