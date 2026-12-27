//! A profile: a list of what is on, with details and numbers. Some are part of the program;
//! "Save configuration" writes one, and `install --config FILE` reads it.

use crate::{config::Config, prefs::Load, system::Selection};
use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub title: String,
    pub summary: String,
    pub order: i32,
    /// `output/short-replies`, `languages/rust:on-demand`, `hook/usage-week`, ...
    pub on: Vec<String>,
    /// The parts of the configuration it sets, as in config.toml.
    pub config: Option<toml::Table>,
}

impl Profile {
    pub fn parse(text: &str) -> Result<Profile> {
        let profile: Profile = toml::from_str(text).context("the profile is not valid")?;
        profile.selection()?;
        profile.configured(&Config::default())?;
        Ok(profile)
    }

    /// What it switches on. `None` for a preference that is loaded the way its file says.
    pub fn selection(&self) -> Result<Vec<(String, Option<Load>)>> {
        self.on
            .iter()
            .map(|entry| match entry.rsplit_once(':') {
                None => Ok((entry.clone(), None)),
                Some((id, "always")) => Ok((id.to_string(), Some(Load::Always))),
                Some((id, "on-demand")) => Ok((id.to_string(), Some(Load::OnDemand))),
                Some((_, other)) => bail!("`{other}` in `{entry}` is neither always nor on-demand"),
            })
            .collect()
    }

    /// The configuration with the values of the profile in it.
    pub fn configured(&self, config: &Config) -> Result<Config> {
        let Some(mine) = &self.config else {
            return Ok(config.clone());
        };
        let mut all = toml::Table::try_from(config)?;
        for (section, values) in mine {
            match (all.get_mut(section), values) {
                (Some(toml::Value::Table(old)), toml::Value::Table(new)) => {
                    old.extend(new.clone());
                }
                _ => bail!("[config.{section}] is no part of the configuration"),
            }
        }
        all.try_into().context("the values of the profile")
    }
}

/// The text of a profile for what is chosen now.
pub fn written(selection: &Selection, config: &Config) -> Result<String> {
    let mut out = String::from(
        "# Made by cc-multitool. Install it with: cc-multitool install --config FILE --yes\ntitle = \"Saved\"\n\non = [\n",
    );
    for (id, load) in selection {
        let load = match load {
            None => "",
            Some(Load::Always) => ":always",
            Some(Load::OnDemand) => ":on-demand",
        };
        out.push_str(&format!(
            "  {},\n",
            toml::Value::from(format!("{id}{load}"))
        ));
    }
    out.push_str("]\n");
    let differs = crate::config::updated("", config)?;
    for line in differs.lines() {
        match line.strip_prefix('[') {
            Some(section) => out.push_str(&format!("\n[config.{section}\n")),
            None if line.is_empty() => {}
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_comes_back_as_it_was_written() {
        let selection: Selection = [
            ("hook/usage-week".to_string(), None),
            ("languages/rust".to_string(), Some(Load::OnDemand)),
            ("output/short".to_string(), Some(Load::Always)),
        ]
        .into();
        let mut config = Config::default();
        config.usage.week_stop = 60;
        config
            .details
            .insert("projects_dir".into(), "~/my \"projects\"".into());
        let profile = Profile::parse(&written(&selection, &config).unwrap()).unwrap();
        let back: Selection = profile.selection().unwrap().into_iter().collect();
        assert_eq!(back, selection);
        assert_eq!(profile.configured(&Config::default()).unwrap(), config);
    }

    #[test]
    fn mistakes_are_named() {
        assert!(Profile::parse("on = [\"a/b:sometimes\"]").is_err());
        assert!(Profile::parse("onn = []").is_err());
        assert!(Profile::parse("[config.nothing]\na = 1").is_err());
        assert!(Profile::parse("[config.usage]\nweek_stop = \"much\"").is_err());
    }
}
