//! Shows a message for the phone on the desktop too.

use super::{Answer, Call};
use anyhow::Result;
use std::process::{Command, Stdio};

/// The command that shows a notification on this system.
fn notification(title: &str, body: &str) -> Command {
    if cfg!(target_os = "macos") {
        let quoted = |text: &str| {
            let text: String = text
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect();
            format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
        };
        let script = format!(
            "display notification {} with title \"Claude Code\" subtitle {}",
            quoted(body),
            quoted(title)
        );
        let mut command = Command::new("osascript");
        command.args(["-e", &script]);
        return command;
    }
    if cfg!(windows) {
        // The texts go through variables, so nothing in them is a command.
        let script = "Add-Type -AssemblyName System.Windows.Forms, System.Drawing; \
            $n = New-Object System.Windows.Forms.NotifyIcon; \
            $n.Icon = [System.Drawing.SystemIcons]::Information; $n.Visible = $true; \
            $n.ShowBalloonTip(8000, $env:CC_TITLE, $env:CC_BODY, 'Info'); \
            Start-Sleep 9; $n.Dispose()";
        let mut command = Command::new("powershell.exe");
        command
            .args(["-NoProfile", "-Command", script])
            .env("CC_TITLE", title)
            .env("CC_BODY", body);
        return command;
    }
    // Most notification daemons read the text as markup.
    let plain = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut command = Command::new("notify-send");
    command.args(["-a", "Claude Code", "--", title, &plain(body)]);
    command
}

pub fn run(call: &Call) -> Result<Answer> {
    let body = call.text("message").trim();
    if !body.is_empty() {
        let project = call.project();
        let name = project
            .file_name()
            .map_or_else(|| "Claude Code".into(), |n| n.to_string_lossy());
        notification(&name, body)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
    }
    Ok(Answer::Nothing)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_an_argument_and_no_markup() {
        let command = notification("my project", "-x <b> & \"done\"");
        let args: Vec<_> = command.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(
            args,
            [
                "-a",
                "Claude Code",
                "--",
                "my project",
                "-x &lt;b&gt; &amp; \"done\""
            ]
        );
    }
}
