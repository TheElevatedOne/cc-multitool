//! Where things are. Every place follows the environment, so a test only needs other variables.

use std::{
    env,
    path::{Component, Path, PathBuf},
};

pub const NAME: &str = "cc-multitool";

#[derive(Clone, Debug)]
pub struct Paths {
    pub home: PathBuf,
    /// The directory of Claude Code: `~/.claude`, or `$CLAUDE_CONFIG_DIR`.
    pub claude: PathBuf,
    /// What Claude Code writes for itself: trusted folders, MCP servers, account.
    pub claude_json: PathBuf,
    /// `~/.config/cc-multitool`
    pub config: PathBuf,
    /// `~/.local/state/cc-multitool`: what was installed, backups, what hooks remember
    pub state: PathBuf,
    /// `~/.local/share/cc-multitool`: the plugins Claude Code loads from here
    pub data: PathBuf,
    /// `~/.cache`
    pub cache: PathBuf,
    /// `~/.local`: programs go to `bin` below it, their completions to `share`
    pub local: PathBuf,
}

fn var(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// A variable of the XDG standard counts only when it is an absolute path.
fn xdg(name: &str) -> Option<PathBuf> {
    var(name).filter(|p| p.is_absolute())
}

impl Default for Paths {
    fn default() -> Self {
        Self::new()
    }
}

impl Paths {
    pub fn new() -> Paths {
        let home = if cfg!(windows) {
            var("USERPROFILE").or_else(|| var("HOME"))
        } else {
            var("HOME")
        }
        .unwrap_or_else(|| PathBuf::from("/"));
        let mut paths = Paths::of(home, var("CLAUDE_CONFIG_DIR"));
        if cfg!(windows) {
            if let Some(dir) = xdg("APPDATA") {
                paths.config = dir.join(NAME);
            }
            if let Some(dir) = xdg("LOCALAPPDATA") {
                paths.state = dir.join(NAME).join("state");
                paths.data = dir.join(NAME);
                paths.cache = dir;
            }
        } else {
            for (name, place) in [
                ("XDG_CONFIG_HOME", &mut paths.config),
                ("XDG_STATE_HOME", &mut paths.state),
                ("XDG_DATA_HOME", &mut paths.data),
            ] {
                if let Some(dir) = xdg(name) {
                    *place = dir.join(NAME);
                }
            }
            if let Some(dir) = xdg("XDG_CACHE_HOME") {
                paths.cache = dir;
            }
        }
        paths
    }

    /// The usual places below a home directory, whatever the environment says.
    pub fn of(home: PathBuf, claude: Option<PathBuf>) -> Paths {
        let (config, state, data, cache) = if cfg!(windows) {
            let local = home.join("AppData/Local");
            (
                home.join("AppData/Roaming"),
                local.join(NAME).join("state"),
                local.clone(),
                local,
            )
        } else {
            (
                home.join(".config"),
                home.join(".local/state").join(NAME),
                home.join(".local/share"),
                home.join(".cache"),
            )
        };
        Paths {
            claude_json: match &claude {
                Some(dir) => dir.join(".claude.json"),
                None => home.join(".claude.json"),
            },
            claude: claude.unwrap_or_else(|| home.join(".claude")),
            config: config.join(NAME),
            state,
            data: data.join(NAME),
            cache,
            local: home.join(".local"),
            home,
        }
    }

    pub fn claude_md(&self) -> PathBuf {
        self.claude.join("CLAUDE.md")
    }

    /// Where the preferences are.
    pub fn claude_d(&self) -> PathBuf {
        self.claude.join("claude.d")
    }

    pub fn settings_json(&self) -> PathBuf {
        self.claude.join("settings.json")
    }

    pub fn skills(&self) -> PathBuf {
        self.claude.join("skills")
    }

    pub fn config_toml(&self) -> PathBuf {
        self.config.join("config.toml")
    }

    pub fn bin(&self) -> PathBuf {
        self.local.join("bin")
    }

    /// What the hooks remember of single sessions.
    pub fn sessions(&self) -> PathBuf {
        self.state.join("sessions")
    }

    /// `~/x` for a path in the home directory. Always with `/`: it is read by people and by Claude.
    pub fn tilde(&self, path: &Path) -> String {
        let text = match path.strip_prefix(&self.home) {
            Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        };
        if cfg!(windows) {
            text.replace('\\', "/")
        } else {
            text
        }
    }

    /// The path that `~/x` or `x` stands for.
    pub fn expand(&self, text: &str) -> PathBuf {
        let text = text.trim();
        if text == "~" {
            return self.home.clone();
        }
        match text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\")) {
            Some(rest) => self.home.join(rest),
            None => PathBuf::from(text),
        }
    }
}

/// `a/./b/../c` → `a/c`, without asking the disk.
pub fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The program `name` on the `PATH`.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let names: Vec<String> = if cfg!(windows) {
        vec![
            format!("{name}.exe"),
            format!("{name}.cmd"),
            name.to_string(),
        ]
    } else {
        vec![name.to_string()]
    };
    env::split_paths(&path)
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)).collect::<Vec<_>>())
        .find(|file| is_program(file))
}

#[cfg(unix)]
fn is_program(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    file.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(file: &Path) -> bool {
    file.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_written_as_a_tilde_and_back() {
        let paths = Paths::of("/home/me".into(), None);
        assert_eq!(paths.claude_md(), Path::new("/home/me/.claude/CLAUDE.md"));
        assert_eq!(paths.tilde(&paths.claude_d()), "~/.claude/claude.d");
        assert_eq!(paths.tilde(Path::new("/home/me")), "~");
        assert_eq!(paths.tilde(Path::new("/home/meagain/x")), "/home/meagain/x");
        assert_eq!(paths.expand("~/a b"), Path::new("/home/me/a b"));
        assert_eq!(paths.expand(" ~ "), Path::new("/home/me"));
        assert_eq!(paths.expand("/srv/x"), Path::new("/srv/x"));
    }

    #[test]
    fn another_directory_for_claude_code_moves_its_files() {
        let paths = Paths::of("/home/me".into(), Some("/data/claude".into()));
        assert_eq!(
            paths.settings_json(),
            Path::new("/data/claude/settings.json")
        );
        assert_eq!(paths.claude_json, Path::new("/data/claude/.claude.json"));
    }

    #[test]
    fn dots_are_taken_out() {
        assert_eq!(clean(Path::new("/a/./b/../c")), Path::new("/a/c"));
    }
}
