//! Sends the preferences marked `repeat` again when the context has grown.

use super::{Answer, Call, Here, rules};
use anyhow::Result;
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

/// So far back the last message is looked for. A line can hold a picture.
const FAR: u64 = 16 * 1024 * 1024;

/// The size of the context: what the last message of the session read and wrote.
fn context_size(transcript: &Path) -> Option<u64> {
    let mut file = File::open(transcript).ok()?;
    let len = file.metadata().ok()?.len();
    let mut size = 64 * 1024;
    loop {
        let from = len.saturating_sub(size);
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        // The first line may be cut, unless the file begins there.
        let skip = usize::from(from > 0);
        let lines: Vec<&str> = text.lines().skip(skip).collect();
        for line in lines.iter().rev().filter(|l| l.contains("\"usage\"")) {
            let Ok(value) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            // A subagent has a context of its own.
            if value["isSidechain"] == true {
                continue;
            }
            let usage = &value["message"]["usage"];
            if usage.is_object() {
                return Some(
                    [
                        "input_tokens",
                        "cache_read_input_tokens",
                        "cache_creation_input_tokens",
                    ]
                    .iter()
                    .filter_map(|k| usage[*k].as_u64())
                    .sum(),
                );
            }
        }
        if from == 0 || size >= FAR {
            return None;
        }
        size *= 8;
    }
}

pub fn run(here: &Here, call: &Call) -> Result<Answer> {
    if call.agent.is_some() {
        return Ok(Answer::Nothing);
    }
    let Some(size) = call.transcript.as_deref().and_then(context_size) else {
        return Ok(Answer::Nothing);
    };
    let step = here.config.reminder.every_tokens.max(1000);
    let due = here.remember(&call.session, |m| {
        if size < m.reminded_at {
            // Compacted: counted anew from here.
            m.reminded_at = size;
            return false;
        }
        let due = size - m.reminded_at >= step;
        if due {
            m.reminded_at = size;
        }
        due
    })?;
    if !due {
        return Ok(Answer::Nothing);
    }
    let texts: Vec<String> = rules::linked(here)
        .into_iter()
        .filter(|(pref, _)| pref.repeat)
        .map(|(pref, _)| pref.body().trim().to_string())
        .collect();
    if texts.is_empty() {
        return Ok(Answer::Nothing);
    }
    Ok(Answer::Context(format!(
        "Reminder, sent every {step} tokens because long sessions drift: these preferences of the user are still in force. Follow them from here on, without a word about this reminder.\n\n{}",
        texts.join("\n\n")
    )))
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};
    use serde_json::json;

    #[test]
    fn it_comes_with_every_step_and_not_before() {
        let home = Home::new();
        home.write(
            ".claude/claude.d/own/a.md",
            "---\nrepeat: true\n---\n# A\n- short\n",
        );
        home.write(".claude/claude.d/own/b.md", "- not repeated\n");
        home.write(
            ".claude/claude.d/own/c.md",
            "---\nrepeat: true\n---\n- off\n",
        );
        home.write(
            ".claude/CLAUDE.md",
            "@claude.d/own/a.md\n@claude.d/own/b.md\n",
        );
        let ask = |tokens: u64, picture: usize| {
            let line = |side: bool, tokens: u64| {
                json!({"type": "assistant", "isSidechain": side, "message": {"usage":
                    {"input_tokens": 5, "cache_read_input_tokens": tokens - 5}}})
            };
            let transcript = home.write(
                ".claude/projects/p/s1.jsonl",
                &format!(
                    "{}\n{}\n{{\"type\":\"user\",\"x\":\"{}\"}}\n",
                    line(false, tokens),
                    line(true, 900_000),
                    "p".repeat(picture)
                ),
            );
            home.call(
                "rules-reminder",
                json!({"hook_event_name": "PostToolUse", "transcript_path": transcript}),
            )
        };
        assert_eq!(ask(49_999, 0), Answer::Nothing);
        let Answer::Context(text) = ask(50_000, 200_000) else {
            panic!("no reminder")
        };
        assert!(text.ends_with("# A\n- short"));
        assert_eq!(ask(99_000, 0), Answer::Nothing);
        assert!(matches!(ask(100_000, 0), Answer::Context(_)));
        // After a compaction it starts again.
        assert_eq!(ask(20_000, 0), Answer::Nothing);
        assert_eq!(ask(69_000, 0), Answer::Nothing);
        assert!(matches!(ask(70_000, 0), Answer::Context(_)));
    }
}
