//! settings.json: the order of its keys, and everything that is not from here, stay as they are.

use crate::{
    files,
    hooks::{self, Way},
    items::Setting,
    manifest::Before,
    paths::NAME,
};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, path::Path};

/// The settings, and the text they were read from. A file that is not there is empty.
pub fn load(path: &Path) -> Result<(Value, Option<String>)> {
    let Some(text) = files::read(path) else {
        return Ok((json!({}), None));
    };
    if text.trim().is_empty() {
        return Ok((json!({}), Some(text)));
    }
    let value: Value = serde_json::from_str(&text).with_context(|| {
        format!(
            "{} is not valid JSON; repair it first, nothing was changed",
            path.display()
        )
    })?;
    if !value.is_object() {
        bail!("{} is not a JSON object", path.display());
    }
    Ok((value, Some(text)))
}

/// The text Claude Code itself would write.
pub fn text(value: &Value) -> String {
    let mut out = serde_json::to_string_pretty(value).unwrap_or_default();
    out.push('\n');
    out
}

/// Whether an entry of `hooks` or the status line calls this program, and with what.
fn ours(entry: &Value) -> Option<Vec<String>> {
    let command = entry["command"].as_str()?;
    let words: Vec<String> = match entry["args"].as_array() {
        Some(args) => std::iter::once(command.to_string())
            .chain(args.iter().filter_map(|a| a.as_str().map(str::to_string)))
            .collect(),
        // The status line has one text for all, with quotes when the path has spaces.
        None => {
            let (program, rest) = match command.strip_prefix('"').and_then(|c| c.split_once('"')) {
                Some((program, rest)) => (program, rest),
                None => command.split_once(' ').unwrap_or((command, "")),
            };
            std::iter::once(program.to_string())
                .chain(rest.split_whitespace().map(str::to_string))
                .collect()
        }
    };
    let program = words[0].rsplit(['/', '\\']).next()?;
    (program.trim_end_matches(".exe") == NAME).then_some(words)
}

/// The hooks of this program that are switched on.
pub fn hooks_on(settings: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for groups in settings["hooks"]
        .as_object()
        .into_iter()
        .flat_map(Map::values)
    {
        for group in groups.as_array().into_iter().flatten() {
            for entry in group["hooks"].as_array().into_iter().flatten() {
                if let Some(words) = ours(entry)
                    && words.get(1).is_some_and(|w| w == "hook")
                    && let Some(id) = words.get(2)
                {
                    out.insert(id.clone());
                }
            }
        }
    }
    if status_line_on(settings) {
        out.insert(hooks::STATUS_LINE.into());
    }
    out
}

pub fn status_line_on(settings: &Value) -> bool {
    ours(&settings["statusLine"]).is_some_and(|w| w.get(1).is_some_and(|w| w == "statusline"))
}

/// The programs our entries call: more than one, or one that is gone, needs repair.
pub fn programs(settings: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut look = |entry: &Value| {
        if let Some(words) = ours(entry) {
            out.insert(words[0].clone());
        }
    };
    for groups in settings["hooks"]
        .as_object()
        .into_iter()
        .flat_map(Map::values)
    {
        for group in groups.as_array().into_iter().flatten() {
            group["hooks"]
                .as_array()
                .into_iter()
                .flatten()
                .for_each(&mut look);
        }
    }
    look(&settings["statusLine"]);
    out
}

/// The commands of all other hooks: of the user, or of an older set of scripts.
pub fn other_hooks(settings: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for groups in settings["hooks"]
        .as_object()
        .into_iter()
        .flat_map(Map::values)
    {
        for group in groups.as_array().into_iter().flatten() {
            for entry in group["hooks"].as_array().into_iter().flatten() {
                if ours(entry).is_none()
                    && let Some(command) = entry["command"].as_str()
                {
                    out.push(command.to_string());
                }
            }
        }
    }
    out
}

/// Takes our hooks out, and what is empty through that.
fn clear_hooks(settings: &mut Value) {
    let Some(events) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let mut emptied = Vec::new();
    for (event, groups) in events.iter_mut() {
        let Some(groups) = groups.as_array_mut() else {
            continue;
        };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = entries.len();
            entries.retain(|entry| ours(entry).is_none());
            entries.len() == before || !entries.is_empty()
        });
        if groups.is_empty() && before > 0 {
            emptied.push(event.clone());
        }
    }
    for event in &emptied {
        events.shift_remove(event);
    }
    if events.is_empty() && !emptied.is_empty() {
        remove(settings, "hooks");
    }
}

/// Whether two settings say the same: what is empty says nothing.
pub fn same(a: &Value, b: &Value) -> bool {
    fn bare(value: &Value) -> Value {
        match value {
            Value::Object(all) => all
                .iter()
                .map(|(k, v)| (k.clone(), bare(v)))
                .filter(|(_, v)| {
                    let empty = v.as_object().is_some_and(Map::is_empty)
                        || v.as_array().is_some_and(Vec::is_empty);
                    !empty
                })
                .collect::<Map<_, _>>()
                .into(),
            other => other.clone(),
        }
    }
    bare(a) == bare(b)
}

/// Puts exactly the hooks `on` into the settings, called as `program`.
pub fn set_hooks(settings: &mut Value, program: &str, on: &BTreeSet<String>) {
    // In their place nothing moves when they are right already.
    let mut wanted = Vec::new();
    for hook in hooks::HOOKS.iter().filter(|h| on.contains(h.id)) {
        for entry in hook.entries {
            let mut args = vec![json!("hook"), json!(hook.id)];
            args.extend(entry.args.iter().map(|a| json!(a)));
            let mut value = json!({
                "type": "command",
                "command": program,
                "args": args,
                "timeout": entry.timeout,
            });
            match entry.way {
                Way::Answer => {}
                Way::Background => value["async"] = json!(true),
                Way::Wake => value["asyncRewake"] = json!(true),
            }
            let mut group = json!({});
            if let Some(matcher) = entry.matcher {
                group["matcher"] = json!(matcher);
            }
            group["hooks"] = json!([value]);
            wanted.push((entry.event, group));
        }
    }
    let mut now = Vec::new();
    for (event, groups) in settings["hooks"].as_object().into_iter().flatten() {
        for group in groups.as_array().into_iter().flatten() {
            let entries = group["hooks"].as_array();
            if entries.is_some_and(|e| e.iter().any(|e| ours(e).is_some())) {
                now.push((event.clone(), group.clone()));
            }
        }
    }
    let same = now.len() == wanted.len()
        && wanted
            .iter()
            .all(|(event, group)| now.iter().any(|(e, g)| e == event && g == group));
    if same {
        return;
    }
    clear_hooks(settings);
    if wanted.is_empty() {
        return;
    }
    if !settings["hooks"].is_object() {
        settings["hooks"] = json!({});
    }
    for (event, group) in wanted {
        let groups = &mut settings["hooks"][event];
        if !groups.is_array() {
            *groups = json!([]);
        }
        if let Some(groups) = groups.as_array_mut() {
            groups.push(group);
        }
    }
}

/// How a shell is told to start a program. On Windows that is Git Bash, which loses backslashes, or
/// PowerShell, which takes a path in quotes for a text: `~/...` is right for both.
fn for_shell(program: &str, home: &str, windows: bool) -> String {
    let mut path = program.to_string();
    if windows {
        path = path.replace('\\', "/");
        let home = home.replace('\\', "/");
        if let Some(rest) = path.strip_prefix(&format!("{}/", home.trim_end_matches('/'))) {
            path = format!("~/{rest}");
        }
    }
    if path.contains(' ') {
        format!("\"{path}\"")
    } else {
        path
    }
}

/// The status line entry that calls `program`.
pub fn status_line(program: &str, home: &Path) -> Value {
    let program = for_shell(program, &home.to_string_lossy(), cfg!(windows));
    json!({"type": "command", "command": format!("{program} statusline")})
}

/// The value of `a.b.c`.
pub fn get<'a>(settings: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.')
        .try_fold(settings, |value, part| value.get(part))
}

pub fn set(settings: &mut Value, key: &str, new: Value) {
    let mut value = settings;
    for part in key.split('.') {
        if !value.is_object() {
            *value = json!({});
        }
        value = &mut value[part];
    }
    *value = new;
}

/// Takes a key out, and the objects above it that are empty then. The others keep their order.
pub fn remove(settings: &mut Value, key: &str) {
    let (above, last) = match key.rsplit_once('.') {
        Some((above, last)) => (Some(above), last),
        None => (None, key),
    };
    let object = match above {
        Some(above) => above
            .split('.')
            .try_fold(&mut *settings, |value, part| value.get_mut(part)),
        None => Some(&mut *settings),
    };
    let Some(object) = object.and_then(Value::as_object_mut) else {
        return;
    };
    object.shift_remove(last);
    if object.is_empty()
        && let Some(above) = above
    {
        remove(settings, above);
    }
}

fn entries(setting: &Setting) -> Vec<Value> {
    setting.value.as_array().cloned().unwrap_or_default()
}

/// Whether the settings say what the setting would make them say.
pub fn is_on(settings: &Value, setting: &Setting) -> bool {
    match get(settings, &setting.key) {
        Some(Value::Array(list)) if setting.add => {
            entries(setting).iter().all(|e| list.contains(e))
        }
        Some(value) => !setting.add && *value == setting.value,
        None => false,
    }
}

/// Switches a setting on. Returns what was there before.
pub fn turn_on(settings: &mut Value, setting: &Setting) -> Before {
    let old = get(settings, &setting.key).cloned();
    if setting.add {
        let mut list = old
            .as_ref()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let new: Vec<Value> = entries(setting)
            .into_iter()
            .filter(|e| !list.contains(e))
            .collect();
        list.extend(new.clone());
        set(settings, &setting.key, Value::Array(list));
        return Before::Added(new);
    }
    set(settings, &setting.key, setting.value.clone());
    old.map_or(Before::Absent, Before::Value)
}

/// Puts back what was there before. A value the user has changed since stays.
pub fn turn_off(settings: &mut Value, setting: &Setting, before: Option<&Before>) {
    if setting.add {
        let gone = match before {
            Some(Before::Added(added)) => added.clone(),
            _ => entries(setting),
        };
        let left: Option<Vec<Value>> = get(settings, &setting.key)
            .and_then(Value::as_array)
            .map(|list| list.iter().filter(|e| !gone.contains(e)).cloned().collect());
        match left {
            Some(left) if left.is_empty() => remove(settings, &setting.key),
            Some(left) => set(settings, &setting.key, Value::Array(left)),
            None => {}
        }
        return;
    }
    if !is_on(settings, setting) {
        return;
    }
    match before {
        Some(Before::Value(old)) => set(settings, &setting.key, old.clone()),
        _ => remove(settings, &setting.key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "/home/me/.local/bin/cc-multitool";

    fn ids(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn mine() -> Value {
        json!({
            "model": "opus",
            "hooks": {
                "PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "~/guard.sh"}]}],
                "Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]
            },
            "theme": "dark"
        })
    }

    #[test]
    fn hooks_come_and_go_and_the_others_stay() {
        let mut settings = mine();
        let on = ids(&["usage-week", "rules-reminder"]);
        set_hooks(&mut settings, PROGRAM, &on);
        assert_eq!(hooks_on(&settings), on);
        assert_eq!(
            settings["hooks"]["PreToolUse"][0],
            mine()["hooks"]["PreToolUse"][0]
        );
        assert_eq!(other_hooks(&settings), ["~/guard.sh", "say done"]);
        let keys: Vec<&String> = settings.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "hooks", "theme"]);
        // The same again changes nothing, another program changes all of ours.
        let before = settings.clone();
        set_hooks(&mut settings, PROGRAM, &on);
        assert_eq!(settings, before);
        set_hooks(&mut settings, "C:\\Users\\me\\cc-multitool.exe", &on);
        assert_eq!(hooks_on(&settings), on);
        assert_eq!(programs(&settings).len(), 1);
        set_hooks(&mut settings, PROGRAM, &ids(&[]));
        assert_eq!(settings, mine());
        // What was empty before is left as it is.
        let mut empty = json!({"hooks": {"Stop": []}});
        set_hooks(&mut empty, PROGRAM, &on);
        set_hooks(&mut empty, PROGRAM, &ids(&[]));
        assert_eq!(empty, json!({"hooks": {"Stop": []}}));
        assert!(same(&empty, &json!({})) && !same(&mine(), &empty));
        // Nothing there before: nothing there after.
        let mut empty = json!({});
        set_hooks(&mut empty, PROGRAM, &on);
        set_hooks(&mut empty, PROGRAM, &ids(&[]));
        assert_eq!(empty, json!({}));
    }

    #[test]
    fn our_hook_in_a_group_of_the_user_is_ours_all_the_same() {
        let mut settings = json!({"hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": PROGRAM, "args": ["hook", "usage-week"]},
            {"type": "command", "command": "mine"}
        ]}]}});
        set_hooks(&mut settings, PROGRAM, &ids(&[]));
        assert_eq!(
            settings,
            json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "mine"}]}]}})
        );
    }

    #[test]
    fn every_shell_finds_the_program() {
        for (program, home, windows, shown) in [
            ("/usr/bin/x", "/home/me", false, "/usr/bin/x"),
            (
                "/home/my name/x",
                "/home/my name",
                false,
                "\"/home/my name/x\"",
            ),
            (
                r"C:\Users\My Name\.local\bin\x.exe",
                r"C:\Users\My Name",
                true,
                "~/.local/bin/x.exe",
            ),
            (r"D:\tools\x.exe", r"C:\Users\me", true, "D:/tools/x.exe"),
        ] {
            assert_eq!(for_shell(program, home, windows), shown);
        }
    }

    #[test]
    fn the_status_line_is_told_from_the_users() {
        assert!(!status_line_on(&json!({})));
        assert!(!status_line_on(
            &json!({"statusLine": {"type": "command", "command": "~/.claude/statusline.sh"}})
        ));
        for program in [PROGRAM, "/home/my name/cc-multitool"] {
            let settings = json!({"statusLine": status_line(program, Path::new("/home/somebody"))});
            assert!(status_line_on(&settings), "{program}");
            assert_eq!(programs(&settings), ids(&[program]));
        }
    }

    fn setting(key: &str, value: Value, add: bool) -> Setting {
        Setting {
            id: "x".into(),
            title: String::new(),
            summary: String::new(),
            key: key.into(),
            value,
            add,
            conflicts: Vec::new(),
        }
    }

    #[test]
    fn a_setting_goes_back_to_what_was_there() {
        let style = setting("outputStyle", json!("Concise"), false);
        for start in [
            json!({"a": 1, "z": 2}),
            json!({"outputStyle": "Explanatory", "z": 2}),
        ] {
            let mut settings = start.clone();
            assert!(!is_on(&settings, &style));
            let before = turn_on(&mut settings, &style);
            assert!(is_on(&settings, &style));
            turn_off(&mut settings, &style, Some(&before));
            assert_eq!(settings, start);
        }
        // Changed by the user since: theirs.
        let mut settings = json!({"outputStyle": "Learning"});
        turn_off(&mut settings, &style, Some(&Before::Absent));
        assert_eq!(settings, json!({"outputStyle": "Learning"}));
    }

    #[test]
    fn entries_of_a_list_are_added_and_only_those_taken_out() {
        let deny = setting(
            "permissions.deny",
            json!(["Edit(~/.ssh/**)", "Edit(x)"]),
            true,
        );
        let start = json!({"permissions": {"allow": ["a"], "deny": ["Edit(x)", "b"]}});
        let mut settings = start.clone();
        let before = turn_on(&mut settings, &deny);
        assert_eq!(before, Before::Added(vec![json!("Edit(~/.ssh/**)")]));
        assert!(is_on(&settings, &deny));
        turn_off(&mut settings, &deny, Some(&before));
        assert_eq!(settings, start);
        let mut settings = json!({});
        let before = turn_on(&mut settings, &deny);
        turn_off(&mut settings, &deny, Some(&before));
        assert_eq!(settings, json!({}));
    }

    #[test]
    fn broken_settings_are_not_touched() {
        let dir = files::testing::Dir::new();
        let file = dir.0.join("settings.json");
        assert_eq!(load(&file).unwrap(), (json!({}), None));
        std::fs::write(&file, "{ // comment\n}").unwrap();
        assert!(load(&file).is_err());
        std::fs::write(&file, "[]").unwrap();
        assert!(load(&file).is_err());
        std::fs::write(&file, "\n").unwrap();
        assert_eq!(load(&file).unwrap().0, json!({}));
    }
}
