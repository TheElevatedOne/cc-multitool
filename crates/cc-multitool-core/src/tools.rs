//! Programs of their own: CC Manager and cc-hw. They are downloaded from their releases on GitHub
//! into `~/.local`, without root and without a question. A copy from somewhere else is left alone.

use crate::{
    files,
    items::{Item, Kind, TOOLS, plain},
    manifest::{Manifest, Tool},
    paths::{Paths, which},
    plugins,
};
use anyhow::{Context, Result, bail};
use std::{
    env, fs,
    io::{Cursor, Read},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

pub const MANAGER: &str = "tool/cc-manager";
pub const SERVICE: &str = "tool/cc-manager-service";
pub const HW: &str = "tool/cc-hw";

/// The largest file that is downloaded.
const LARGEST: u64 = 100 * 1024 * 1024;

struct Program {
    /// The id, and the title.
    id: &'static str,
    title: &'static str,
    /// The name of the program and of its releases.
    name: &'static str,
    repo: &'static str,
}

const PROGRAMS: [Program; 2] = [
    Program {
        id: MANAGER,
        title: "CC Manager",
        name: "cc-manager",
        repo: "TheElevatedOne/cc-manager",
    },
    Program {
        id: HW,
        title: "cc-hw",
        name: "cc-hw",
        repo: "TheElevatedOne/claude-hw-sharing",
    },
];

fn program(id: &str) -> Result<&'static Program> {
    PROGRAMS
        .iter()
        .find(|p| p.id == id)
        .with_context(|| format!("there is no program {id}"))
}

/// Where a program is: ours, or somebody else's.
fn found(paths: &Paths, name: &str) -> Option<PathBuf> {
    let own = paths.bin().join(name);
    if own.is_file() {
        Some(own)
    } else {
        which(name)
    }
}

fn service_file(paths: &Paths) -> PathBuf {
    if cfg!(target_os = "macos") {
        paths
            .home
            .join("Library/LaunchAgents/io.github.theelevatedone.cc-manager.plist")
    } else {
        let config = paths.config.parent().unwrap_or(&paths.home);
        config.join("systemd/user/cc-manager.service")
    }
}

/// The directory of the services of the user.
pub fn services(paths: &Paths) -> PathBuf {
    let file = service_file(paths);
    file.parent().unwrap_or(&paths.home).to_path_buf()
}

/// Whether a program is on this computer, wherever it came from.
pub fn is_there(paths: &Paths, id: &str) -> bool {
    match id {
        SERVICE => service_file(paths).exists(),
        _ => program(id).is_ok_and(|p| found(paths, p.name).is_some()),
    }
}

const MANAGER_TEXT: &str = "
One terminal for all sessions: they run in a private tmux, are listed by project with what each is
doing, and are opened, closed and answered from there. The usage limits are in the bar at the top.

Downloaded from github.com/TheElevatedOne/cc-manager into ~/.local. Needs tmux 3.4 or newer, which is
installed with the package manager where that needs no password; otherwise you are told the command.";

const SERVICE_TEXT: &str = "
A session that is always there and starts with the computer. It knows how to open, close, list and
answer the other sessions, so from the phone you talk to it: \"open the project website\", \"what is
running?\".

CC Manager starts it as a service of your user (systemd, on macOS launchd).";

const HW_TEXT: &str = "
Several sessions on one computer share its RAM, CPU threads and GPU. cc-hw books every build, test,
game and GPU job a session starts: they run side by side while they fit, and one that does not fit
waits for its turn instead of freezing the desktop.

Downloaded from github.com/TheElevatedOne/claude-hw-sharing into ~/.local; its plugin is entered into
Claude Code.";

/// The programs as entries of the menu.
pub fn items(paths: &Paths, manifest: &Manifest) -> Vec<Item> {
    let mut out = Vec::new();
    for (id, title, summary, text) in [
        (
            MANAGER,
            "CC Manager",
            "All sessions in one terminal, with their state and the limits",
            MANAGER_TEXT,
        ),
        (
            SERVICE,
            "Manager session",
            "A session that is always there and steers the others",
            SERVICE_TEXT,
        ),
        (
            HW,
            "cc-hw",
            "Sessions share the RAM, CPU and GPU instead of freezing the computer",
            HW_TEXT,
        ),
    ] {
        let mut item = plain(
            Kind::Tool,
            TOOLS,
            id.to_string(),
            title,
            summary,
            text.trim().to_string(),
        );
        if id == SERVICE {
            item.requires = vec![MANAGER.into()];
        }
        item.blocked = blocked(id).map(str::to_string).or_else(|| {
            let name = program(id).ok()?.name;
            let at = found(paths, name)?;
            (!manifest.tools.contains_key(id)).then(|| {
                format!(
                    "It is installed already ({}) and is left alone.",
                    paths.tilde(&at)
                )
            })
        });
        out.push(item);
    }
    out
}

/// Why there is nothing to download for this computer.
fn blocked(id: &str) -> Option<&'static str> {
    let x86 = cfg!(target_arch = "x86_64");
    match id {
        _ if cfg!(windows) => Some(if id == HW {
            "Only for Linux."
        } else {
            "Runs in WSL on Windows: start this installer there."
        }),
        HW if !cfg!(target_os = "linux") => Some("Only for Linux."),
        _ if cfg!(target_os = "linux") && !x86 => {
            Some("There is no download for this processor: build it from source.")
        }
        // Alpine, NixOS and the like.
        HW if !Path::new("/lib64/ld-linux-x86-64.so.2").exists() => {
            Some("It needs glibc, which this system does not have.")
        }
        _ => None,
    }
}

/// Where the releases are. The tests have a server of their own.
fn releases() -> String {
    env::var("CC_MULTITOOL_RELEASES").unwrap_or_else(|_| "https://github.com".into())
}

fn agent(redirects: u32) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(600)))
        .max_redirects(redirects)
        .build()
        .into()
}

fn download(url: &str) -> Result<Vec<u8>> {
    agent(10)
        .get(url)
        .header("User-Agent", crate::paths::NAME)
        .call()
        .and_then(|mut answer| answer.body_mut().with_config().limit(LARGEST).read_to_vec())
        .with_context(|| format!("cannot download {url}"))
}

/// The version of the newest release: `releases/latest` leads to its page. The API of GitHub
/// would answer only 60 times an hour.
pub fn latest(repo: &str) -> Result<String> {
    let url = format!("{}/{repo}/releases/latest", releases());
    let answer = agent(0)
        .get(&url)
        .header("User-Agent", crate::paths::NAME)
        .call()
        .with_context(|| format!("cannot reach {url}"))?;
    let to = answer
        .headers()
        .get("location")
        .and_then(|l| l.to_str().ok())
        .unwrap_or("");
    match to.rsplit_once("/releases/tag/") {
        Some((_, tag)) if valid_tag(tag) => Ok(tag.to_string()),
        _ => bail!("{repo} has no release"),
    }
}

/// A tag becomes part of an address and of a file name.
fn valid_tag(tag: &str) -> bool {
    tag.starts_with(|c: char| c.is_ascii_digit() || c == 'v')
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
}

/// Downloads a file of a release and compares it with its checksum.
fn asset(repo: &str, tag: &str, name: &str) -> Result<Vec<u8>> {
    let url = format!("{}/{repo}/releases/download/{tag}/{name}", releases());
    let content = download(&url)?;
    let sum = String::from_utf8(download(&format!("{url}.sha256"))?)?;
    let sum = sum.split_whitespace().next().unwrap_or("").to_lowercase();
    if files::hash(&content) != sum {
        bail!("{name} does not have the checksum its release says, so it was not installed");
    }
    Ok(content)
}

/// A file of an archive, by its path below `~/.local`.
struct Unpacked {
    path: PathBuf,
    content: Vec<u8>,
    program: bool,
}

/// The files in `bin/` and `share/` of a tarball whose files lie in one directory.
fn unpack(tarball: &[u8]) -> Result<Vec<Unpacked>> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(tarball));
    let mut out = Vec::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path: PathBuf = entry.path()?.components().skip(1).collect();
        let plain = path.components().all(|c| matches!(c, Component::Normal(_)));
        if !plain || !(path.starts_with("bin") || path.starts_with("share")) {
            continue;
        }
        let mut content = Vec::new();
        let program = path.starts_with("bin");
        entry.read_to_end(&mut content)?;
        out.push(Unpacked {
            path,
            content,
            program,
        });
    }
    if !out.iter().any(|f| f.program) {
        bail!("there is no program in the archive");
    }
    Ok(out)
}

/// Whether a program starts here: one that was built for a newer system does not, or it starts with a
/// complaint about the C library before everything it says.
fn starts(content: &[u8], name: &str, dir: &Path) -> bool {
    let file = dir.join(name);
    let done = fs::create_dir_all(dir).is_ok()
        && fs::write(&file, content).is_ok()
        && files::make_program(&file).is_ok()
        && Command::new(&file)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success() && o.stderr.is_empty());
    let _ = fs::remove_file(&file);
    let _ = fs::remove_dir(dir);
    done
}

/// The files of a program for this computer.
fn fetch(program: &Program, tag: &str, paths: &Paths) -> Result<Vec<Unpacked>> {
    let system = if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    };
    let name = program.name;
    let tarball = asset(
        program.repo,
        tag,
        &format!("{name}-{tag}-{system}-{arch}.tar.gz"),
    )?;
    let mut all = unpack(&tarball)?;
    let trial = paths.state.join("trial");
    let binary = |all: &[Unpacked]| {
        all.iter()
            .position(|f| f.path == Path::new("bin").join(name))
            .with_context(|| format!("there is no {name} in the archive"))
    };
    let at = binary(&all)?;
    if starts(&all[at].content, name, &trial) {
        return Ok(all);
    }
    // The first release of cc-hw has a second archive for systems that are older than its own.
    let older = format!("{name}-{tag}-{system}-{arch}-glibc2.28.tar.gz");
    if program.id == HW
        && let Ok(archive) = asset(program.repo, tag, &older)
    {
        let all = unpack(&archive)?;
        if starts(&all[binary(&all)?].content, name, &trial) {
            return Ok(all);
        }
    }
    // The program for WSL has everything in it and starts on every Linux.
    if program.id == MANAGER && cfg!(target_os = "linux") {
        let folder = format!("{name}-{tag}-windows-wsl-x86_64");
        let archive = asset(program.repo, tag, &format!("{folder}.zip"))?;
        let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
        let mut content = Vec::new();
        archive
            .by_name(&format!("{folder}/{name}"))?
            .read_to_end(&mut content)?;
        if starts(&content, name, &trial) {
            all[at].content = content;
            return Ok(all);
        }
    }
    bail!("the program of the release {tag} does not start on this system: build it from source");
}

/// Downloads a program and puts it into `~/.local`. Returns what the user has to know.
pub fn install(
    paths: &Paths,
    manifest: &mut Manifest,
    id: &str,
    tell: &mut dyn FnMut(&str),
) -> Result<Vec<String>> {
    if id == SERVICE {
        tell("Setting up the manager session");
        if let Err(error) = run(paths, "cc-manager", &["manager", "setup", "--service"]) {
            // Without systemd, for one. Half of it may be there.
            let _ = run(paths, "cc-manager", &["manager", "service", "off"]);
            let _ = fs::remove_file(service_file(paths));
            return Err(error);
        }
        manifest.tools.insert(id.into(), Tool::default());
        return Ok(Vec::new());
    }
    let program = program(id)?;
    let tag = latest(program.repo)?;
    let mut notes = Vec::new();
    let there = manifest.tools.get(id);
    if there.is_some_and(|t| t.version == tag) && paths.bin().join(program.name).is_file() {
        if manifest.waiting.contains(id) {
            notes.extend(enter(paths, manifest, tell)?);
        }
        return Ok(notes);
    }
    tell(&format!("Downloading {} {tag}", program.title));
    let all = fetch(program, &tag, paths)?;
    let mut tool = Tool {
        version: tag,
        files: Vec::new(),
    };
    for file in &all {
        let to = paths.local.join(&file.path);
        files::write(&to, &file.content)?;
        if file.program {
            files::make_program(&to)?;
        }
        tool.files.push(paths.tilde(&to));
    }
    // What an older version had and this one has not.
    if let Some(old) = manifest.tools.insert(id.into(), tool.clone()) {
        for file in old.files.iter().filter(|f| !tool.files.contains(f)) {
            files::remove(&paths.expand(file), &paths.local)?;
        }
    }
    if id == MANAGER {
        notes.extend(tmux(tell));
    }
    if id == HW {
        notes.extend(enter(paths, manifest, tell)?);
    }
    if which(program.name).is_none() {
        notes.extend(crate::install::path_hint(paths));
    }
    Ok(notes)
}

/// Enters the plugin of cc-hw into Claude Code, now or when that is installed.
fn enter(
    paths: &Paths,
    manifest: &mut Manifest,
    tell: &mut dyn FnMut(&str),
) -> Result<Option<String>> {
    if plugins::claude(paths).is_none() {
        manifest.waiting.insert(HW.into());
        return Ok(Some(
            "cc-hw works when Claude Code is there: install it, then run `cc-multitool update`."
                .into(),
        ));
    }
    tell("Entering cc-hw into Claude Code");
    run(paths, "cc-hw", &["install", "--yes"])?;
    manifest.waiting.remove(HW);
    Ok(None)
}

/// Removes a program that was installed here.
pub fn remove(paths: &Paths, manifest: &mut Manifest, id: &str) -> Result<()> {
    manifest.waiting.remove(id);
    let Some(tool) = manifest.tools.get(id).cloned() else {
        // The service may have been set up by hand.
        if id == SERVICE {
            run(paths, "cc-manager", &["manager", "service", "off"])?;
        }
        return Ok(());
    };
    match id {
        SERVICE => {
            run(paths, "cc-manager", &["manager", "service", "off"])?;
            // Its rights and its skill; an older version may not know how.
            let _ = run(paths, "cc-manager", &["manager", "--clear"]);
        }
        HW => run(paths, "cc-hw", &["uninstall", "--yes"])?,
        _ => {}
    }
    for file in &tool.files {
        files::remove(&paths.expand(file), &paths.local)?;
    }
    manifest.tools.remove(id);
    Ok(())
}

fn run(paths: &Paths, name: &str, args: &[&str]) -> Result<()> {
    let program = found(paths, name).with_context(|| format!("{name} was not found"))?;
    // The programs look for each other and for Claude Code on the PATH.
    let mut dirs = vec![paths.bin()];
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    let done = Command::new(program)
        .args(args)
        .env("PATH", env::join_paths(dirs)?)
        .stdin(Stdio::null())
        .output()?;
    if !done.status.success() {
        let text = [done.stdout, done.stderr].concat();
        let text = String::from_utf8_lossy(&text);
        let last = text.trim().lines().last().unwrap_or("it failed");
        bail!(
            "{name} {}: {}",
            args.join(" "),
            crate::prefs::shortened(last, 300)
        );
    }
    Ok(())
}

/// The command that installs a package here.
fn package(name: &str) -> Option<Vec<String>> {
    let managers: [(&str, &[&str]); 8] = [
        ("pacman", &["-S", "--needed", "--noconfirm"]),
        ("apt-get", &["install", "-y"]),
        ("dnf", &["install", "-y"]),
        ("zypper", &["--non-interactive", "install"]),
        ("apk", &["add"]),
        ("xbps-install", &["-y"]),
        ("emerge", &["--noreplace"]),
        ("brew", &["install"]),
    ];
    let (program, args) = managers.iter().find(|(p, _)| which(p).is_some())?;
    let words = [*program].into_iter().chain(args.iter().copied());
    Some(words.chain([name]).map(str::to_string).collect())
}

#[cfg(unix)]
fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    // A file of this process belongs to its user.
    fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

#[cfg(not(unix))]
fn is_root() -> bool {
    false
}

fn quietly(words: &[String]) -> bool {
    Command::new(&words[0])
        .args(&words[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The version of tmux: `tmux 3.4`, `tmux next-3.6`.
fn tmux_version() -> Option<(u32, u32, u32)> {
    let out = Command::new("tmux").arg("-V").output().ok()?;
    plugins::numbers(&String::from_utf8_lossy(&out.stdout))
}

/// Installs tmux when it is missing or too old and nobody has to type a password for it.
fn tmux(tell: &mut dyn FnMut(&str)) -> Option<String> {
    let new_enough = || tmux_version().is_some_and(|v| v >= (3, 4, 0));
    if new_enough() {
        return None;
    }
    let Some(command) = package("tmux") else {
        return Some("CC Manager needs tmux 3.4 or newer: install it.".into());
    };
    let brew = command[0] == "brew";
    let sudo = ["sudo".to_string(), "-n".to_string()];
    let words = if brew || is_root() {
        Some(command.clone())
    } else if quietly(&[&sudo[..], &["true".to_string()]].concat()) {
        Some([&sudo[..], &command].concat())
    } else {
        None
    };
    if let Some(words) = words {
        tell("Installing tmux");
        quietly(&words);
        if new_enough() {
            return None;
        }
    }
    if let Some((a, b, _)) = tmux_version() {
        return Some(format!(
            "CC Manager needs tmux 3.4 or newer, and this system has {a}.{b}: install a newer one."
        ));
    }
    let sudo = if brew || is_root() { "" } else { "sudo " };
    Some(format!(
        "CC Manager needs tmux: run `{sudo}{}`.",
        command.join(" ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tarball(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (path, content) in files {
            let mut header = tar::Header::new_gnu();
            // Names a careful program would refuse to write.
            let name = path.as_bytes();
            header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name);
            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            out.append(&header, *content).unwrap();
        }
        let mut gz = out.into_inner().unwrap();
        gz.flush().unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn only_what_belongs_below_local_is_unpacked() {
        let all = unpack(&tarball(&[
            ("x-1/bin/x", b"program"),
            ("x-1/share/doc/x/README", b"doc"),
            ("x-1/README.md", b"no"),
            ("x-1/../../.bashrc", b"no"),
            ("x-1/bin/../../evil", b"no"),
        ]))
        .unwrap();
        let paths: Vec<&Path> = all.iter().map(|f| f.path.as_path()).collect();
        assert_eq!(paths, [Path::new("bin/x"), Path::new("share/doc/x/README")]);
        assert!(all[0].program && !all[1].program);
        assert!(unpack(&tarball(&[("x-1/README.md", b"no")])).is_err());
    }

    #[test]
    fn a_tag_is_a_version() {
        for (tag, valid) in [
            ("0.3.1", true),
            ("v1.0-rc.1", true),
            ("latest", false),
            ("1/../../x", false),
            ("", false),
        ] {
            assert_eq!(valid_tag(tag), valid, "{tag}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_does_not_start_is_seen() {
        let dir = files::testing::Dir::new();
        let trial = dir.0.join("trial");
        assert!(starts(b"#!/bin/sh\nexit 0\n", "x", &trial));
        assert!(!starts(b"#!/bin/sh\nexit 1\n", "x", &trial));
        assert!(!starts(b"#!/bin/sh\necho GLIBC >&2\n", "x", &trial));
        assert!(!starts(b"\x7fELF nonsense", "x", &trial));
        assert!(!trial.exists());
    }
}
