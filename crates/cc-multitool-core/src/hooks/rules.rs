//! The linked preferences: what is new in a resumed session, and the on-demand ones when they
//! are needed.

use super::{Answer, Call, Here};
use crate::{
    claudemd, files,
    prefs::{Load, Origin, Preference},
    shell,
};
use anyhow::Result;
use std::collections::BTreeMap;

/// Claude Code shows only a preview of a hook's text beyond 10,000 characters.
pub const MOST: usize = 9_500;

/// The preferences CLAUDE.md links, as they are on the disk.
pub fn linked(here: &Here) -> Vec<(Preference, Load)> {
    let text = files::read(&here.paths.claude_md()).unwrap_or_default();
    claudemd::links(&text)
        .into_iter()
        .filter_map(|(id, load)| {
            let file = here.paths.claude_d().join(format!("{id}.md"));
            Some((
                Preference::read(&id, &files::read(&file)?, Origin::Own),
                load,
            ))
        })
        .collect()
}

/// A text without its comments: Claude does not see them either.
fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("<!--") {
        let Some(end) = rest[at..].find("-->") else {
            break;
        };
        out.push_str(&rest[..at]);
        rest = rest[at + end + 3..].trim_start_matches('\n');
    }
    out.push_str(rest);
    out.trim().to_string()
}

pub fn refresh(here: &Here, call: &Call) -> Result<Answer> {
    let main = here.paths.claude_md();
    let mut texts: Vec<(String, String)> = Vec::new();
    if let Some(text) = files::read(&main) {
        texts.push((here.paths.tilde(&main), without_comments(&text)));
    }
    for (pref, load) in linked(here) {
        if load == Load::Always {
            let file = here.paths.claude_d().join(format!("{}.md", pref.id));
            texts.push((here.paths.tilde(&file), pref.body().trim().to_string()));
        }
    }
    let now: BTreeMap<String, String> = texts
        .iter()
        .map(|(path, text)| (path.clone(), files::hash(text.as_bytes())))
        .collect();
    let before = here.remember(&call.session, |m| m.rules.replace(now.clone()))?;
    // Claude Code has just read them itself.
    if !matches!(call.source.as_str(), "resume" | "compact") || texts.is_empty() {
        return Ok(Answer::Nothing);
    }
    let (intro, new, gone) = match before {
        None => (
            "The user's preferences as they are now. They replace every older copy in this conversation; follow them from here on.",
            texts,
            Vec::new(),
        ),
        Some(before) => {
            let gone: Vec<String> = before
                .keys()
                .filter(|path| !now.contains_key(*path))
                .cloned()
                .collect();
            let new: Vec<(String, String)> = texts
                .into_iter()
                .filter(|(path, _)| before.get(path) != now.get(path))
                .collect();
            if new.is_empty() && gone.is_empty() {
                return Ok(if call.source == "resume" {
                    Answer::Context(
                        "The user's preferences in CLAUDE.md have not changed since this session last ran, and they are still in force: follow them, also where this conversation did not."
                            .into(),
                    )
                } else {
                    Answer::Nothing
                });
            }
            (
                "The user has changed their preferences since this session last ran. What follows replaces the older copies in this conversation; follow it from here on.",
                new,
                gone,
            )
        }
    };
    let mut out = String::from(intro);
    if !gone.is_empty() {
        out.push_str(&format!(
            "\n\nSwitched off, no longer to be followed: {}",
            gone.join(", ")
        ));
    }
    let mut left = Vec::new();
    for (path, text) in new {
        let part = format!("\n\n=== {path} ===\n{text}");
        if out.chars().count() + part.chars().count() > MOST - 500 {
            left.push(path);
        } else {
            out.push_str(&part);
        }
    }
    if !left.is_empty() {
        out.push_str(&format!(
            "\n\nThere was no room for these; read them now: {}",
            left.join(", ")
        ));
    }
    Ok(Answer::Context(out))
}

/// Whether a pattern such as `*.{ts,tsx}` fits a text. `*` stops at `/`, `**` does not.
fn fits(pattern: &str, text: &str) -> bool {
    if let Some(open) = pattern.find('{')
        && let Some(close) = pattern[open..].find('}')
    {
        let (before, after) = (&pattern[..open], &pattern[open + close + 1..]);
        return pattern[open + 1..open + close]
            .split(',')
            .any(|choice| fits(&format!("{before}{}{after}", choice.trim()), text));
    }
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') if p.get(1) == Some(&'*') => {
                (0..=t.len()).any(|n| go(p[2..].strip_prefix(&['/']).unwrap_or(&p[2..]), &t[n..]))
            }
            Some('*') => (0..=t.len())
                .take_while(|n| *n == 0 || t[n - 1] != '/')
                .any(|n| go(&p[1..], &t[n..])),
            Some('?') => !t.is_empty() && t[0] != '/' && go(&p[1..], &t[1..]),
            Some(c) => t.first() == Some(c) && go(&p[1..], &t[1..]),
        }
    }
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    go(&p, &t)
}

/// Whether a pattern fits a path: its name, or its end when the pattern has a `/`.
pub fn fits_path(pattern: &str, path: &str) -> bool {
    let path = path.replace('\\', "/");
    if !pattern.contains('/') {
        return fits(pattern, path.rsplit('/').next().unwrap_or(&path));
    }
    let pattern = pattern.trim_start_matches('/');
    fits(pattern, path.trim_start_matches('/'))
        || path
            .match_indices('/')
            .any(|(at, _)| fits(pattern, &path[at + 1..]))
}

/// The programs a command line starts, without `sudo`, `env X=1`, `timeout 5` and the like.
fn programs(command: &[Vec<String>]) -> Vec<&str> {
    command
        .iter()
        .filter_map(|words| {
            words
                .iter()
                .map(String::as_str)
                .find(|w| {
                    let wrapper = matches!(
                        *w,
                        "sudo" | "env" | "time" | "nice" | "nohup" | "exec" | "command" | "timeout"
                    );
                    let assignment = w.split_once('=').is_some_and(|(name, _)| {
                        name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    });
                    let number = w.starts_with(|c: char| c.is_ascii_digit());
                    !wrapper && !assignment && !number && !w.starts_with('-')
                })
                .map(|w| w.rsplit(['/', '\\']).next().unwrap_or(w))
        })
        .collect()
}

/// Whether what the tool is about to touch is what a preference is for.
fn concerns(pref: &Preference, call: &Call) -> bool {
    let command = call.text("command");
    if command.is_empty() {
        let file = [call.text("file_path"), call.text("notebook_path")].concat();
        return !file.is_empty() && pref.paths.iter().any(|p| fits_path(p, &file));
    }
    let lines = shell::split(command);
    programs(&lines)
        .iter()
        .any(|program| pref.commands.iter().any(|c| fits(c, program)))
        || lines
            .iter()
            .flatten()
            .filter(|w| !w.starts_with('-') && !w.contains(char::is_whitespace))
            .any(|word| pref.paths.iter().any(|p| fits_path(p, word)))
}

pub fn on_demand(here: &Here, call: &Call) -> Result<Answer> {
    if call.event == "SessionStart" {
        // What it was given is no longer in its context.
        here.remember(&call.session, |m| m.given.clear())?;
        return Ok(Answer::Nothing);
    }
    let file = call.text("file_path").replace('\\', "/");
    let mut found = Vec::new();
    for (pref, load) in linked(here) {
        if load != Load::OnDemand {
            continue;
        }
        // Claude reads the file by itself: then it has it.
        if file.ends_with(&format!("claude.d/{}.md", pref.id)) {
            found.push((pref, false));
        } else if concerns(&pref, call) {
            found.push((pref, true));
        }
    }
    if found.is_empty() {
        return Ok(Answer::Nothing);
    }
    let who = call.agent.as_deref().unwrap_or("");
    let new: Vec<Preference> = here.remember(&call.session, |m| {
        found
            .into_iter()
            .filter_map(|(pref, hand_over)| {
                let first = m.given.insert(format!("{who}:{}", pref.id));
                (first && hand_over).then_some(pref)
            })
            .collect()
    })?;
    if new.is_empty() {
        return Ok(Answer::Nothing);
    }
    let mut out = String::from(
        "The user's preferences for this kind of work. Follow them from here on, also in this step:",
    );
    for pref in new {
        let part = format!("\n\n{}", pref.body().trim());
        if out.chars().count() + part.chars().count() > MOST {
            let path = here.paths.claude_d().join(format!("{}.md", pref.id));
            out.push_str(&format!("\n\nRead {} now.", here.paths.tilde(&path)));
        } else {
            out.push_str(&part);
        }
    }
    Ok(Answer::Context(out))
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};
    use serde_json::json;

    fn text(answer: Answer) -> String {
        match answer {
            Answer::Context(text) => text,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn patterns_fit_names_and_ends_of_paths() {
        for (pattern, path, fit) in [
            ("*.rs", "/x/src/main.rs", true),
            ("*.rs", "main.rs.bak", false),
            ("*.{ts,tsx}", "a/b.tsx", true),
            ("Cargo.toml", "/x/Cargo.toml", true),
            ("aur/**", "/home/me/x/aur/y-bin/PKGBUILD", true),
            ("aur/*/PKGBUILD", "x/aur/y/PKGBUILD", true),
            ("aur/*/PKGBUILD", "x/aur/y/z/PKGBUILD", false),
            (".github/workflows/*.yml", ".github/workflows/ci.yml", true),
            ("PKGBUILD", "MYPKGBUILD", false),
            ("?.c", "a.c", true),
        ] {
            assert_eq!(fits_path(pattern, path), fit, "{pattern} {path}");
        }
        assert!(fits_path("*.rs", "C:\\x\\main.rs"));
    }

    #[test]
    fn a_resumed_session_hears_what_has_changed() {
        let home = Home::new();
        let start = |source: &str| {
            home.call(
                "rules-refresh",
                json!({"hook_event_name": "SessionStart", "source": source}),
            )
        };
        assert_eq!(start("resume"), Answer::Nothing);
        home.write(".claude/claude.d/a.md", "---\ntitle: A\n---\n- rule a\n");
        home.write(".claude/claude.d/b.md", "- rule b\n");
        home.write(
            ".claude/CLAUDE.md",
            "<!-- note -->\nMine.\n@claude.d/a.md\n@claude.d/b.md\n",
        );
        // Never seen before: all of it.
        let all = home.call(
            "rules-refresh",
            json!({"hook_event_name": "SessionStart", "source": "resume", "session_id": "old"}),
        );
        let all = text(all);
        assert!(all.contains("rule a") && all.contains("rule b") && all.contains("Mine."));
        assert!(!all.contains("note") && !all.contains("title: A"));
        assert_eq!(start("startup"), Answer::Nothing);
        assert!(text(start("resume")).contains("have not changed"));
        assert_eq!(start("compact"), Answer::Nothing);
        home.write(".claude/claude.d/a.md", "- rule a, new\n");
        home.write(".claude/CLAUDE.md", "Mine.\n@claude.d/a.md\n");
        let new = text(start("resume"));
        assert!(new.contains("rule a, new") && new.contains("Switched off"));
        assert!(new.contains("~/.claude/claude.d/b.md") && !new.contains("rule b"));
        // Too long for one answer: the path instead.
        home.write(".claude/claude.d/a.md", &"- long\n".repeat(3000));
        let new = text(start("compact"));
        assert!(new.contains("read them now: ~/.claude/claude.d/a.md"));
        assert!(new.chars().count() < MOST);
    }

    #[test]
    fn an_on_demand_file_comes_once_with_the_first_file_it_is_for() {
        let home = Home::new();
        home.write(
            ".claude/claude.d/languages/rust.md",
            "---\npaths: \"*.rs\"\ncommands: cargo\n---\n- be exact\n",
        );
        home.write(
            ".claude/claude.d/languages/c.md",
            "---\npaths: \"*.c\"\n---\n- be careful\n",
        );
        home.write(
            ".claude/CLAUDE.md",
            "- `~/.claude/claude.d/languages/rust.md`: Rust\n- `~/.claude/claude.d/languages/c.md`: C\n",
        );
        let touch = |session: &str, tool: &str, input: serde_json::Value| {
            home.call(
                "rules-on-demand",
                json!({"hook_event_name": "PreToolUse", "session_id": session,
                       "tool_name": tool, "tool_input": input}),
            )
        };
        let file = |f: &str| json!({"file_path": f});
        assert_eq!(touch("a", "Read", file("/x/a.md")), Answer::Nothing);
        assert!(text(touch("a", "Read", file("/x/a.rs"))).ends_with("- be exact"));
        assert_eq!(touch("a", "Edit", file("/x/b.rs")), Answer::Nothing);
        assert!(text(touch("a", "Write", file("/x/b.c"))).ends_with("- be careful"));
        // Through the shell.
        let run = |c: &str| json!({"command": c});
        for (session, command, fits) in [
            ("b", "cd x && RUST_LOG=1 timeout 5 cargo test", true),
            ("c", "sed -n 1,5p src/main.rs | head", true),
            ("d", "echo 'cargo build' > notes", false),
            ("e", "git commit -F - <<'EOF'\ncargo x.rs\nEOF", false),
        ] {
            let answer = touch(session, "Bash", run(command));
            assert_eq!(answer != Answer::Nothing, fits, "{command}");
        }
        // Read by Claude itself.
        let own = file("/home/me/.claude/claude.d/languages/rust.md");
        assert_eq!(touch("f", "Read", own), Answer::Nothing);
        assert_eq!(touch("f", "Read", file("a.rs")), Answer::Nothing);
        // After a compaction it is gone from the context.
        home.call(
            "rules-on-demand",
            json!({"hook_event_name": "SessionStart", "source": "compact", "session_id": "a"}),
        );
        assert!(matches!(
            touch("a", "Read", file("a.rs")),
            Answer::Context(_)
        ));
    }
}
