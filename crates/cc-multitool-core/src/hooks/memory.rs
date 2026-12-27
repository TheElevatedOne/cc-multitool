//! Starts a session with what is written down in the project: `.claude/instructions.md` and
//! `.claude/memory.md`.

use super::{Answer, Call, Here};
use crate::files;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The directory of the project a session runs in. None when the session is somewhere else.
fn project(here: &Here, cwd: &Path) -> Option<PathBuf> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let (cwd, home) = (real(cwd), real(&here.paths.home));
    let area = here
        .config
        .details
        .get("projects_dir")
        .filter(|d| !d.trim().is_empty())
        .map(|d| real(&here.paths.expand(d)));
    if let Some(area) = &area
        && (!cwd.starts_with(area) || cwd == *area)
    {
        return None;
    }
    let holds = |names: &[&str]| {
        cwd.ancestors()
            .take_while(|d| Some(*d) != area.as_deref())
            .find(|d| names.iter().any(|n| d.join(n).exists()))
            .map(Path::to_path_buf)
    };
    let root = holds(&[".git"])
        .or_else(|| holds(&[".claude/memory.md", ".claude/instructions.md"]))
        .unwrap_or_else(|| cwd.clone());
    // The home directory and Claude Code's own are no projects.
    (!home.starts_with(&root) && !root.starts_with(real(&here.paths.claude))).then_some(root)
}

fn length(text: &str) -> usize {
    text.chars().count()
}

/// A text up to the last line that fits.
fn first_lines(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for line in text.split_inclusive('\n') {
        used += length(line);
        if used > max {
            break;
        }
        out.push_str(line);
    }
    out
}

fn cut(line: &str, max: usize) -> String {
    crate::prefs::shortened(line.trim_end(), max)
}

/// The points of a section, each with the lines that belong to it.
fn points(section: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in section.lines() {
        if line.starts_with(' ') && !out.is_empty() {
            let last = out.last_mut().expect("checked");
            last.push('\n');
            last.push_str(line);
        } else if !line.trim().is_empty() {
            out.push(line.to_string());
        }
    }
    out
}

/// The day a point names, `2026-12-27`.
fn day(point: &str) -> &str {
    point
        .split(|c: char| !c.is_ascii_digit() && c != '-')
        .find(|w| w.len() == 10 && w.as_bytes()[4] == b'-' && w.as_bytes()[7] == b'-')
        .unwrap_or("")
}

/// A memory that is too long: what is open comes first, then the other sections, then what was
/// done last.
fn shorten(text: &str, max: usize) -> String {
    let mut sections: Vec<(String, String)> = vec![(String::new(), String::new())];
    for line in text.lines() {
        match line.strip_prefix("## ") {
            Some(title) => sections.push((title.trim().to_string(), String::new())),
            None => {
                let last = sections.last_mut().expect("never empty");
                last.1.push_str(line);
                last.1.push('\n');
            }
        }
    }
    let is = |title: &str, names: &[&str]| {
        let title = title.to_lowercase();
        names.iter().any(|n| title.starts_with(n))
    };
    let (mut open, mut rest, mut done) = (Vec::new(), Vec::new(), Vec::new());
    for (title, body) in &sections {
        if is(title, &["planned", "todo", "to do", "next", "open"]) {
            let left = points(body)
                .into_iter()
                .filter(|p| !p.trim_start().to_lowercase().starts_with("- [x]"));
            open.push((title, left.collect::<Vec<_>>()));
        } else if is(title, &["done", "history", "changelog"]) {
            let mut all = points(body);
            // The newest first; without days, the last one written.
            all.reverse();
            all.sort_by(|a, b| day(b).cmp(day(a)));
            done.push((title, all));
        } else {
            rest.push((title, points(body)));
        }
    }
    let mut out = String::new();
    // The share each kind may fill, and the length of one point.
    for (group, until, longest) in [(open, 55, 600), (rest, 85, 300), (done, 100, 200)] {
        let end = max * until / 100;
        for (title, points) in group {
            let mut part = String::new();
            if !title.is_empty() {
                part = format!("\n## {title}\n");
            }
            let head = part.len();
            for point in points {
                let line = cut(&point, longest);
                if length(&out) + length(&part) + length(&line) + 1 > end {
                    break;
                }
                part.push_str(&line);
                part.push('\n');
            }
            if part.len() > head {
                out.push_str(&part);
            }
        }
    }
    out.trim().to_string()
}

pub fn run(here: &Here, call: &Call, part: &str) -> Result<Answer> {
    let Some(root) = project(here, &call.cwd) else {
        return Ok(Answer::Nothing);
    };
    let file = |name: &str| root.join(".claude").join(name);
    let read = |name: &str| files::read(&file(name)).filter(|t| !t.trim().is_empty());
    let max = here
        .config
        .memory
        .max_chars
        .clamp(1_000, super::rules::MOST);
    if part == "instructions" {
        let Some(text) = read("instructions.md") else {
            return Ok(Answer::Nothing);
        };
        let path = here.paths.tilde(&file("instructions.md"));
        let intro = format!("Standing instructions for this project ({path}). Follow them:");
        let room = max.saturating_sub(length(&intro) + 200);
        if length(&text) <= room {
            return Ok(Answer::Context(format!("{intro}\n\n{}", text.trim())));
        }
        let first = first_lines(&text, room);
        let next = first.lines().count() + 1;
        return Ok(Answer::Context(format!(
            "{intro}\n\n{}\n\nThe file goes on. Read it from line {next} before you start.",
            first.trim()
        )));
    }
    let path = here.paths.tilde(&file("memory.md"));
    let Some(text) = read("memory.md") else {
        let wanted = here.config.details.contains_key("projects_dir");
        return Ok(if wanted {
            Answer::Context(format!(
                "Project memory: this project has none yet. It belongs in {path}."
            ))
        } else {
            Answer::Nothing
        });
    };
    let intro = format!("Project memory ({path}): what is planned, done and known.");
    let room = max.saturating_sub(length(&intro) + 250);
    if length(&text) <= room {
        return Ok(Answer::Context(format!("{intro}\n\n{}", text.trim())));
    }
    Ok(Answer::Context(format!(
        "{intro} Shortened from {} characters: open points first, long ones cut at \"…\", of what is done only the latest. Search the file when you need more.\n\n{}",
        length(&text),
        shorten(&text, room)
    )))
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};
    use serde_json::json;

    fn start(home: &Home, dir: &str, part: &str) -> Option<String> {
        let cwd = home.paths.home.join(dir);
        std::fs::create_dir_all(&cwd).unwrap();
        match home.call_with(
            "project-memory",
            &[part],
            json!({"hook_event_name": "SessionStart", "cwd": cwd}),
        ) {
            Answer::Context(text) => Some(text),
            _ => None,
        }
    }

    #[test]
    fn a_session_starts_with_the_memory_of_its_project() {
        let mut home = Home::new();
        home.write("work/a/.git/HEAD", "x");
        home.write("work/a/.claude/instructions.md", "- never\n");
        home.write("work/a/.claude/memory.md", "## Planned\n- [ ] this\n");
        // From a directory below it too.
        assert!(
            start(&home, "work/a/src", "instructions")
                .unwrap()
                .ends_with("- never")
        );
        assert!(
            start(&home, "work/a", "memory")
                .unwrap()
                .contains("- [ ] this")
        );
        // A project without one, before and after the projects have a place.
        home.write("work/b/.git/HEAD", "x");
        assert_eq!(start(&home, "work/b", "memory"), None);
        home.config
            .details
            .insert("projects_dir".into(), "~/work".into());
        assert!(
            start(&home, "work/b", "memory")
                .unwrap()
                .contains("none yet")
        );
        assert_eq!(start(&home, "work/b", "instructions"), None);
        // Not in the projects, or no project at all.
        home.write("other/.claude/memory.md", "x");
        assert_eq!(start(&home, "other", "memory"), None);
        assert_eq!(start(&home, "work", "memory"), None);
        home.config.details.clear();
        assert!(start(&home, "other", "memory").is_some());
        home.write(".git/HEAD", "x");
        assert_eq!(start(&home, "downloads", "memory"), None);
        assert_eq!(start(&home, ".claude/skills", "memory"), None);
    }

    #[test]
    fn a_long_memory_keeps_what_is_open_and_what_is_new() {
        let home = Home::new();
        let mut text = String::from(
            "# P\nA project.\n\n## Planned\n\n- [x] 2026-01-01 old plan\n- [ ] 2026-12-01 the open point\n  with a second line\n\n## Done\n",
        );
        for n in 10..28 {
            text.push_str(&format!("- [x] 2026-12-{n} step {n} {}\n", "y".repeat(900)));
        }
        text.push_str("\n## Notes\n- the note\n");
        home.write("a/.git/HEAD", "x");
        home.write("a/.claude/memory.md", &text);
        let mut home = home;
        home.config.memory.max_chars = 3_000;
        let got = start(&home, "a", "memory").unwrap();
        assert!(length(&got) <= 3_000, "{}", length(&got));
        assert!(got.contains("the open point\n  with a second line"));
        assert!(!got.contains("old plan"));
        assert!(got.contains("- the note") && got.contains("step 27") && !got.contains("step 10"));
        assert!(got.find("step 27") < got.find("step 26"));
    }

    #[test]
    fn long_instructions_say_where_they_go_on() {
        let mut home = Home::new();
        home.config.memory.max_chars = 1_000;
        home.write("a/.git/HEAD", "x");
        home.write(
            "a/.claude/instructions.md",
            &"- one rule of many\n".repeat(200),
        );
        let got = start(&home, "a", "instructions").unwrap();
        let lines = got.matches("- one rule").count();
        assert!(got.contains(&format!("from line {}", lines + 1)) && length(&got) <= 1_000);
    }
}
