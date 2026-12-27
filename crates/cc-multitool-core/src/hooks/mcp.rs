//! Keeps the MCP servers of Claude Code in step with a file of the user.

use super::{Answer, Here};
use crate::files;
use anyhow::{Context, Result};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// Enters the servers of the file into the settings; takes those out that were entered before
/// and are no longer in it. Returns what was changed: `+gimp`, `-blender`.
fn sync(
    servers: &mut Map<String, Value>,
    wanted: &Map<String, Value>,
    before: &BTreeSet<String>,
) -> Vec<String> {
    let mut changed = Vec::new();
    for (name, server) in wanted {
        if servers.get(name) != Some(server) {
            servers.insert(name.clone(), server.clone());
            changed.push(format!("+{name}"));
        }
    }
    for name in before {
        if !wanted.contains_key(name) && servers.shift_remove(name).is_some() {
            changed.push(format!("-{name}"));
        }
    }
    changed
}

pub fn run(here: &Here) -> Result<Answer> {
    let source = here.config.mcp_file(here.paths);
    let Some(text) = files::read(&source) else {
        return Ok(Answer::Nothing);
    };
    let shown = here.paths.tilde(&source);
    let wanted: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(e) => {
            return Ok(Answer::Context(format!(
                "{shown} is not valid JSON ({e}), so the MCP servers in it were not entered. Tell the user."
            )));
        }
    };
    // With or without `mcpServers` around them.
    let wanted = wanted.get("mcpServers").unwrap_or(&wanted);
    let wanted = wanted.as_object().context("the MCP servers are no object")?;
    let list = here.paths.state.join("mcp-servers.json");
    let before: BTreeSet<String> = files::read(&list)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let config = &here.paths.claude_json;
    let Some(text) = files::read(config) else {
        return Ok(Answer::Nothing);
    };
    let mut settings: Value = serde_json::from_str(&text)?;
    let servers = settings
        .as_object_mut()
        .context("the settings are no object")?
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("mcpServers is no object")?;
    let changed = sync(servers, wanted, &before);
    if !changed.is_empty() {
        files::write(
            config,
            serde_json::to_string_pretty(&settings)?.as_bytes(),
        )?;
    }
    let names: Vec<&String> = wanted.keys().collect();
    files::write(&list, serde_json::to_string(&names)?.as_bytes())?;
    Ok(if changed.is_empty() {
        Answer::Nothing
    } else {
        Answer::Context(format!(
            "The MCP servers were brought in step with {shown}: {}. They count from the next session on.",
            changed.join(" ")
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};

    #[test]
    fn servers_follow_the_file_and_others_stay() {
        let home = Home::new();
        let start = || home.call("mcp-from-file", json!({"hook_event_name": "SessionStart"}));
        let file = |text: &str| home.write(".claude/mcp-servers/mcp-server.json", text);
        let servers = || {
            let text = files::read(&home.paths.claude_json).unwrap();
            serde_json::from_str::<Value>(&text).unwrap()["mcpServers"].clone()
        };
        assert_eq!(start(), Answer::Nothing);
        home.write(
            ".claude.json",
            r#"{"numStartups": 3, "mcpServers": {"mine": {"command": "x"}}}"#,
        );
        file(r#"{"gimp": {"command": "g"}, "blender": {"command": "b"}}"#);
        assert!(matches!(start(), Answer::Context(t) if t.contains("+gimp +blender")));
        assert_eq!(start(), Answer::Nothing);
        file(r#"{"mcpServers": {"gimp": {"command": "g2"}}}"#);
        assert!(matches!(start(), Answer::Context(t) if t.contains("+gimp -blender")));
        assert_eq!(
            servers(),
            json!({"mine": {"command": "x"}, "gimp": {"command": "g2"}})
        );
        file("{");
        assert!(matches!(start(), Answer::Context(t) if t.contains("not valid")));
        assert_eq!(servers()["gimp"]["command"], "g2");
    }
}
