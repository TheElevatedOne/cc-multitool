//! Refuses git commands that would ask for the password of GitHub.

use super::{Answer, Call};
use crate::{files, shell};
use anyhow::Result;
use std::path::{Path, PathBuf};

const HOW: &str = "git would ask for a password here. Use gh: `gh repo clone OWNER/NAME` to clone. For push, pull and fetch, put the login of gh into the command: GIT_TERMINAL_PROMPT=0 git -c credential.helper= -c 'credential.helper=!gh auth git-credential' ";

/// A git command that talks to a remote: where it runs, the subcommand, and what follows it.
struct Network<'a> {
    dir: PathBuf,
    what: String,
    rest: Vec<&'a str>,
}

fn network<'a>(words: &'a [String], cwd: &Path) -> Option<Network<'a>> {
    let mut words = words
        .iter()
        .map(String::as_str)
        .skip_while(|w| w.contains('=') || matches!(*w, "sudo" | "env" | "command" | "exec"));
    let program = words.next()?;
    if program.rsplit(['/', '\\']).next()?.trim_end_matches(".exe") != "git" {
        return None;
    }
    let mut dir = cwd.to_path_buf();
    let what = loop {
        match words.next()? {
            "-C" => dir = dir.join(words.next()?),
            "-c" | "--git-dir" | "--work-tree" | "--namespace" => {
                words.next()?;
            }
            option if option.starts_with('-') => {}
            what => break what,
        }
    };
    let rest: Vec<&str> = words.collect();
    let talks = match what {
        "push" | "pull" | "fetch" | "clone" | "ls-remote" => true,
        "submodule" => rest.contains(&"update"),
        "remote" => rest.first() == Some(&"update"),
        _ => false,
    };
    talks.then(|| Network {
        dir,
        what: what.to_string(),
        rest,
    })
}

/// The addresses of the remotes in the configuration of the repository `dir` is in.
fn remotes(dir: &Path) -> Vec<(String, String)> {
    let Some(git) = dir.ancestors().map(|d| d.join(".git")).find(|g| g.exists()) else {
        return Vec::new();
    };
    let git = match files::read(&git) {
        // A worktree or a submodule: the file names the directory.
        Some(text) => {
            let to = PathBuf::from(text.trim_start_matches("gitdir:").trim());
            let to = git.parent().unwrap_or(dir).join(to);
            match files::read(&to.join("commondir")) {
                Some(common) => to.join(common.trim()),
                None => to,
            }
        }
        None => git,
    };
    let mut out = Vec::new();
    let mut name = None;
    for line in files::read(&git.join("config")).unwrap_or_default().lines() {
        let line = line.trim();
        if line.starts_with('[') {
            name = line
                .strip_prefix("[remote \"")
                .and_then(|l| l.strip_suffix("\"]"))
                .map(str::to_string);
        } else if let (Some(name), Some((key, value))) = (&name, line.split_once('='))
            && matches!(key.trim(), "url" | "pushurl")
        {
            out.push((name.clone(), value.trim().to_string()));
        }
    }
    out
}

fn is_github(url: &str) -> bool {
    // An SSH address uses a key, there is no password to ask for.
    let http = url.starts_with("https://") || url.starts_with("http://");
    http && url
        .split('/')
        .nth(2)
        .is_some_and(|host| host.rsplit('@').next() == Some("github.com"))
}

pub fn run(call: &Call) -> Result<Answer> {
    let command = call.text("command");
    if !command.contains("git") || command.contains("gh auth git-credential") {
        return Ok(Answer::Nothing);
    }
    let mut cwd = call.cwd.clone();
    for words in shell::split(command) {
        if words.first().is_some_and(|w| w == "cd")
            && let Some(dir) = words.get(1)
        {
            cwd = cwd.join(dir);
            continue;
        }
        let Some(git) = network(&words, &cwd) else {
            continue;
        };
        let named: Vec<&&str> = git.rest.iter().filter(|w| !w.starts_with('-')).collect();
        let github = if named.iter().any(|w| w.contains("://") || w.contains('@')) {
            named.iter().any(|w| is_github(w))
        } else {
            let all = remotes(&git.dir);
            // The remote that is named, or all when none is.
            let one: Vec<_> = all
                .iter()
                .filter(|(name, _)| named.iter().any(|w| *w == name))
                .collect();
            if one.is_empty() {
                all.iter().any(|(_, url)| is_github(url))
            } else {
                one.iter().any(|(_, url)| is_github(url))
            }
        };
        if github {
            return Ok(Answer::Refuse(format!(
                "{HOW}{} {}",
                git.what,
                git.rest.join(" ")
            )));
        }
    }
    Ok(Answer::Nothing)
}

#[cfg(test)]
mod tests {
    use super::{super::testing::Home, *};
    use serde_json::json;

    #[test]
    fn only_a_password_for_github_is_in_the_way() {
        let home = Home::new();
        home.write(
            "p/.git/config",
            "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://github.com/me/p.git\n[remote \"aur\"]\n\turl = ssh://aur@aur.archlinux.org/p.git\n",
        );
        home.write(
            "q/.git/config",
            "[remote \"origin\"]\n\turl = https://codeberg.org/me/q.git\n",
        );
        home.write(
            "s/.git/config",
            "[remote \"origin\"]\n\turl = git@github.com:me/s.git\n",
        );
        let cases = [
            ("git push", true),
            ("git push origin main 1.2.3", true),
            ("git status && git -c a=b fetch --all", true),
            ("cd ../q && git push", false),
            ("cd ../s && git push", false),
            ("git -C ../q pull; git -C ../p pull", true),
            ("git push aur master", false),
            ("git clone https://github.com/a/b", true),
            ("git clone https://github.com.evil.org/a/b", false),
            ("git clone https://codeberg.org/a/b x", false),
            (
                "GIT_TERMINAL_PROMPT=0 git ls-remote https://me@github.com/a/b",
                true,
            ),
            ("git commit -m 'git push later'", false),
            ("git commit -F - <<'EOF'\nfix\ngit push\nEOF", false),
            ("git stash push", false),
            ("echo git push", false),
            ("gh repo clone a/b", false),
            ("git submodule update --init", true),
            ("git submodule status", false),
            (
                "git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push",
                false,
            ),
        ];
        for (command, refused) in cases {
            let answer = home.call(
                "github-guard",
                json!({"hook_event_name": "PreToolUse", "tool_name": "Bash",
                       "cwd": home.paths.home.join("p"), "tool_input": {"command": command}}),
            );
            assert_eq!(matches!(answer, Answer::Refuse(_)), refused, "{command}");
        }
    }
}
