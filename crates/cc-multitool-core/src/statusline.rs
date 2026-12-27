//! The status line:
//! `Session: ████░░░░░░ 41% (Reset: 6:05 PM) | Week: ... | Fable: ... | Opus 5.6 High | Tokens Used: 1.2M`

use crate::{
    config::Config,
    files::{self, now},
    paths::Paths,
    usage::{self, Meter},
};
use chrono::TimeZone;
use serde_json::{Map, Value, json};
use std::{
    collections::VecDeque,
    fs::File,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::Path,
    time::{Duration, Instant},
};

/// So long a drawing may read transcripts; the rest is read the next time.
const TOKEN_TIME: Duration = Duration::from_millis(700);
/// One message is written as several lines with the same id: so many ids are remembered.
const RECENT: usize = 64;

fn bar(percent: u32) -> String {
    let filled = (percent as usize + 5).div_euclid(10).min(10);
    format!("{}{}", "█".repeat(filled), "░".repeat(10 - filled))
}

fn clock(at: i64, format: &str) -> String {
    chrono::Local
        .timestamp_opt(at, 0)
        .single()
        .map(|t| t.format(format).to_string())
        .unwrap_or_default()
}

fn meter(label: &str, meter: Option<&Meter>, format: &str, show_reset: bool) -> String {
    let Some(meter) = meter else {
        return format!("{label}: n/a");
    };
    // That window is over, and nothing is known of the new one yet.
    if meter.resets_at.is_some_and(|r| r <= now()) {
        return format!("{label}: {} 0%", bar(0));
    }
    let percent = (meter.percent + 0.5) as u32;
    let reset = match meter.resets_at {
        Some(reset) if show_reset => format!(" (Reset: {})", clock(reset, format)),
        _ => String::new(),
    };
    format!("{label}: {} {percent}%{reset}", bar(percent))
}

/// `1234567` → `1.2M`.
pub fn human(n: u64) -> String {
    let text = match n {
        1_000_000.. => format!("{:.1}M", n as f64 / 1e6),
        1000.. => format!("{:.1}k", n as f64 / 1e3),
        _ => return n.to_string(),
    };
    text.replace(".0", "")
}

/// Adds up a transcript from where it was left. False when the time ran out.
fn count(path: &Path, entry: &mut Value, until: Instant) -> std::io::Result<bool> {
    let mut recent: VecDeque<(String, u64)> = entry["recent"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| Some((r[0].as_str()?.to_string(), r[1].as_u64()?)))
        .collect();
    let mut total = entry["total"].as_u64().unwrap_or(0);
    let mut at = entry["offset"].as_u64().unwrap_or(0);
    let mut file = BufReader::new(File::open(path)?);
    file.seek(SeekFrom::Start(at))?;
    let mut line = Vec::new();
    let mut done = true;
    for n in 0usize.. {
        line.clear();
        file.read_until(b'\n', &mut line)?;
        // Nothing more, or a line that is still being written.
        if line.last() != Some(&b'\n') {
            break;
        }
        at += line.len() as u64;
        let text = String::from_utf8_lossy(&line);
        if text.contains("\"usage\"")
            && let Ok(value) = serde_json::from_str::<Value>(&text)
            && value["type"] == "assistant"
        {
            let usage = &value["message"]["usage"];
            let cost: u64 = [
                "input_tokens",
                "output_tokens",
                "cache_creation_input_tokens",
            ]
            .iter()
            .filter_map(|k| usage[*k].as_u64())
            .sum();
            let id = value["message"]["id"]
                .as_str()
                .map_or_else(|| format!("@{at}"), str::to_string);
            // The same message again: only what it has grown by.
            let before = recent
                .iter()
                .position(|(i, _)| *i == id)
                .and_then(|i| recent.remove(i))
                .map_or(0, |(_, cost)| cost);
            total += cost.saturating_sub(before);
            recent.push_back((id, cost.max(before)));
            if recent.len() > RECENT {
                recent.pop_front();
            }
        }
        if n % 128 == 127 && Instant::now() > until {
            done = false;
            break;
        }
    }
    *entry = json!({"total": total, "offset": at, "recent": recent});
    Ok(done)
}

/// The tokens of all transcripts of a project, and whether all of them were read.
fn project_tokens(paths: &Paths, project: &Path) -> (u64, bool) {
    let name = project.file_name().unwrap_or_default().to_string_lossy();
    let cache = paths
        .cache
        .join("cc-multitool")
        .join(format!("{name}.json"));
    let known: Map<String, Value> = files::read(&cache)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let until = Instant::now() + TOKEN_TIME;
    let (mut seen, mut total, mut complete, mut dirty) = (Map::new(), 0, true, false);
    for file in files::walk(project) {
        if file.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let Ok(size) = file.metadata().map(|m| m.len()) else {
            continue;
        };
        let key = file.to_string_lossy().into_owned();
        let mut entry = known.get(&key).cloned().unwrap_or_else(|| json!({}));
        let offset = entry["offset"].as_u64().unwrap_or(0);
        if size < offset {
            // Written anew: counted anew.
            entry = json!({});
        }
        if size != offset {
            complete &= Instant::now() < until && count(&file, &mut entry, until).unwrap_or(true);
            dirty = true;
        }
        total += entry["total"].as_u64().unwrap_or(0);
        seen.insert(key, entry);
    }
    if dirty || seen.len() != known.len() {
        let _ = files::write(&cache, Value::Object(seen).to_string().as_bytes());
    }
    (total, complete)
}

/// The branch a directory is on, read from `.git` without starting git.
fn branch(dir: &Path) -> Option<String> {
    let git = dir
        .ancestors()
        .map(|d| d.join(".git"))
        .find(|g| g.exists())?;
    let git = match files::read(&git) {
        // A worktree: the file names the directory.
        Some(text) => dir.join(text.strip_prefix("gitdir:")?.trim()),
        None => git,
    };
    let head = files::read(&git.join("HEAD"))?;
    Some(match head.trim().strip_prefix("ref: refs/heads/") {
        Some(name) => name.to_string(),
        None => head.chars().take(7).collect(),
    })
}

/// Draws the line for what Claude Code says on stdin.
pub fn draw(paths: &Paths, config: &Config, data: &Value) -> String {
    let _ = usage::take_from_statusline(paths, &data["rate_limits"]);
    let known = usage::known(paths);
    let model = &data["model"];
    let text = |value: &Value| value.as_str().unwrap_or("").to_string();
    let (shown, id) = (text(&model["display_name"]), text(&model["id"]));
    let mut out = Vec::new();
    for part in &config.statusline.parts {
        match part.as_str() {
            "session" => out.push(meter("Session", known.session.as_ref(), "%-I:%M %p", true)),
            "week" => out.push(meter("Week", known.week.as_ref(), "%a %-I:%M %p", true)),
            "models" => {
                let names = format!("{shown} {id}").to_lowercase();
                for (name, limit) in &known.models {
                    if !names.contains(&name.to_lowercase()) {
                        continue;
                    }
                    let week = known.week.and_then(|w| w.resets_at).unwrap_or(0);
                    let same = (limit.resets_at.unwrap_or(0) - week).abs() <= 90;
                    out.push(meter(name, Some(limit), "%a %-I:%M %p", !same));
                }
            }
            "model" => {
                let name = [&shown, &id]
                    .into_iter()
                    .find(|n| !n.is_empty())
                    .map_or("?", |n| n);
                let effort = crate::prefs::readable(data["effort"]["level"].as_str().unwrap_or(""));
                out.push(format!("{name} {effort}").trim_end().to_string());
            }
            "tokens" => {
                if let Some(dir) = data["transcript_path"]
                    .as_str()
                    .and_then(|t| Path::new(t).parent())
                    .filter(|d| d.is_dir())
                {
                    let (total, complete) = project_tokens(paths, dir);
                    let more = if complete { "" } else { "+" };
                    out.push(format!("Tokens Used: {}{more}", human(total)));
                }
            }
            "context" => {
                if let Some(used) = data["context_window"]["used_percentage"].as_f64() {
                    out.push(format!("Context: {}%", used as u32));
                }
            }
            "branch" => {
                let dir = text(&data["workspace"]["current_dir"]);
                out.extend(branch(Path::new(&dir)).map(|b| format!("Branch: {b}")));
            }
            _ => {}
        }
    }
    out.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;

    #[test]
    fn numbers_are_short() {
        let shown: Vec<String> = [999, 1000, 1234, 45_000, 1_000_000, 2_340_000]
            .map(human)
            .to_vec();
        assert_eq!(shown, ["999", "1k", "1.2k", "45k", "1M", "2.3M"]);
        assert_eq!(bar(0), "░░░░░░░░░░");
        assert_eq!(bar(44), "████░░░░░░");
        assert_eq!(bar(100), "██████████");
    }

    #[test]
    fn the_line_shows_what_is_asked_for() {
        let dir = Dir::new();
        let paths = Paths {
            cache: dir.0.join("cache"),
            ..Paths::of(dir.0.clone(), None)
        };
        let project = dir.0.join("projects/-x");
        let line = |id: &str, tokens: u64| {
            format!(
                "{}\n",
                json!({"type": "assistant", "message": {"id": id, "usage":
                    {"input_tokens": tokens, "output_tokens": 1, "cache_read_input_tokens": 9999}}})
            )
        };
        let transcript = project.join("s.jsonl");
        // The same message twice, as Claude Code writes it, and half a line.
        let text = format!(
            "{}{}{}{{\"type\"",
            line("a", 10),
            line("a", 100),
            line("b", 899)
        );
        files::write(&transcript, text.as_bytes()).unwrap();
        let data = json!({
            "model": {"display_name": "Opus 5.6", "id": "claude-opus-5-6"},
            "effort": {"level": "high"},
            "transcript_path": transcript,
            "rate_limits": {"five_hour": {"used_percentage": 41.2, "resets_at": 1}}
        });
        let config = Config::default();
        let drawn = draw(&paths, &config, &data);
        assert_eq!(
            drawn,
            "Session: ░░░░░░░░░░ 0% | Week: n/a | Opus 5.6 High | Tokens Used: 1k"
        );
        // Only what is new is read the next time.
        let text = format!("{text}: \"x\"}}\n{}", line("c", 1000));
        files::write(&transcript, text.as_bytes()).unwrap();
        assert!(draw(&paths, &config, &data).ends_with("Tokens Used: 2k"));
        let mut config = config;
        config.statusline.parts = vec!["model".into(), "nothing".into()];
        assert_eq!(draw(&paths, &config, &json!({})), "?");
    }
}
