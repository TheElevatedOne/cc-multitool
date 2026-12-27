//! Everything that can be switched on, as the menu and the command line show it.

use crate::{
    account::Account,
    catalog,
    config::Config,
    details, header, hooks,
    manifest::Manifest,
    paths::{Paths, which},
    plugins,
    prefs::{self, Load, Origin, Preference, readable},
    tools,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub const HOOKS: &str = "hooks";
pub const SETTINGS: &str = "settings";
pub const SKILLS: &str = "skills";
pub const TOOLS: &str = "tools";

/// A setting of the catalogue: one key of settings.json.
#[derive(Clone, Debug, Deserialize)]
pub struct Setting {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// `permissions.deny`
    pub key: String,
    pub value: Value,
    /// The value is a list whose entries are added to the ones that are there.
    #[serde(default)]
    pub add: bool,
    #[serde(default)]
    pub conflicts: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Preference(Origin),
    Hook,
    Setting,
    Skill,
    Command,
    Tool,
}

#[derive(Clone, Debug)]
pub struct Item {
    /// `output/short-replies`, `hook/usage-week`, `setting/...`, `skill/...`, `command/info`, `tool/cc-hw`.
    pub id: String,
    /// The page of the menu it is on.
    pub page: String,
    pub kind: Kind,
    pub title: String,
    pub summary: String,
    /// What the preview shows.
    pub text: String,
    /// The way a preference is loaded when nothing else is said.
    pub load: Option<Load>,
    pub repeat: bool,
    /// Why it cannot be switched here. What is on already stays on.
    pub blocked: Option<String>,
    /// What to know before switching it on.
    pub hint: Option<String>,
    /// The question to say yes to before it goes on, with this account. No profile switches it on then.
    pub ask: Option<String>,
    pub conflicts: Vec<String>,
    /// What has to be on for it.
    pub requires: Vec<String>,
    /// What it costs in every session that loads it.
    pub tokens: usize,
}

/// A page of the menu.
#[derive(Clone, Debug)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub summary: String,
}

/// The programs a condition of `needs` stands for.
fn program_hint(need: &str) -> Option<String> {
    let (program, name) = match need {
        "gh" => ("gh", "the GitHub program gh"),
        "hyprland" => ("hyprctl", "Hyprland"),
        "arch" => ("makepkg", "Arch Linux"),
        other => (other, other),
    };
    which(program)
        .is_none()
        .then(|| format!("Made for {name}, which is not on this computer."))
}

/// Why something with these conditions cannot be had, and what to know about it.
fn conditions(needs: &[String], config: &Config) -> (Option<String>, Option<String>) {
    let (mut blocked, mut hint) = (None, None);
    for need in needs {
        if let Some(key) = need.strip_prefix("detail:") {
            if config.details.get(key).is_none_or(|d| d.trim().is_empty()) {
                blocked = Some(fill_in(&[key.to_string()]));
            }
            continue;
        }
        let here = match need.as_str() {
            "linux" => cfg!(target_os = "linux"),
            "macos" => cfg!(target_os = "macos"),
            "windows" => cfg!(windows),
            "unix" => cfg!(unix),
            other => {
                hint = hint.or_else(|| program_hint(other));
                continue;
            }
        };
        if !here {
            blocked = Some(format!("Only for {}.", readable(need)));
        }
    }
    (blocked, hint)
}

fn fill_in(keys: &[String]) -> String {
    let names: Vec<String> = keys
        .iter()
        .map(|key| format!("\"{}\"", field_title(key)))
        .collect();
    format!("Fill in {} in Your details first.", names.join(" and "))
}

fn of_preference(pref: &Preference, config: &Config) -> Item {
    let (mut blocked, mut hint) = conditions(&pref.needs, config);
    if pref.empty() {
        blocked = blocked.or(Some(if pref.missing.is_empty() {
            "The file is empty.".into()
        } else {
            fill_in(&pref.missing)
        }));
    } else if !pref.missing.is_empty() {
        let names: Vec<String> = pref.missing.iter().map(|key| field_title(key)).collect();
        hint = hint.or(Some(format!(
            "Says more with {} filled in in Your details.",
            names.join(" and ")
        )));
    }
    Item {
        id: pref.id.clone(),
        page: pref.category().to_string(),
        kind: Kind::Preference(pref.origin),
        title: pref.title.clone(),
        summary: pref.summary.clone(),
        text: pref.body().trim_end().to_string(),
        load: Some(pref.load),
        repeat: pref.repeat,
        blocked,
        hint,
        ask: None,
        conflicts: pref.conflicts.clone(),
        requires: pref.requires.clone(),
        tokens: pref.tokens(),
    }
}

fn field_title(key: &str) -> String {
    catalog::fields()
        .iter()
        .find(|f| f.key == key)
        .map_or_else(|| key.to_string(), |f| f.title.clone())
}

/// An item that is no preference.
pub(crate) fn plain(
    kind: Kind,
    page: &str,
    id: String,
    title: &str,
    summary: &str,
    text: String,
) -> Item {
    Item {
        id,
        page: page.to_string(),
        kind,
        title: title.to_string(),
        summary: summary.to_string(),
        text,
        load: None,
        repeat: false,
        blocked: None,
        hint: None,
        ask: None,
        conflicts: Vec::new(),
        requires: Vec::new(),
        tokens: 0,
    }
}

/// The SKILL.md of a skill of the catalogue, filled in.
pub fn skill_text(name: &str, config: &Config) -> String {
    catalog::files_below(&format!("skills/{name}"))
        .into_iter()
        .find(|(path, _)| path == "SKILL.md")
        .and_then(|(_, content)| std::str::from_utf8(content).ok())
        .map(|text| details::fill(text, &config.details))
        .unwrap_or_default()
}

/// Everything there is on this computer to switch on or off.
pub fn all(paths: &Paths, config: &Config, manifest: &Manifest) -> Vec<Item> {
    let mut out: Vec<Item> = prefs::all(paths, &config.details, manifest)
        .iter()
        .map(|pref| of_preference(pref, config))
        .collect();
    for hook in hooks::HOOKS {
        let mut item = plain(
            Kind::Hook,
            HOOKS,
            format!("hook/{}", hook.id),
            hook.title,
            hook.summary,
            hook.text.trim().to_string(),
        );
        let needs: Vec<String> = hook.needs.iter().map(|n| n.to_string()).collect();
        (item.blocked, item.hint) = conditions(&needs, config);
        out.push(item);
    }
    for setting in catalog::settings() {
        let value = serde_json::to_string_pretty(&setting.value).unwrap_or_default();
        let how = if setting.add { "adds to" } else { "sets" };
        let mut item = plain(
            Kind::Setting,
            SETTINGS,
            format!("setting/{}", setting.id),
            &setting.title,
            &setting.summary,
            format!("settings.json, {how} `{}`:\n\n{value}", setting.key),
        );
        item.conflicts = setting
            .conflicts
            .iter()
            .map(|c| format!("setting/{c}"))
            .collect();
        out.push(item);
    }
    let account = Account::load(paths);
    for name in catalog::commands() {
        let about = plugins::about(&name);
        let mut item = plain(
            Kind::Command,
            about.page.as_deref().unwrap_or(SKILLS),
            format!("command/{name}"),
            &about.title,
            &about.summary,
            about.text,
        );
        item.ask = about
            .ask
            .filter(|(doubt, _)| account.asks(*doubt))
            .map(|(_, question)| question);
        if let Some(other) = plugins::same_name(paths, &name) {
            item.blocked = Some(format!("The plugin {other} has this command already."));
        }
        out.push(item);
    }
    for name in catalog::skills() {
        let text = skill_text(&name, config);
        let (header, body) = header::split(&text);
        let mut item = plain(
            Kind::Skill,
            SKILLS,
            format!("skill/{name}"),
            header.get("title").unwrap_or(&name),
            header.get("summary").unwrap_or(""),
            body.trim_end().to_string(),
        );
        item.requires = header.list("requires");
        // Of a skill only the description is in every session.
        item.tokens = details::fill(header.get("description").unwrap_or(""), &config.details)
            .chars()
            .count()
            .div_ceil(4);
        let file = paths.skills().join(&name).join("SKILL.md");
        if file.exists() && manifest.hash(&paths.tilde(&file)).is_none() {
            item.blocked = Some("There is a skill of your own with this name.".into());
        }
        out.push(item);
    }
    out.extend(tools::items(paths, manifest));
    out
}

/// The name of a page.
pub fn readable_page(id: &str) -> String {
    catalog::categories()
        .iter()
        .find(|c| c.id == id)
        .map_or_else(|| readable(id), |c| c.title.clone())
}

/// The pages of the menu: the categories, then folders of the user's own, then the rest.
pub fn pages(items: &[Item]) -> Vec<Page> {
    let known: BTreeMap<&str, &catalog::Category> = catalog::categories()
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();
    let mut out: Vec<Page> = Vec::new();
    for item in items {
        if out.iter().any(|p| p.id == item.page) {
            continue;
        }
        out.push(match known.get(item.page.as_str()) {
            Some(category) => Page {
                id: category.id.clone(),
                title: category.title.clone(),
                summary: category.summary.clone(),
            },
            None => Page {
                id: item.page.clone(),
                title: readable(&item.page),
                summary: "Your own files in claude.d.".into(),
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_are_checked_for_this_computer() {
        let mut config = Config::default();
        let check = |config: &Config, list: &[&str]| {
            conditions(
                &list.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                config,
            )
        };
        let needs = |list: &[&str]| check(&Config::default(), list);
        assert_eq!(needs(&[]), (None, None));
        let (blocked, _) = needs(&["linux"]);
        assert_eq!(blocked.is_none(), cfg!(target_os = "linux"));
        let (blocked, hint) = needs(&["no-such-program-here"]);
        assert!(blocked.is_none() && hint.unwrap().contains("no-such-program-here"));
        let (blocked, _) = needs(&["detail:projects_dir"]);
        assert!(blocked.unwrap().contains("Fill in"));
        config.details.insert("projects_dir".into(), "~/x".into());
        assert_eq!(check(&config, &["detail:projects_dir"]), (None, None));
    }
}
