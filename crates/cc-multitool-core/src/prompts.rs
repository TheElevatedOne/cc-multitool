//! What the user has asked for in all projects: the source for new preferences. Only their own words
//! count, not what tools, hooks or other sessions said. Nothing leaves the computer.

use crate::{files, paths::Paths};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    /// Unix seconds.
    pub at: i64,
    /// The directory of the project, `~/...`.
    pub project: String,
    pub text: String,
}

/// Texts that come in as a prompt and that nobody typed.
const NOT_TYPED: [&str; 10] = [
    "<command-",
    "<local-command",
    "<system-reminder",
    "<task-notification",
    "<bash-",
    "<teammate",
    "<agent",
    "<channel",
    "[Request interrupted",
    "This session is being continued",
];

/// The lines of a file that contain `part`, as JSON.
fn json_lines(path: &Path, part: &'static str) -> impl Iterator<Item = Value> {
    File::open(path)
        .into_iter()
        .flat_map(|f| BufReader::new(f).split(b'\n').map_while(Result::ok))
        .filter_map(move |line| {
            let text = String::from_utf8_lossy(&line);
            text.contains(part)
                .then(|| serde_json::from_str(&text).ok())
                .flatten()
        })
}

/// The text of a message of a transcript, when the user has typed it.
fn typed(line: &Value) -> Option<String> {
    let meta = line["isSidechain"] == true || line["isMeta"] == true;
    if line["type"] != "user" || meta || !line["toolUseResult"].is_null() {
        return None;
    }
    let origin = line["origin"]["kind"].as_str().or(line["origin"].as_str());
    if !matches!(origin, None | Some("human" | "user")) {
        return None;
    }
    match &line["message"]["content"] {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) if parts.iter().all(|p| p["type"] != "tool_result") => {
            let texts: Vec<&str> = parts.iter().filter_map(|p| p["text"].as_str()).collect();
            Some(texts.join("\n"))
        }
        _ => None,
    }
}

/// All prompts since a time, the oldest first.
pub fn read(paths: &Paths, since: i64) -> Vec<Prompt> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |at: i64, dir: &str, text: &str| {
        let text = text.trim();
        let nobody = NOT_TYPED.iter().any(|n| text.starts_with(n));
        if text.is_empty() || nobody || at < since || dir.starts_with("/tmp/") {
            return;
        }
        let words: Vec<&str> = text.split_whitespace().take(40).collect();
        // The history and the transcript have the same prompt.
        if seen.insert((dir.to_string(), words.join(" "))) {
            out.push(Prompt {
                at,
                project: paths.tilde(Path::new(dir)),
                text: masked(text),
            });
        }
    };
    for line in json_lines(&paths.claude.join("history.jsonl"), "\"display\"") {
        let at = line["timestamp"].as_i64().unwrap_or(0) / 1000;
        let dir = line["project"].as_str().unwrap_or("");
        add(at, dir, line["display"].as_str().unwrap_or(""));
    }
    for file in files::walk(&paths.claude.join("projects")) {
        // Those of subagents lie in a directory of their own.
        let deep = file
            .strip_prefix(paths.claude.join("projects"))
            .map_or(0, |p| p.components().count());
        if deep != 2 || file.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        for line in json_lines(&file, "\"type\":\"user\"") {
            let Some(text) = typed(&line) else { continue };
            let at = line["timestamp"]
                .as_str()
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map_or(0, |t| t.timestamp());
            add(at, line["cwd"].as_str().unwrap_or(""), &text);
        }
    }
    out.sort_by_key(|p| p.at);
    out
}

/// Words behind which a secret stands.
const SECRET: [&str; 10] = [
    "password",
    "passwd",
    "passphrase",
    "passcode",
    "token",
    "secret",
    "apikey",
    "api_key",
    "api-key",
    "pin",
];

/// A text without passwords, tokens and keys, as far as they can be told.
pub fn masked(text: &str) -> String {
    const HIDDEN: &str = "[hidden]";
    let mut out = String::with_capacity(text.len());
    // Behind such a word: 1, and 2 when an "is" or a colon has followed it.
    let mut near = 0;
    // Within a key: between its first line and its last, and in the last.
    let (mut in_key, mut last_line) = (false, false);
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let space = &piece[word.len()..];
        if word.contains("-----BEGIN") {
            in_key = true;
        }
        if in_key {
            last_line |= word.contains("-----END");
            if last_line && word.ends_with("-----") {
                (in_key, last_line) = (false, false);
            }
            if !out.trim_end().ends_with(HIDDEN) {
                out.push_str(HIDDEN);
                out.push(' ');
            }
            continue;
        }
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let lower = bare.to_lowercase();
        // `password=x`, `token:x`
        let joined = word.split_once(['=', ':']).filter(|(name, value)| {
            let name = name.to_lowercase();
            value.len() > 1 && SECRET.iter().any(|s| name.ends_with(s))
        });
        let mixed = bare.chars().any(|c| c.is_ascii_digit())
            && bare.chars().any(|c| c.is_ascii_alphabetic());
        let key_like = bare.len() >= 24
            && mixed
            && bare
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-+=".contains(c));
        let connector = matches!(lower.as_str(), "is" | "was" | "are" | "to" | "") && near > 0;
        if let Some((name, _)) = joined {
            out.push_str(&format!("{name}={HIDDEN}"));
            near = 0;
        } else if key_like || (near == 2 && !connector) || (near == 1 && mixed && bare.len() > 4) {
            out.push_str(HIDDEN);
            near = 0;
        } else {
            out.push_str(word);
            near = if SECRET.contains(&lower.as_str()) {
                if word.ends_with([':', '=']) { 2 } else { 1 }
            } else if connector {
                2
            } else {
                // Not for long: "the token count of this" has no secret in it.
                0
            };
        }
        out.push_str(space);
    }
    out
}

/// A wish that comes up again and again.
#[derive(Debug, PartialEq)]
pub struct Repeat {
    pub words: String,
    pub prompts: usize,
    pub projects: usize,
    /// The newest prompts with it.
    pub examples: Vec<Prompt>,
}

/// Words that say nothing about what is wanted.
const EMPTY: &str = " a about after again all also am an and any are as at back be because been before but by can could \
did do does doing done dont for from get go going good got had has have he her here how i if im in into is it its just \
know let like look make me more my need new no not now of off ok okay on one only or other our out over please put see \
she should so some still such than thanks that the their them then there these they thing things this those through to \
too up us use used using very want was way we well were what when where which while who why will with work would yes you \
your ";

/// What of a prompt is a wish: not what was pasted, nor addresses, paths and attached files.
fn wish(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, pasted)) = rest.split_once("<pasted_content") {
        out.push_str(before);
        rest = pasted
            .split_once("</pasted_content")
            .and_then(|(_, after)| after.split_once('>'))
            .map_or("", |(_, after)| after);
    }
    out.push_str(rest);
    out.split_whitespace()
        .filter(|w| !w.contains("://") && !w.starts_with('@') && w.matches(['/', '\\']).count() < 2)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a prompt, without those that say nothing and without most endings.
fn words(text: &str) -> Vec<String> {
    let start: String = wish(text).chars().take(600).collect();
    start
        .to_lowercase()
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1 && !w.chars().all(|c| c.is_ascii_digit()))
        .filter(|w| !EMPTY.contains(&format!(" {w} ")))
        .map(|w| {
            let plural = w.len() > 4 && w.ends_with('s') && !w.ends_with("ss");
            w[..w.len() - usize::from(plural)].to_string()
        })
        .collect()
}

/// The pairs of words that stand close together in at least three prompts, the most frequent first.
pub fn repeats(prompts: &[Prompt], most: usize) -> Vec<Repeat> {
    let mut pairs: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (n, prompt) in prompts.iter().enumerate() {
        let words = words(&prompt.text);
        let mut here = BTreeSet::new();
        for (i, a) in words.iter().enumerate() {
            for b in words.iter().skip(i + 1).take(2).filter(|b| *b != a) {
                here.insert((a.clone().min(b.clone()), a.clone().max(b.clone())));
            }
        }
        for pair in here {
            pairs.entry(pair).or_default().push(n);
        }
    }
    let projects = |list: &[usize]| {
        list.iter()
            .map(|n| &prompts[*n].project)
            .collect::<BTreeSet<_>>()
            .len()
    };
    let mut all: Vec<_> = pairs
        .into_iter()
        .filter(|(_, list)| list.len() >= 3)
        .map(|(pair, list)| (pair, projects(&list), list))
        .collect();
    // What comes up in many projects is a preference, what comes up in one belongs to it.
    all.sort_by_key(|(_, projects, list)| std::cmp::Reverse((*projects, list.len())));
    let mut out: Vec<Repeat> = Vec::new();
    let mut told: Vec<BTreeSet<usize>> = Vec::new();
    for ((a, b), projects, list) in all {
        let set: BTreeSet<usize> = list.iter().copied().collect();
        // Mostly the same prompts as an earlier pair.
        if told
            .iter()
            .any(|t| set.intersection(t).count() * 2 > set.len())
        {
            continue;
        }
        out.push(Repeat {
            words: format!("{a} {b}"),
            prompts: list.len(),
            projects,
            examples: list
                .iter()
                .rev()
                .take(3)
                .map(|n| prompts[*n].clone())
                .collect(),
        });
        told.push(set);
        if out.len() == most {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;
    use serde_json::json;

    #[test]
    fn only_what_was_typed_is_read_and_only_once() {
        let dir = Dir::new();
        let paths = Paths::of(dir.0.clone(), None);
        let project = "/srv/work/a";
        let line = |extra: Value, content: Value| {
            let mut line = json!({"type": "user", "cwd": project,
                "timestamp": "2026-12-01T10:00:00.000Z", "message": {"role": "user", "content": content}});
            for (k, v) in extra.as_object().unwrap() {
                line[k] = v.clone();
            }
            line.to_string()
        };
        let transcript = [
            line(json!({}), json!("commit and push")),
            line(
                json!({}),
                json!([{"type": "text", "text": "from the phone"}]),
            ),
            line(json!({"isMeta": true}), json!("a hook")),
            line(json!({"isSidechain": true}), json!("a subagent")),
            line(json!({"toolUseResult": {}}), json!("a result")),
            line(
                json!({"origin": {"kind": "peer"}}),
                json!("another session"),
            ),
            line(json!({}), json!("<command-name>/clear</command-name>")),
        ];
        files::write(
            &paths.claude.join("projects/x/s.jsonl"),
            transcript.join("\n").as_bytes(),
        )
        .unwrap();
        let history = json!({"display": "commit  and push", "project": project, "timestamp": 1_790_000_000_000i64});
        files::write(
            &paths.claude.join("history.jsonl"),
            history.to_string().as_bytes(),
        )
        .unwrap();
        let all = read(&paths, 0);
        let texts: Vec<&str> = all.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["commit  and push", "from the phone"]);
        assert_eq!(all[0].project, project);
        assert!(read(&paths, i64::MAX).is_empty());
    }

    #[test]
    fn secrets_are_hidden() {
        for (text, hidden) in [
            (
                "the password is hunter2 for now",
                "the password is [hidden] for now",
            ),
            ("password: correct horse", "password: [hidden] horse"),
            ("use token=abc.def", "use token=[hidden]"),
            ("my password x9y8z7 ok", "my password [hidden] ok"),
            ("ghp_abcdefghijklmnopqrstuvwxyz012345", "[hidden]"),
            ("show the token count", "show the token count"),
            (
                "look at crates/core/src/usage.rs",
                "look at crates/core/src/usage.rs",
            ),
        ] {
            assert_eq!(masked(text), hidden);
        }
        let key = "key -----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNz\nabc\n-----END OPENSSH PRIVATE KEY----- end";
        assert!(!masked(key).contains("b3Blb"));
    }

    #[test]
    fn addresses_paths_and_pasted_text_are_no_wishes() {
        assert_eq!(
            words(
                "@\"/home/me/a.png\" Fix the icons 2026 <pasted_content id=\"1\">error in line</pasted_content id=\"1\"> see https://github.com/a/b and src/tui/ui.rs or qt/gtk <pasted_content>open"
            ),
            ["fix", "icon", "qt", "gtk"]
        );
    }

    #[test]
    fn wishes_that_come_up_in_many_projects_come_first() {
        let prompt = |project: &str, text: &str| Prompt {
            at: 0,
            project: project.into(),
            text: text.into(),
        };
        let prompts = [
            prompt("a", "Look at the latest screenshot please"),
            prompt("b", "the latest screenshots show it"),
            prompt("c", "see latest screenshot"),
            prompt("a", "fix the login page"),
            prompt("a", "the login page is broken"),
            prompt("a", "login page again"),
            prompt("a", "something else"),
        ];
        let found = repeats(&prompts, 10);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].words.as_str(), found[0].projects),
            ("latest screenshot", 3)
        );
        assert_eq!(
            (found[1].words.as_str(), found[1].prompts),
            ("login page", 3)
        );
        assert_eq!(found[0].examples[0].project, "c");
    }
}
