//! What Claude Code calls: `cc-multitool hook <name>`, with a description of the event on stdin.
//!
//! A hook that fails says nothing and lets everything go on; the reason is written to
//! `~/.local/state/cc-multitool/errors.log`.

mod cleanup;
mod github;
mod limits;
mod mcp;
mod memory;
mod phone;
mod reminder;
mod rules;
mod trust;

use crate::{
    config::Config,
    files::{self, now},
    paths::Paths,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
    path::PathBuf,
};

/// The id of the status line: it is no hook, but it is chosen among them.
pub const STATUS_LINE: &str = "statusline";

/// How Claude Code runs a hook.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// It waits for the answer.
    Answer,
    /// It goes on, and nobody reads the answer.
    Background,
    /// It goes on, and exit code 2 wakes the session.
    Wake,
}

pub struct Entry {
    pub event: &'static str,
    pub matcher: Option<&'static str>,
    /// Words after `hook <name>`.
    pub args: &'static [&'static str],
    /// Seconds.
    pub timeout: u32,
    pub way: Way,
}

pub struct Hook {
    pub id: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub text: &'static str,
    pub needs: &'static [&'static str],
    pub entries: &'static [Entry],
}

const fn on(event: &'static str, matcher: Option<&'static str>, timeout: u32) -> Entry {
    Entry {
        event,
        matcher,
        args: &[],
        timeout,
        way: Way::Answer,
    }
}

const fn background(event: &'static str, matcher: Option<&'static str>) -> Entry {
    Entry {
        event,
        matcher,
        args: &[],
        timeout: 120,
        way: Way::Background,
    }
}

pub static HOOKS: &[Hook] = &[
    Hook {
        id: "usage-week",
        title: "Weekly limit",
        summary: "Stops all sessions at 75% of the week, unless it ends within a day",
        text: "
From 75% of the weekly limit on, prompts are refused and a session that works is told to write
its notes and stop. In the last 24 hours before the reset nothing is stopped.

~/.config/cc-multitool/config.toml, [usage]: week_stop, week_grace_hours, exempt.
`OVERRIDE=1 claude` starts a session without limits.",
        needs: &[],
        entries: &[
            on("SessionStart", Some("startup|resume"), 10),
            on("UserPromptSubmit", None, 10),
            on("PreToolUse", Some("*"), 10),
        ],
    },
    Hook {
        id: "usage-session",
        title: "5-hour limit",
        summary: "Pauses work at 95% of the 5-hour limit and continues it after the reset",
        text: "
At 95% a working session is told to write down where it stands and to end its turn. After the
reset it is woken and goes on by itself. From 99% on its tools are refused, apart from those the
notes need. No watcher runs meanwhile: the hook sees the limit with every step.

~/.config/cc-multitool/config.toml, [usage]: session_pause, session_refuse, exempt.
Claude Code itself waits only when the limit is used up, in the middle of a step.",
        needs: &[],
        entries: &[
            on("SessionStart", Some("startup|resume"), 10),
            on("UserPromptSubmit", None, 10),
            on("PreToolUse", Some("*"), 10),
            Entry {
                event: "Stop",
                matcher: None,
                args: &[],
                timeout: 6 * 3600,
                way: Way::Wake,
            },
        ],
    },
    Hook {
        id: "rules-reminder",
        title: "Rules reminder",
        summary: "Sends the most important preferences again every 50,000 tokens",
        text: "
In a long session Claude drifts back to its habits. Every time the context has grown by 50,000
tokens, the preferences marked `repeat: true` (the short replies, for one) are sent again.

~/.config/cc-multitool/config.toml, [reminder]: every_tokens.",
        needs: &[],
        entries: &[
            on("UserPromptSubmit", None, 10),
            on("PostToolUse", Some("*"), 10),
        ],
    },
    Hook {
        id: "rules-refresh",
        title: "Rules in resumed sessions",
        summary: "Tells a resumed session which preferences have changed since it last ran",
        text: "
A session that is resumed goes on the way it did before. When CLAUDE.md or one of the linked
files is new or different since then, the session gets the new text and hears which preferences
were switched off. Nothing changed: one short line.",
        needs: &[],
        entries: &[on("SessionStart", None, 10)],
    },
    Hook {
        id: "rules-on-demand",
        title: "Preferences when needed",
        summary: "Hands over an on-demand file when Claude touches a file it is for",
        text: "
CLAUDE.md names an on-demand file and the work it is for, and Claude should read it before. This
hook does not leave that to its memory: with the first `*.rs` file a session opens, or the first
`cargo` it runs, it gets the preferences for Rust. Once per session.",
        needs: &[],
        entries: &[
            on(
                "PreToolUse",
                Some("Read|Edit|Write|NotebookEdit|Bash|PowerShell"),
                10,
            ),
            on("SessionStart", Some("clear|compact"), 10),
        ],
    },
    Hook {
        id: "project-memory",
        title: "Project memory",
        summary: "Starts a session with the project's .claude/instructions.md and memory.md",
        text: "
The memory of a project lies in the project: `.claude/instructions.md` holds what always counts
there, `.claude/memory.md` what is planned, done and known. Every session starts with both. A
long memory is shortened to the open points, the notes and what was done last.

With \"Your projects\" filled in, only sessions below that folder get it.
~/.config/cc-multitool/config.toml, [memory]: max_chars.",
        needs: &[],
        entries: &[
            Entry {
                event: "SessionStart",
                matcher: None,
                args: &["instructions"],
                timeout: 10,
                way: Way::Answer,
            },
            Entry {
                event: "SessionStart",
                matcher: None,
                args: &["memory"],
                timeout: 10,
                way: Way::Answer,
            },
        ],
    },
    Hook {
        id: "github-guard",
        title: "GitHub only through gh",
        summary: "Refuses git push, pull and clone that would ask for a password",
        text: "
Where git asks for a password in a window, a session hangs. This hook refuses `git push`,
`pull`, `fetch`, `clone` and `ls-remote` to GitHub unless they use the login of `gh`, and says how:

git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push",
        needs: &["gh"],
        entries: &[on("PreToolUse", Some("Bash|PowerShell"), 10)],
    },
    Hook {
        id: "phone-on-desktop",
        title: "Phone messages on the desktop",
        summary: "Shows what a session sends to your phone on this computer too",
        text: "
Claude can send a message to your phone when something is done or needs you. With this it also
appears as a notification on the desktop: notify-send on Linux, the Notification Centre on macOS,
the notification area on Windows.",
        needs: &[],
        entries: &[background("PostToolUse", Some("PushNotification"))],
    },
    Hook {
        id: "temp-cleanup",
        title: "Clean temporary files",
        summary: "Once a day, deletes large files Claude left in /tmp and nobody touched since",
        text: "
Once a day, when a session starts: files over 10 MB in Claude's own temporary directories that
nobody has touched for 24 hours are deleted, and directories that are empty then. Where /tmp is
in the memory, this is RAM.

~/.config/cc-multitool/config.toml, [cleanup]: min_mb, min_hours.",
        needs: &[],
        entries: &[background("SessionStart", Some("startup"))],
    },
    Hook {
        id: "mcp-from-file",
        title: "MCP servers from one file",
        summary: "Keeps the MCP servers of all projects in one file of yours",
        text: "
~/.claude/mcp-servers/mcp-server.json holds the servers by name, as in the `mcpServers` of Claude
Code. When a session starts, new and changed ones are entered into Claude Code, and those that
were taken out of the file are removed again. Servers added in another way are left alone. They
are there from the next session on.

~/.config/cc-multitool/config.toml, [mcp]: file.",
        needs: &[],
        entries: &[on("SessionStart", Some("startup"), 10)],
    },
    Hook {
        id: "trust-projects",
        title: "Trust your projects",
        summary: "No question whether you trust a folder, for everything below your projects folder",
        text: "
Claude Code asks for every new repository whether you trust it. This answers yes for the
repositories below \"Your projects\". What lies in a trusted folder can run commands on your
computer through its .claude directory: use it only when nobody else's code lands in there
unseen.",
        needs: &["detail:projects_dir"],
        entries: &[background("SessionStart", Some("startup"))],
    },
    Hook {
        id: STATUS_LINE,
        title: "Status line",
        summary: "The limits with their reset times, the model, its effort and the tokens used",
        text: "
Session: ████░░░░░░ 41% (Reset: 6:05 PM) | Week: ██░░░░░░░░ 18% (Reset: Sat 8:00 AM) |
Opus 5.6 High | Tokens Used: 1.2M

A limit of your plan for the model in use is shown too. Tokens are those of the whole project.

~/.config/cc-multitool/config.toml, [statusline]: parts, out of session, week, models, model,
tokens, context, branch.",
        needs: &[],
        entries: &[],
    },
];

/// What Claude Code says about an event.
pub struct Call {
    pub event: String,
    pub session: String,
    pub cwd: PathBuf,
    pub transcript: Option<PathBuf>,
    /// Of a SessionStart: startup, resume, clear, compact, fork.
    pub source: String,
    pub tool: String,
    pub input: Value,
    /// The subagent that makes the call.
    pub agent: Option<String>,
}

impl Call {
    pub fn parse(text: &str) -> Result<Call> {
        let value: Value = serde_json::from_str(text).context("the event is no JSON")?;
        let get = |key: &str| value[key].as_str().unwrap_or("").to_string();
        Ok(Call {
            event: get("hook_event_name"),
            session: get("session_id"),
            cwd: PathBuf::from(get("cwd")),
            transcript: value["transcript_path"].as_str().map(PathBuf::from),
            source: get("source"),
            tool: get("tool_name"),
            input: value["tool_input"].clone(),
            agent: value["agent_id"].as_str().map(str::to_string),
        })
    }

    /// A text of the tool's input: `file_path`, `command`.
    pub fn text(&self, key: &str) -> &str {
        self.input[key].as_str().unwrap_or("")
    }

    /// The directory the session was started in.
    pub fn project(&self) -> PathBuf {
        std::env::var_os("CLAUDE_PROJECT_DIR")
            .filter(|d| !d.is_empty())
            .map_or_else(|| self.cwd.clone(), PathBuf::from)
    }
}

/// What a hook has to say.
#[derive(Debug, Default, PartialEq)]
pub enum Answer {
    #[default]
    Nothing,
    /// A text for Claude.
    Context(String),
    /// The tool must not run, and why.
    Refuse(String),
    /// The prompt is not sent, and why.
    Block(String),
    /// Wakes the session with a text.
    Wake(String),
}

pub struct Here<'a> {
    pub paths: &'a Paths,
    pub config: &'a Config,
}

/// What the hooks remember of a session between two calls.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The size of the context at the last reminder.
    pub reminded_at: u64,
    /// The on-demand preferences it has.
    pub given: BTreeSet<String>,
    /// The instruction files it knows, by their hash.
    pub rules: Option<BTreeMap<String, String>>,
    /// It was told to pause until this reset.
    pub paused: Option<i64>,
}

impl Here<'_> {
    fn memory_file(&self, session: &str) -> Option<PathBuf> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        (!session.is_empty() && session.chars().all(plain))
            .then(|| self.paths.sessions().join(format!("{session}.json")))
    }

    /// Reads and changes what is remembered of a session. Hooks run side by side: one at a time.
    pub fn remember<T>(&self, session: &str, edit: impl FnOnce(&mut Memory) -> T) -> Result<T> {
        let Some(file) = self.memory_file(session) else {
            return Ok(edit(&mut Memory::default()));
        };
        fs::create_dir_all(self.paths.sessions())?;
        let lock = File::create(file.with_extension("lock"))?;
        lock.lock()?;
        let text = files::read(&file).unwrap_or_default();
        let mut memory: Memory = serde_json::from_str(&text).unwrap_or_default();
        let out = edit(&mut memory);
        files::write(&file, serde_json::to_string(&memory)?.as_bytes())?;
        Ok(out)
    }

    /// Forgets sessions nobody has used for a month.
    fn forget_old(&self) {
        for entry in fs::read_dir(self.paths.sessions())
            .into_iter()
            .flatten()
            .flatten()
        {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age.as_secs() > 30 * 86_400);
            if old {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Runs a hook.
pub fn run(here: &Here, id: &str, args: &[String], call: &Call) -> Result<Answer> {
    if call.event == "SessionStart" && call.source == "startup" {
        here.forget_old();
    }
    match id {
        "usage-week" => limits::week(here, call),
        "usage-session" => limits::session(here, call),
        "rules-reminder" => reminder::run(here, call),
        "rules-refresh" => rules::refresh(here, call),
        "rules-on-demand" => rules::on_demand(here, call),
        "project-memory" => memory::run(here, call, args.first().map_or("memory", String::as_str)),
        "github-guard" => github::run(call),
        "phone-on-desktop" => phone::run(call),
        "temp-cleanup" => cleanup::run(here),
        "mcp-from-file" => mcp::run(here),
        "trust-projects" => trust::run(here).map(|_| Answer::Nothing),
        other => anyhow::bail!("there is no hook {other}"),
    }
}

pub use trust::{run as trust_projects, undo as untrust_projects, untrusted as untrusted_projects};

/// The text Claude Code reads on stdout.
pub fn output(event: &str, answer: &Answer) -> Option<String> {
    let value = match answer {
        Answer::Nothing | Answer::Wake(_) => return None,
        Answer::Context(text) => json!({"hookSpecificOutput":
            {"hookEventName": event, "additionalContext": text}}),
        Answer::Refuse(why) => json!({"hookSpecificOutput":
            {"hookEventName": event, "permissionDecision": "deny", "permissionDecisionReason": why}}),
        Answer::Block(why) => json!({"decision": "block", "reason": why}),
    };
    Some(value.to_string())
}

/// Writes down why a hook failed.
pub fn log(paths: &Paths, id: &str, error: &anyhow::Error) {
    let file = paths.state.join("errors.log");
    let _ = fs::create_dir_all(&paths.state);
    // It must not grow for ever.
    if file.metadata().is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = fs::rename(&file, paths.state.join("errors.old.log"));
    }
    if let Ok(mut log) = File::options().create(true).append(true).open(&file) {
        let _ = writeln!(log, "{} {id}: {error:#}", now());
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use crate::files::testing::Dir;

    /// A home directory of its own, with the configuration `config`.
    pub struct Home {
        _dir: Dir,
        pub paths: Paths,
        pub config: Config,
    }

    impl Home {
        pub fn new() -> Home {
            let dir = Dir::new();
            let mut paths = Paths::of(dir.0.join("home"), None);
            // Whatever XDG variables the tests run with.
            paths.cache = paths.home.join(".cache");
            paths.state = paths.home.join(".local/state/cc-multitool");
            paths.config = paths.home.join(".config/cc-multitool");
            paths.data = paths.home.join(".local/share/cc-multitool");
            fs::create_dir_all(&paths.home).unwrap();
            Home {
                _dir: dir,
                paths,
                config: Config::default(),
            }
        }

        pub fn write(&self, path: &str, text: &str) -> PathBuf {
            let file = self.paths.home.join(path);
            files::write(&file, text.as_bytes()).unwrap();
            file
        }

        pub fn call(&self, id: &str, event: Value) -> Answer {
            self.call_with(id, &[], event)
        }

        pub fn call_with(&self, id: &str, args: &[&str], mut event: Value) -> Answer {
            if event["session_id"].is_null() {
                event["session_id"] = json!("s1");
            }
            if event["cwd"].is_null() {
                event["cwd"] = json!(self.paths.home);
            }
            let here = Here {
                paths: &self.paths,
                config: &self.config,
            };
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            run(&here, id, &args, &Call::parse(&event.to_string()).unwrap()).unwrap()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_what_claude_code_reads() {
        assert_eq!(output("Stop", &Answer::Nothing), None);
        let context: Value =
            serde_json::from_str(&output("SessionStart", &Answer::Context("x".into())).unwrap())
                .unwrap();
        assert_eq!(
            context["hookSpecificOutput"]["hookEventName"],
            "SessionStart"
        );
        assert_eq!(context["hookSpecificOutput"]["additionalContext"], "x");
        let refuse = output("PreToolUse", &Answer::Refuse("no".into())).unwrap();
        assert!(refuse.contains(r#""permissionDecision":"deny""#));
        let block = output("UserPromptSubmit", &Answer::Block("no".into())).unwrap();
        assert_eq!(block, r#"{"decision":"block","reason":"no"}"#);
    }

    #[test]
    fn every_hook_is_known_and_none_is_there_twice() {
        let home = testing::Home::new();
        let mut ids = BTreeSet::new();
        for hook in HOOKS {
            assert!(ids.insert(hook.id));
            for entry in hook.entries {
                if entry.way != Way::Wake {
                    home.call_with(
                        hook.id,
                        entry.args,
                        json!({"hook_event_name": entry.event, "source": "startup", "tool_name": "Read"}),
                    );
                }
            }
        }
    }

    #[test]
    fn a_session_id_is_no_path() {
        let home = testing::Home::new();
        let here = Here {
            paths: &home.paths,
            config: &home.config,
        };
        here.remember("../../x", |m| m.reminded_at = 7).unwrap();
        assert!(!home.paths.sessions().exists());
        here.remember("a-1", |m| m.reminded_at = 7).unwrap();
        assert_eq!(here.remember("a-1", |m| m.reminded_at).unwrap(), 7);
    }
}
