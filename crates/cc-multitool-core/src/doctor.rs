//! Looks for what keeps an installation from working.

use crate::{
    files::{self, now},
    install::{self, Program, Wanted},
    items::Kind,
    plugins, settings,
    system::System,
    tools,
};
use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Good,
    /// Worth knowing, nothing to do.
    Note,
    /// Something does not work.
    Bad,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub level: Level,
    pub text: String,
}

fn finding(level: Level, text: impl Into<String>) -> Finding {
    Finding {
        level,
        text: text.into(),
    }
}

/// Looks at everything. The files themselves are valid when there is a [`System`].
pub fn check(system: &System) -> Result<Vec<Finding>> {
    use Level::*;
    let paths = &system.paths;
    let mut out = Vec::new();
    let needed = system
        .on
        .keys()
        .filter_map(|id| id.strip_prefix("command/"))
        .map(|name| (plugins::about(name).needs, name))
        .max();
    match plugins::version(paths) {
        None => out.push(finding(
            Bad,
            "Claude Code was not found: install it from https://claude.com/claude-code",
        )),
        Some((a, b, c)) => out.push(match needed {
            Some((needs, name)) if (a, b, c) < needs => finding(
                Bad,
                format!(
                    "Claude Code {a}.{b}.{c} is too old for the plugin {name}: run `claude update`"
                ),
            ),
            _ => finding(Good, format!("Claude Code {a}.{b}.{c}")),
        }),
    }

    let on = |kind: &str| system.on.keys().filter(|id| id.starts_with(kind)).count();
    let prefs = system.on.values().filter(|load| load.is_some()).count();
    out.push(finding(
        Good,
        format!(
            "{prefs} preferences, {} hooks, {} settings, {} skills and {} plugins are on",
            on("hook/"),
            on("setting/"),
            on("skill/"),
            on("command/")
        ),
    ));
    if !system.broken.is_empty() {
        out.push(finding(
            Bad,
            format!(
                "CLAUDE.md links files that are not there: {}. `cc-multitool update` takes the links out",
                system.broken.join(", ")
            ),
        ));
    }

    if system.settings["disableAllHooks"] == true && on("hook/") > 0 {
        out.push(finding(
            Bad,
            "settings.json has `disableAllHooks`, so none of the hooks run",
        ));
    }
    for program in settings::programs(&system.settings) {
        if !paths.expand(&program).is_file() {
            out.push(finding(
                Bad,
                format!("The hooks call {program}, which is not there. `cc-multitool update` puts it right"),
            ));
        }
    }
    let others = settings::other_hooks(&system.settings);
    if !others.is_empty() && on("hook/") > 0 {
        out.push(finding(
            Note,
            format!(
                "settings.json has {} hooks that are not from here",
                others.len()
            ),
        ));
    }
    if let Some(log) = files::read(&paths.state.join("errors.log")) {
        let recent = log
            .lines()
            .filter(|l| {
                let at = l.split(' ').next().and_then(|t| t.parse::<i64>().ok());
                at.is_some_and(|at| now() - at < 86_400)
            })
            .collect::<Vec<_>>();
        if let Some(last) = recent.last() {
            let text = last.split_once(' ').map_or(*last, |(_, text)| text);
            out.push(finding(
                Bad,
                format!(
                    "Hooks failed {} times in the last day, the last: {text}",
                    recent.len()
                ),
            ));
        }
    }

    let program = Program::here(paths)?;
    let plan = install::plan(system, &Wanted::now(system), &program)?;
    if plan.is_empty() {
        out.push(finding(Good, "All files are those of this version"));
    } else {
        out.push(finding(
            Bad,
            format!(
                "{} files or entries are not as this version has them: run `cc-multitool update`",
                plan.steps.len()
            ),
        ));
    }
    out.extend(plan.notes.into_iter().map(|note| finding(Note, note)));

    for item in system.items.iter().filter(|i| i.kind == Kind::Tool) {
        if let Some(tool) = system.manifest.tools.get(&item.id) {
            if tools::is_there(paths, &item.id) {
                out.push(finding(Good, format!("{} {}", item.title, tool.version)));
            } else {
                out.push(finding(
                    Bad,
                    format!("{} was installed here and is gone", item.title),
                ));
            }
        }
    }
    Ok(out)
}
