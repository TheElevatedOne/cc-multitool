//! What is installed on this computer now, and what the user picks from there.

use crate::{
    claudemd,
    config::Config,
    files, hooks,
    items::{self, Item, Kind},
    manifest::Manifest,
    paths::Paths,
    plugins,
    prefs::{self, Load, Preference},
    profile::Profile,
    settings, tools,
};
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;

/// What is on, by its id. A preference says how it is loaded.
pub type Selection = BTreeMap<String, Option<Load>>;

pub struct System {
    pub paths: Paths,
    pub config: Config,
    pub manifest: Manifest,
    pub settings: Value,
    /// The text of settings.json, when there is one.
    pub settings_text: Option<String>,
    pub claude_md: Option<String>,
    pub items: Vec<Item>,
    pub on: Selection,
    /// Links in CLAUDE.md to files that are not there.
    pub broken: Vec<String>,
}

impl System {
    /// Reads everything. A settings.json or config.toml that is not valid is an error: nothing may be
    /// changed then.
    pub fn load(paths: &Paths) -> Result<System> {
        let config = Config::load(paths)?;
        let manifest = Manifest::load(paths);
        let (settings, settings_text) = settings::load(&paths.settings_json())?;
        let claude_md = files::read(&paths.claude_md());
        let items = items::all(paths, &config, &manifest);
        let mut on = Selection::new();
        let mut broken = Vec::new();
        for (id, load) in claudemd::links(claude_md.as_deref().unwrap_or("")) {
            if paths.claude_d().join(format!("{id}.md")).is_file() {
                on.insert(id, Some(load));
            } else {
                broken.push(id);
            }
        }
        for id in settings::hooks_on(&settings) {
            on.insert(format!("hook/{id}"), None);
        }
        for setting in crate::catalog::settings() {
            if settings::is_on(&settings, setting) {
                on.insert(format!("setting/{}", setting.id), None);
            }
        }
        for item in &items {
            let is_on = match item.kind {
                Kind::Command => {
                    plugins::is_on(&settings, &item.id["command/".len()..])
                        || manifest.waiting.contains(&item.id)
                }
                Kind::Skill => {
                    let file = paths.skills().join(&item.id["skill/".len()..]);
                    let file = file.join("SKILL.md");
                    file.exists() && manifest.hash(&paths.tilde(&file)).is_some()
                }
                Kind::Tool => tools::is_there(paths, &item.id),
                _ => false,
            };
            if is_on {
                on.insert(item.id.clone(), None);
            }
        }
        // A hook this version does not have is taken out with the next change.
        on.retain(|id, _| match id.strip_prefix("hook/") {
            Some(id) => hooks::HOOKS.iter().any(|h| h.id == id),
            None => true,
        });
        Ok(System {
            paths: paths.clone(),
            config,
            manifest,
            settings,
            settings_text,
            claude_md,
            items,
            on,
            broken,
        })
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// The preferences as they will be with a configuration.
    pub fn preferences(&self, config: &Config) -> Vec<Preference> {
        prefs::all(&self.paths, &config.details, &self.manifest)
    }

    /// Whether something was switched on through this program, so that a profile without it
    /// switches it off. What the user has set or written stays, and so do the programs.
    fn ours(&self, id: &str) -> bool {
        match self.item(id).map(|i| i.kind) {
            Some(Kind::Preference(prefs::Origin::Own)) | Some(Kind::Tool) | None => false,
            Some(Kind::Setting) => self.manifest.settings.contains_key(&id["setting/".len()..]),
            Some(_) => true,
        }
    }

    /// What is on with a profile, its configuration, and what of it cannot be had here. What asks before it goes on
    /// is left to the user.
    pub fn with_profile(&self, profile: &Profile) -> Result<(Selection, Config, Vec<String>)> {
        let config = profile.configured(&self.config)?;
        let items = items::all(&self.paths, &config, &self.manifest);
        let mut on: Selection = self
            .on
            .iter()
            .filter(|(id, _)| !self.ours(id))
            .map(|(id, load)| (id.clone(), *load))
            .collect();
        let mut left_out = Vec::new();
        for (id, load) in profile.selection()? {
            match items.iter().find(|i| i.id == id) {
                None => left_out.push(format!("{id}: there is no such entry")),
                Some(item) => {
                    if let Some(why) = item.blocked.as_ref().filter(|_| !on.contains_key(&id)) {
                        left_out.push(format!("{}: {why}", item.title));
                    } else if let Some(question) =
                        item.ask.as_ref().filter(|_| !self.on.contains_key(&id))
                    {
                        left_out.push(format!(
                            "{}: {question} `cc-multitool enable {id}` or the menu switches it on.",
                            item.title
                        ));
                    } else {
                        turn_on(&mut on, &items, &id, load);
                    }
                }
            }
        }
        Ok((on, config, left_out))
    }
}

/// Switches something on, with what it requires, and off what says the opposite. Returns what
/// was switched off by that.
pub fn turn_on(on: &mut Selection, items: &[Item], id: &str, load: Option<Load>) -> Vec<String> {
    let Some(item) = items.iter().find(|i| i.id == id) else {
        return Vec::new();
    };
    on.insert(id.to_string(), item.load.map(|own| load.unwrap_or(own)));
    let mut off = Vec::new();
    let against = |other: &Item| {
        item.conflicts.contains(&other.id) || other.conflicts.iter().any(|c| c == id)
    };
    for other in items.iter().filter(|o| o.id != id && against(o)) {
        if on.contains_key(&other.id) {
            turn_off(on, items, &other.id);
            off.push(other.title.clone());
        }
    }
    for needed in &item.requires {
        if !on.contains_key(needed) {
            off.extend(turn_on(on, items, needed, None));
        }
    }
    off
}

/// Switches something off, with what cannot be without it.
pub fn turn_off(on: &mut Selection, items: &[Item], id: &str) {
    if on.remove(id).is_none() {
        return;
    }
    for item in items.iter().filter(|i| i.requires.iter().any(|r| r == id)) {
        turn_off(on, items, &item.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, conflicts: &[&str], requires: &[&str]) -> Item {
        let mut item = items::plain(Kind::Tool, "x", id.into(), id, "", String::new());
        item.conflicts = conflicts.iter().map(|c| c.to_string()).collect();
        item.requires = requires.iter().map(|c| c.to_string()).collect();
        item
    }

    #[test]
    fn a_profile_does_not_answer_a_question() {
        let dir = crate::files::testing::Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        let text = "title = \"x\"\non = [\"output/short-replies\", \"command/helpers\"]\n";
        let profile = Profile::parse(text).unwrap();
        let account = |plan: &str| {
            let text = format!(r#"{{"oauthAccount": {{"organizationType": "{plan}"}}}}"#);
            files::write(&paths.claude_json, text.as_bytes()).unwrap();
            System::load(&paths).unwrap()
        };
        let (on, _, left_out) = account("claude_pro").with_profile(&profile).unwrap();
        assert!(on.contains_key("output/short-replies") && !on.contains_key("command/helpers"));
        assert!(left_out[0].contains("Are you sure?"), "{left_out:?}");
        assert!(left_out[0].contains("cc-multitool enable command/helpers"));
        // Said yes to before: it stays on.
        let mut system = account("claude_pro");
        system.on.insert("command/helpers".into(), None);
        let (on, _, left_out) = system.with_profile(&profile).unwrap();
        assert!(on.contains_key("command/helpers") && left_out.is_empty());
        // Nothing to ask on a big plan.
        let (on, _, left_out) = account("claude_max").with_profile(&profile).unwrap();
        assert!(on.contains_key("command/helpers") && left_out.is_empty());
    }

    #[test]
    fn no_profile_switches_on_several_agents() {
        for profile in crate::catalog::profiles() {
            let on = profile.selection().unwrap();
            assert!(
                on.iter().all(|(id, _)| id != "command/helpers"),
                "{} has it",
                profile.title
            );
        }
    }

    #[test]
    fn opposites_and_requirements_follow() {
        let mut ask = item("ask", &["go-on"], &[]);
        ask.load = Some(Load::Always);
        let items = [
            ask,
            item("go-on", &[], &[]),
            item("service", &[], &["program"]),
            item("program", &[], &[]),
        ];
        let mut on = Selection::new();
        assert!(turn_on(&mut on, &items, "go-on", None).is_empty());
        // Whichever of the two names the other.
        assert_eq!(
            turn_on(&mut on, &items, "ask", Some(Load::OnDemand)),
            ["go-on"]
        );
        assert_eq!(on["ask"], Some(Load::OnDemand));
        assert_eq!(turn_on(&mut on, &items, "go-on", None), ["ask"]);
        turn_on(&mut on, &items, "service", None);
        assert!(on.contains_key("program"));
        turn_off(&mut on, &items, "program");
        assert_eq!(on.keys().collect::<Vec<_>>(), ["go-on"]);
    }
}
