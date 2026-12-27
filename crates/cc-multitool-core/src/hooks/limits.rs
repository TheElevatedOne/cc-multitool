//! The guards: they stop the work at a share of the weekly and of the 5-hour limit.

use super::{Answer, Call, Here};
use crate::{
    files::now,
    usage::{self, Meter, clock},
};
use anyhow::Result;
use std::{env, fs::File, thread, time::Duration};

/// Seconds after the reset before a session goes on, so that the new window is really open.
const GRACE: i64 = 120;

const NOTES: &str = "Write down where the work stands in PROGRESS.md in your scratchpad directory, with the Write tool: what was asked, what is done, the exact next steps.";

/// Sessions without limits: `OVERRIDE=1 claude`, and the projects listed in the configuration.
fn exempt(here: &Here, call: &Call) -> bool {
    env::var_os("OVERRIDE").is_some_and(|v| v == "1")
        || here.config.exempt(here.paths, &call.project())
}

/// The tools that writing notes and stopping need.
fn needed_to_stop(call: &Call) -> bool {
    match call.tool.as_str() {
        "TaskStop" | "TaskOutput" | "ReadNotifications" | "Read" | "ToolSearch" => true,
        "Write" | "Edit" => {
            let file = call.text("file_path").replace('\\', "/");
            file.ends_with("/PROGRESS.md") || file.ends_with("/.claude/memory.md")
        }
        _ => false,
    }
}

fn reset(meter: &Meter) -> String {
    meter
        .resets_at
        .map_or_else(|| "the reset".to_string(), clock)
}

/// The week, when it is used up for Claude: a text about it.
fn week_is_over(here: &Here) -> Option<String> {
    let limits = &here.config.usage;
    let meter = usage::known(here.paths).week?;
    let used = meter.at(now());
    if used < limits.week_stop {
        return None;
    }
    let left = meter.resets_at.map(|r| r - now());
    if left.is_some_and(|left| left < i64::from(limits.week_grace_hours) * 3600) {
        return None;
    }
    Some(format!(
        "Weekly usage is {used}% (the limit set here is {}%). It resets {}.",
        limits.week_stop,
        reset(&meter)
    ))
}

pub fn week(here: &Here, call: &Call) -> Result<Answer> {
    if exempt(here, call) {
        return Ok(Answer::Nothing);
    }
    usage::ask_in_background(here.paths, here.config);
    let Some(state) = week_is_over(here) else {
        return Ok(Answer::Nothing);
    };
    Ok(match call.event.as_str() {
        "SessionStart" => Answer::Context(format!(
            "{state} Tell the user so in one line and do no further work."
        )),
        "UserPromptSubmit" => Answer::Block(format!(
            "{state} Nothing was sent. `OVERRIDE=1 claude --continue` goes on without the limit."
        )),
        _ if needed_to_stop(call) => Answer::Nothing,
        _ => Answer::Refuse(format!(
            "{state} Stop here: 1) {NOTES} 2) Stop the background tasks and subagents you started. 3) Tell the user in one line that the week is used up, and end your turn."
        )),
    })
}

pub fn session(here: &Here, call: &Call) -> Result<Answer> {
    if exempt(here, call) {
        return Ok(Answer::Nothing);
    }
    if call.event == "Stop" {
        return wait(here, call);
    }
    usage::ask_in_background(here.paths, here.config);
    let limits = &here.config.usage;
    let Some(meter) = usage::known(here.paths).session else {
        return Ok(Answer::Nothing);
    };
    let used = meter.at(now());
    if call.event == "UserPromptSubmit" {
        // The user goes on: nobody has to wake the session any more.
        here.remember(&call.session, |m| m.paused = None)?;
        return Ok(Answer::Nothing);
    }
    if used < limits.session_pause {
        return Ok(Answer::Nothing);
    }
    let until = reset(&meter);
    let state = format!(
        "5-hour usage is {used}% (the limit set here is {}%).",
        limits.session_pause
    );
    // Without a reset time nobody would know when to wake it.
    let window = meter.resets_at.unwrap_or_else(|| now() + 5 * 3600);
    if call.event == "SessionStart" {
        return Ok(Answer::Context(format!(
            "{state} Start no work before {until}: tell the user in one line."
        )));
    }
    let steps = format!(
        "Pause the work until {until}: 1) Start nothing new and stop subagents; a build that runs may finish. 2) {NOTES} 3) Tell the user in one line that the work is paused until {until}, and end your turn. You are woken after the reset and go on then; do not start a timer."
    );
    let first = call.agent.is_none()
        && here.remember(&call.session, |m| {
            let first = m.paused != Some(window);
            m.paused = Some(window);
            first
        })?;
    if used >= limits.session_refuse && !needed_to_stop(call) {
        return Ok(Answer::Refuse(format!("{state} {steps}")));
    }
    Ok(if first {
        Answer::Context(format!("{state} {steps}"))
    } else {
        Answer::Nothing
    })
}

/// Runs in the background when a turn ends: waits for the reset and wakes the session, when it was
/// told to pause.
fn wait(here: &Here, call: &Call) -> Result<Answer> {
    let paused = || here.remember(&call.session, |m| m.paused);
    let Some(window) = paused()? else {
        return Ok(Answer::Nothing);
    };
    // One of these is enough for a session, however often it ends a turn meanwhile.
    let file = here.paths.sessions().join(format!("{}.wait", call.session));
    let lock = File::create(&file)?;
    if lock.try_lock().is_err() {
        return Ok(Answer::Nothing);
    }
    let parent = parent();
    while now() < window + GRACE {
        thread::sleep(Duration::from_secs(
            (window + GRACE - now()).clamp(1, 20) as u64
        ));
        // The user went on by themselves, or Claude Code is gone.
        if paused()? != Some(window) || self::parent() != parent {
            return Ok(Answer::Nothing);
        }
    }
    here.remember(&call.session, |m| m.paused = None)?;
    let at = clock(now());
    if let Some(week) = week_is_over(here)
        && crate::settings::load(&here.paths.settings_json())
            .is_ok_and(|(s, _)| crate::settings::hooks_on(&s).contains("usage-week"))
    {
        return Ok(Answer::Wake(format!(
            "The 5-hour limit has reset ({at}), but: {week} Do not go on; tell the user in one line."
        )));
    }
    Ok(Answer::Wake(format!(
        "The 5-hour limit has reset ({at}). Read PROGRESS.md in your scratchpad directory and go on with the work where it stopped."
    )))
}

#[cfg(unix)]
fn parent() -> u32 {
    std::os::unix::process::parent_id()
}

#[cfg(not(unix))]
fn parent() -> u32 {
    0
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};
    use serde_json::json;

    fn usage(home: &Home, name: &str, percent: u32, reset: i64) {
        home.write(
            &format!(".cache/claude-statusline/{name}_pct"),
            &format!("{percent} {} {reset}\n", now()),
        );
    }

    fn home() -> Home {
        let mut home = Home::new();
        home.config.usage.ask_endpoint = false;
        home
    }

    fn tool(name: &str) -> serde_json::Value {
        json!({"hook_event_name": "PreToolUse", "tool_name": name, "tool_input": {}})
    }

    #[test]
    fn the_week_stops_at_its_limit_but_not_on_its_last_day() {
        let home = home();
        let prompt = json!({"hook_event_name": "UserPromptSubmit"});
        let start = json!({"hook_event_name": "SessionStart", "source": "startup"});
        assert_eq!(home.call("usage-week", prompt.clone()), Answer::Nothing);
        usage(&home, "week", 74, now() + 3 * 86400);
        assert_eq!(home.call("usage-week", start.clone()), Answer::Nothing);
        usage(&home, "week", 75, now() + 3 * 86400);
        assert!(matches!(home.call("usage-week", start), Answer::Context(t) if t.contains("75%")));
        assert!(matches!(
            home.call("usage-week", prompt.clone()),
            Answer::Block(_)
        ));
        assert!(matches!(
            home.call("usage-week", tool("Bash")),
            Answer::Refuse(_)
        ));
        assert_eq!(home.call("usage-week", tool("TaskStop")), Answer::Nothing);
        usage(&home, "week", 90, now() + 23 * 3600);
        assert_eq!(home.call("usage-week", prompt.clone()), Answer::Nothing);
        usage(&home, "week", 90, now() - 5);
        assert_eq!(home.call("usage-week", prompt), Answer::Nothing);
    }

    #[test]
    fn a_project_without_limits_has_none() {
        let mut home = home();
        usage(&home, "week", 99, now() + 3 * 86400);
        home.config.usage.exempt = vec!["~/general".into()];
        let prompt = |cwd: &str| json!({"hook_event_name": "UserPromptSubmit", "cwd": home.paths.home.join(cwd)});
        assert_eq!(home.call("usage-week", prompt("general")), Answer::Nothing);
        assert!(matches!(
            home.call("usage-week", prompt("other")),
            Answer::Block(_)
        ));
    }

    #[test]
    fn the_session_hears_once_that_it_must_pause_and_is_refused_later() {
        let home = home();
        usage(&home, "session", 94, now() + 3600);
        assert_eq!(home.call("usage-session", tool("Bash")), Answer::Nothing);
        usage(&home, "session", 95, now() + 3600);
        assert!(
            matches!(home.call("usage-session", tool("Bash")), Answer::Context(t) if t.contains("PROGRESS.md"))
        );
        assert_eq!(home.call("usage-session", tool("Bash")), Answer::Nothing);
        usage(&home, "session", 99, now() + 3600);
        assert!(matches!(
            home.call("usage-session", tool("Bash")),
            Answer::Refuse(_)
        ));
        let notes = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
            "tool_input": {"file_path": "/tmp/claude-1/x/PROGRESS.md"}});
        assert_eq!(home.call("usage-session", notes), Answer::Nothing);
        // The window is over.
        usage(&home, "session", 99, now() - 1);
        assert_eq!(home.call("usage-session", tool("Bash")), Answer::Nothing);
    }

    #[test]
    fn a_paused_session_is_woken_after_the_reset_and_one_that_works_is_not() {
        let home = home();
        let stop = json!({"hook_event_name": "Stop"});
        assert_eq!(home.call("usage-session", stop.clone()), Answer::Nothing);
        // The window has reset longer ago than the grace.
        let here = Here {
            paths: &home.paths,
            config: &home.config,
        };
        here.remember("s1", |m| m.paused = Some(now() - GRACE))
            .unwrap();
        assert!(
            matches!(home.call("usage-session", stop.clone()), Answer::Wake(t) if t.contains("go on"))
        );
        assert_eq!(home.call("usage-session", stop.clone()), Answer::Nothing);
        // The user went on before.
        here.remember("s1", |m| m.paused = Some(now() + 3600))
            .unwrap();
        home.call(
            "usage-session",
            json!({"hook_event_name": "UserPromptSubmit"}),
        );
        usage(&home, "session", 10, now() + 3600);
        home.call(
            "usage-session",
            json!({"hook_event_name": "UserPromptSubmit"}),
        );
        assert_eq!(home.call("usage-session", stop), Answer::Nothing);
    }
}
