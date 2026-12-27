//! `~/.config/cc-multitool/config.toml`: your details and the numbers the hooks work with.
//! What is switched on is not in here: that is read from CLAUDE.md and settings.json.

use crate::{details::Details, files, paths::Paths};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub details: Details,
    pub usage: Usage,
    pub reminder: Reminder,
    pub memory: Memory,
    pub cleanup: Cleanup,
    pub statusline: StatusLine,
    pub mcp: Mcp,
}

/// The limits of the usage guards, in percent.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Usage {
    /// From here on the week is over for Claude.
    pub week_stop: u32,
    /// ... unless the week ends within this many hours anyway.
    pub week_grace_hours: u32,
    /// From here on a session is told to write its notes and to stop until the reset.
    pub session_pause: u32,
    /// From here on its tools are refused, apart from those the notes need.
    pub session_refuse: u32,
    /// Project directories without limits.
    pub exempt: Vec<String>,
    /// Ask Claude's usage endpoint in the background; only it knows the limits of single models.
    pub ask_endpoint: bool,
}

impl Default for Usage {
    fn default() -> Self {
        Usage {
            week_stop: 75,
            week_grace_hours: 24,
            session_pause: 95,
            session_refuse: 99,
            exempt: Vec::new(),
            ask_endpoint: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Reminder {
    /// The files marked `repeat` are sent again each time the context has grown by this.
    pub every_tokens: u64,
}

impl Default for Reminder {
    fn default() -> Self {
        Reminder {
            every_tokens: 50_000,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Memory {
    /// Characters of a project's memory a session starts with. Claude Code shows a preview of
    /// 2,000 characters instead when a hook says more than 10,000.
    pub max_chars: usize,
}

impl Default for Memory {
    fn default() -> Self {
        Memory { max_chars: 9_500 }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Cleanup {
    /// Files in Claude's temporary directories larger than this ...
    pub min_mb: u64,
    /// ... and not touched for this long are deleted, once a day.
    pub min_hours: u64,
}

impl Default for Cleanup {
    fn default() -> Self {
        Cleanup {
            min_mb: 10,
            min_hours: 24,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct StatusLine {
    /// What it shows, in this order: session, week, models, model, tokens, context, branch.
    pub parts: Vec<String>,
}

impl Default for StatusLine {
    fn default() -> Self {
        StatusLine {
            parts: ["session", "week", "models", "model", "tokens"]
                .map(String::from)
                .to_vec(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Mcp {
    /// The list of MCP servers that is kept in step with Claude Code's own.
    pub file: String,
}

impl Default for Mcp {
    fn default() -> Self {
        Mcp {
            file: "~/.claude/mcp-servers/mcp-server.json".into(),
        }
    }
}

impl Config {
    /// The configuration, or the defaults when there is none. A broken file is an error: silently
    /// going back to other limits would be worse.
    pub fn load(paths: &Paths) -> Result<Config> {
        let path = paths.config_toml();
        match files::read(&path) {
            Some(text) => {
                toml::from_str(&text).with_context(|| format!("{} is not valid", path.display()))
            }
            None => Ok(Config::default()),
        }
    }

    /// For the hooks: they go on with the defaults, a broken file must not stop a session.
    pub fn load_or_default(paths: &Paths) -> Config {
        Config::load(paths).unwrap_or_default()
    }

    pub fn exempt(&self, paths: &Paths, project: &std::path::Path) -> bool {
        self.usage
            .exempt
            .iter()
            .any(|dir| paths.expand(dir) == project)
    }

    pub fn mcp_file(&self, paths: &Paths) -> PathBuf {
        paths.expand(&self.mcp.file)
    }
}

/// The text of the file with the values of `new` in it: comments and unknown keys of the user stay, and
/// a value that is the default is written only when the file has it already.
pub fn updated(text: &str, new: &Config) -> Result<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().context("the configuration is not valid")?;
    let as_table = |config: &Config| -> Result<toml_edit::DocumentMut> {
        Ok(toml::to_string(config)?.parse()?)
    };
    let (new, default) = (as_table(new)?, as_table(&Config::default())?);
    for (section, values) in new.iter() {
        let Some(values) = values.as_table() else {
            continue;
        };
        for (key, value) in values.iter() {
            let there = doc.get(section).and_then(|s| s.get(key));
            let same = |other: Option<&toml_edit::Item>| {
                other.is_some_and(|o| o.to_string().trim() == value.to_string().trim())
            };
            if same(there)
                || (there.is_none() && same(default.get(section).and_then(|s| s.get(key))))
            {
                continue;
            }
            let table = doc
                .entry(section)
                .or_insert_with(toml_edit::table)
                .as_table_mut()
                .context("a section of the configuration is not a table")?;
            match table.get_mut(key).and_then(|i| i.as_value_mut()) {
                // Keeps a comment behind the value.
                Some(old) => {
                    let decor = old.decor().clone();
                    if let Some(value) = value.as_value() {
                        *old = value.clone();
                        *old.decor_mut() = decor;
                    }
                }
                None => {
                    table.insert(key, value.clone());
                }
            }
        }
        // A detail that was emptied is taken out.
        if section == "details"
            && let Some(table) = doc.get_mut(section).and_then(|s| s.as_table_mut())
        {
            let gone: Vec<String> = table
                .iter()
                .map(|(k, _)| k.to_string())
                .filter(|k| !values.contains_key(k))
                .collect();
            for key in gone {
                table.remove(&key);
            }
        }
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_differs_is_written_and_comments_stay() {
        assert_eq!(updated("", &Config::default()).unwrap(), "");
        let text = "# mine\n[usage]\nweek_stop = 80 # a bit more\nother = 1\n";
        let mut config: Config = toml::from_str(text).unwrap();
        assert_eq!(config.usage.week_stop, 80);
        assert_eq!(config.usage.session_pause, 95);
        config.usage.week_stop = 90;
        config.usage.exempt = vec!["~/x".into()];
        config
            .details
            .insert("projects_dir".into(), "~/projects".into());
        let new = updated(text, &config).unwrap();
        assert!(new.starts_with("# mine\n[usage]\nweek_stop = 90 # a bit more\nother = 1\n"));
        assert!(new.contains("exempt = [\"~/x\"]"));
        assert!(new.contains("[details]\nprojects_dir = \"~/projects\""));
        assert!(!new.contains("session_pause"));
        let back: Config = toml::from_str(&new).unwrap();
        assert_eq!(back, config);
        config.details.clear();
        assert!(!updated(&new, &config).unwrap().contains("projects_dir"));
    }

    #[test]
    fn a_broken_file_is_an_error_but_not_for_hooks() {
        let dir = files::testing::Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        assert_eq!(Config::load(&paths).unwrap(), Config::default());
        files::write(&paths.config_toml(), b"usage = 3").unwrap();
        assert!(Config::load(&paths).is_err());
        assert_eq!(Config::load_or_default(&paths), Config::default());
    }
}
