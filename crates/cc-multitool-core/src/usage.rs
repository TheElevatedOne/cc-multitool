//! How much of the account's limits is used: the 5-hour session, the week, and the limits a plan
//! has for single models.
//!
//! The numbers are shared by all sessions in `~/.cache/claude-statusline`, where CC Manager reads
//! them too. They come from the status line (Claude Code hands it the limits) and from the usage
//! endpoint of the account, which is asked in the background at most every two minutes.
//! `session_pct` and `week_pct` there hold `<percent> <read> <reset>` in Unix seconds.

use crate::{
    config::Config,
    files::{self, now},
    paths::Paths,
};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::{
    fs::{self, File},
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// Seconds between two questions to the endpoint, and after one that failed.
const ASK_EVERY: i64 = 120;
const ASK_AGAIN: i64 = 600;
/// Reset times this close together are of the same window.
const SAME_WINDOW: i64 = 90;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meter {
    pub percent: f64,
    pub resets_at: Option<i64>,
    pub read_at: i64,
}

impl Meter {
    /// The percentage that counts now, rounded down: a window that is over is empty.
    pub fn at(&self, now: i64) -> u32 {
        match self.resets_at {
            Some(reset) if reset <= now => 0,
            _ => self.percent.max(0.0) as u32,
        }
    }

    fn read(value: &Value) -> Option<Meter> {
        Some(Meter {
            percent: number(&value["percent"])?,
            resets_at: time(&value["resets_at"]),
            read_at: value["read_at"].as_i64().unwrap_or(0),
        })
    }

    fn json(&self) -> Value {
        json!({"percent": self.percent, "resets_at": self.resets_at, "read_at": self.read_at})
    }
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|t| t.parse().ok()))
}

/// Unix seconds from a number or from `2026-01-01T00:00:00Z`.
fn time(value: &Value) -> Option<i64> {
    if let Some(n) = value.as_f64() {
        return Some(n as i64);
    }
    let text = value.as_str()?;
    text.parse().ok().or_else(|| {
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|t| t.timestamp())
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub session: Option<Meter>,
    pub week: Option<Meter>,
    /// The limits of single models: `Fable` and its meter.
    pub models: Vec<(String, Meter)>,
}

fn dir(paths: &Paths) -> PathBuf {
    paths.cache.join("claude-statusline")
}

fn state_file(paths: &Paths) -> PathBuf {
    dir(paths).join("usage.json")
}

fn load_state(paths: &Paths) -> Value {
    files::read(&state_file(paths))
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn read_pct(paths: &Paths, name: &str) -> Option<Meter> {
    let text = files::read(&dir(paths).join(name))?;
    let mut parts = text.split_whitespace();
    Some(Meter {
        percent: parts.next()?.parse().ok()?,
        read_at: parts.next().and_then(|p| p.parse().ok()).unwrap_or(0),
        resets_at: parts.next().and_then(|p| p.parse().ok()),
    })
}

/// What is known, without asking anybody.
pub fn known(paths: &Paths) -> Usage {
    let state = load_state(paths);
    let newest = |key: &str, file: &str| {
        let (a, b) = (Meter::read(&state[key]), read_pct(paths, file));
        match (a, b) {
            (Some(a), Some(b)) => Some(if b.read_at > a.read_at { b } else { a }),
            (a, b) => a.or(b),
        }
    };
    Usage {
        session: newest("session", "session_pct"),
        week: newest("week", "week_pct"),
        models: state["scoped"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| Some((m["name"].as_str()?.to_string(), Meter::read(m)?)))
            .collect(),
    }
}

/// Whether a number may take the place of the stored one: a session that has been idle knows
/// only old ones.
fn newer(new: &Meter, old: Option<&Meter>) -> bool {
    let Some(old) = old else { return true };
    if let (Some(a), Some(b)) = (new.resets_at, old.resets_at) {
        if a > b + SAME_WINDOW {
            return true;
        }
        if a < b - SAME_WINDOW {
            return false;
        }
    }
    // Within a window usage only grows.
    new.percent >= old.percent
}

/// Changes the shared state under its lock.
fn change(paths: &Paths, edit: impl FnOnce(&mut Map<String, Value>) -> bool) -> Result<Value> {
    fs::create_dir_all(dir(paths))?;
    let lock = File::create(dir(paths).join("usage.lock"))?;
    lock.lock()?;
    let mut state = load_state(paths);
    let changed = state.as_object_mut().is_some_and(edit);
    if changed {
        files::write(&state_file(paths), state.to_string().as_bytes())?;
        for (key, name) in [("session", "session_pct"), ("week", "week_pct")] {
            if let Some(m) = Meter::read(&state[key]) {
                let reset = m.resets_at.map(|r| format!(" {r}")).unwrap_or_default();
                // Whole percent: scripts read this too.
                let line = format!("{} {}{reset}\n", (m.percent + 0.5) as i64, m.read_at);
                files::write(&dir(paths).join(name), line.as_bytes())?;
            }
        }
    }
    Ok(state)
}

/// Takes over the limits Claude Code hands to a status line.
pub fn take_from_statusline(paths: &Paths, limits: &Value) -> Result<()> {
    let mut meters = Vec::new();
    for (key, from) in [("session", "five_hour"), ("week", "seven_day")] {
        if let Some(percent) = number(&limits[from]["used_percentage"]) {
            meters.push((
                key,
                Meter {
                    percent,
                    resets_at: time(&limits[from]["resets_at"]),
                    read_at: now(),
                },
            ));
        }
    }
    if meters.is_empty() {
        return Ok(());
    }
    change(paths, |state| {
        let mut changed = false;
        for (key, new) in meters {
            let old = state.get(key).and_then(Meter::read);
            if !newer(&new, old.as_ref()) {
                continue;
            }
            let same = old.is_some_and(|o| {
                o.percent == new.percent && o.resets_at == new.resets_at && now() - o.read_at <= 60
            });
            if !same {
                state.insert(key.into(), new.json());
                changed = true;
            }
        }
        changed
    })?;
    Ok(())
}

/// Reads what the endpoint answered: a list `limits` with the scope of each, and one key per limit
/// from before there was the list.
fn answered(body: &Value) -> Result<Map<String, Value>> {
    let mut out = Map::new();
    let mut models: Vec<Value> = Vec::new();
    for limit in body["limits"].as_array().into_iter().flatten() {
        let Some(percent) = number(&limit["percent"]).or_else(|| number(&limit["percent_precise"]))
        else {
            continue;
        };
        let meter = Meter {
            percent,
            resets_at: time(&limit["resets_at"]),
            read_at: now(),
        };
        match limit["kind"].as_str() {
            Some("session") => {
                out.insert("session".into(), meter.json());
            }
            Some("weekly_all") => {
                out.insert("week".into(), meter.json());
            }
            Some("weekly_scoped") => {
                let name = limit["scope"]["model"]["display_name"]
                    .as_str()
                    .or_else(|| limit["scope_key"].as_str());
                if let Some(name) = name {
                    let mut value = meter.json();
                    value["name"] = json!(name);
                    models.push(value);
                }
            }
            _ => {}
        }
    }
    for (key, from) in [("session", "five_hour"), ("week", "seven_day")] {
        if let Some(percent) = number(&body[from]["utilization"])
            && !out.contains_key(key)
        {
            let meter = Meter {
                percent,
                resets_at: time(&body[from]["resets_at"]),
                read_at: now(),
            };
            out.insert(key.into(), meter.json());
        }
    }
    if out.is_empty() {
        bail!("no limits in the answer");
    }
    out.insert("scoped".into(), Value::Array(models));
    Ok(out)
}

/// The token Claude Code keeps for the account. It is only read, never renewed.
fn token(paths: &Paths) -> Result<String> {
    let text = match files::read(&paths.claude.join(".credentials.json")) {
        Some(text) => text,
        None => keychain().context("no login of Claude Code was found")?,
    };
    let login: Value = serde_json::from_str(&text)?;
    let oauth = &login["claudeAiOauth"];
    if oauth["expiresAt"]
        .as_i64()
        .is_some_and(|ms| ms / 1000 <= now())
    {
        bail!("the login has expired; Claude Code renews it the next time it runs");
    }
    oauth["accessToken"]
        .as_str()
        .map(str::to_string)
        .context("the login has no token")
}

/// On macOS the login is in the Keychain.
fn keychain() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            "Claude Code-credentials",
            "-w",
        ])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn due(state: &Value) -> bool {
    let wait = if state["error"].is_string() {
        ASK_AGAIN
    } else {
        ASK_EVERY
    };
    let at = |key: &str| now() - state[key].as_i64().unwrap_or(0);
    at("fetched_at") > ASK_EVERY && at("attempted_at") > wait
}

/// Asks the endpoint when it is time, and stores the answer.
pub fn ask(paths: &Paths) -> Result<()> {
    fs::create_dir_all(dir(paths))?;
    let lock = File::create(dir(paths).join("fetch.lock"))?;
    // Somebody else is asking.
    if lock.try_lock().is_err() || !due(&load_state(paths)) {
        return Ok(());
    }
    let answer = (|| {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        let body = agent
            .get(USAGE_URL)
            .header("Authorization", &format!("Bearer {}", token(paths)?))
            .header("anthropic-beta", "oauth-2025-04-20")
            .header("User-Agent", "cc-multitool")
            .call()?
            .body_mut()
            .read_to_string()?;
        answered(&serde_json::from_str(&body)?)
    })();
    change(paths, |state| {
        state.insert("attempted_at".into(), json!(now()));
        match answer {
            Ok(new) => {
                state.extend(new);
                state.insert("error".into(), Value::Null);
                state.insert("fetched_at".into(), json!(now()));
            }
            Err(e) => {
                let text: String = format!("{e:#}").chars().take(200).collect();
                state.insert("error".into(), json!(text));
            }
        }
        true
    })?;
    Ok(())
}

/// Starts the program again to ask the endpoint, when it is time: nobody waits for the network.
pub fn ask_in_background(paths: &Paths, config: &Config) {
    if !config.usage.ask_endpoint || !due(&load_state(paths)) {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut command = Command::new(program);
    command
        .args(["usage", "--ask"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    let _ = command.spawn();
}

/// Lets a process live on when Claude Code ends the one that started it.
#[cfg(unix)]
pub fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(windows)]
pub fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x8;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

/// `18:05`, or `Sat 08:00` when it is not today.
pub fn clock(at: i64) -> String {
    use chrono::TimeZone;
    let Some(time) = chrono::Local.timestamp_opt(at, 0).single() else {
        return "an unknown time".into();
    };
    if time.date_naive() == chrono::Local::now().date_naive() {
        time.format("%H:%M").to_string()
    } else {
        time.format("%a %H:%M").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;

    fn paths(dir: &Dir) -> Paths {
        Paths::of(dir.0.clone(), None)
    }

    #[test]
    fn the_files_of_the_status_line_script_are_read_and_written() {
        let dir = Dir::new();
        let paths = Paths {
            cache: dir.0.join("cache"),
            ..paths(&dir)
        };
        assert_eq!(known(&paths), Usage::default());
        let reset = now() + 3600;
        take_from_statusline(
            &paths,
            &json!({"five_hour": {"used_percentage": 41.6, "resets_at": reset},
                    "seven_day": {"used_percentage": 12, "resets_at": reset + 86400}}),
        )
        .unwrap();
        let text = files::read(&dir.0.join("cache/claude-statusline/session_pct")).unwrap();
        assert!(text.starts_with("42 ") && text.ends_with(&format!(" {reset}\n")));
        let usage = known(&paths);
        assert_eq!(usage.session.unwrap().at(now()), 41);
        assert_eq!(usage.session.unwrap().at(reset), 0);
        assert_eq!(usage.week.unwrap().percent, 12.0);
        // Old numbers of an idle session do not count, a new window does.
        let say = |percent: f64, reset: i64| {
            take_from_statusline(
                &paths,
                &json!({"five_hour": {"used_percentage": percent, "resets_at": reset}}),
            )
            .unwrap();
            known(&paths).session.unwrap().percent
        };
        assert_eq!(say(30.0, reset), 41.6);
        assert_eq!(say(99.0, reset - 18000), 41.6);
        assert_eq!(say(2.0, reset + 18000), 2.0);
        // A script that wrote only its file.
        fs::write(
            dir.0.join("cache/claude-statusline/week_pct"),
            format!("77 {} {}", now() + 5, reset),
        )
        .unwrap();
        assert_eq!(known(&paths).week.unwrap().percent, 77.0);
    }

    #[test]
    fn both_shapes_of_the_answer_are_read() {
        let new = json!({"limits": [
            {"kind": "session", "percent": 39, "resets_at": "2099-12-23T12:00:00+00:00"},
            {"kind": "weekly_all", "percent": 32, "resets_at": 4102444800i64},
            {"kind": "weekly_scoped", "percent": 63, "resets_at": null,
             "scope": {"model": {"display_name": "Fable"}}, "scope_key": "fable"}],
            "five_hour": {"utilization": 1.0}});
        let got = answered(&new).unwrap();
        assert_eq!(got["session"]["percent"], 39.0);
        assert_eq!(got["week"]["resets_at"], 4102444800i64);
        assert_eq!(got["scoped"][0]["name"], "Fable");
        let old = json!({"five_hour": {"utilization": 10.0, "resets_at": 1767225600},
            "seven_day": {"utilization": 20.0, "resets_at": null}});
        let got = answered(&old).unwrap();
        assert_eq!(got["session"]["percent"], 10.0);
        assert_eq!(got["week"]["percent"], 20.0);
        assert!(answered(&json!({"limits": []})).is_err());
    }

    #[test]
    fn the_endpoint_is_asked_now_and_then() {
        assert!(due(&json!({})));
        assert!(!due(&json!({"fetched_at": now(), "attempted_at": now()})));
        assert!(due(
            &json!({"fetched_at": now() - 121, "attempted_at": now() - 121})
        ));
        let failed = json!({"fetched_at": 0, "attempted_at": now() - 121, "error": "x"});
        assert!(!due(&failed));
    }
}
