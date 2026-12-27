//! The way from what is installed to what is wanted: a plan, which is shown first and then
//! carried out. Before anything is changed, a backup is made of every file the plan touches.

use crate::{
    backup, catalog, claudemd,
    config::{self, Config},
    details, files,
    hooks::{self, Here, STATUS_LINE},
    items::{self, Item, Kind, readable_page},
    manifest::{self, Before, ClaudeMd, Manifest},
    paths::{NAME, Paths, which},
    plugins,
    prefs::{Load, Origin, Preference},
    settings,
    system::{Selection, System},
    tools,
};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    path::{Path, PathBuf},
};

/// What the user wants.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    pub on: Selection,
    pub config: Config,
    /// New files of the user: the id and the text.
    pub own: Vec<(String, String)>,
    /// The CLAUDE.md to begin with, when it is not the one on the disk.
    pub claude_md: Option<String>,
}

impl Wanted {
    /// All as it is now.
    pub fn now(system: &System) -> Wanted {
        Wanted {
            on: system.on.clone(),
            config: system.config.clone(),
            ..Wanted::default()
        }
    }
}

/// For the shells, below `~/.local/share`: they come along when the program is copied to `~/.local/bin`.
const COMPLETIONS: [(&str, &[u8]); 3] = [
    (
        "bash-completion/completions/cc-multitool",
        include_bytes!("../../../completions/cc-multitool.bash"),
    ),
    (
        "zsh/site-functions/_cc-multitool",
        include_bytes!("../../../completions/_cc-multitool"),
    ),
    (
        "fish/vendor_completions.d/cc-multitool.fish",
        include_bytes!("../../../completions/cc-multitool.fish"),
    ),
];

/// What to do when the shell does not find the programs in `~/.local/bin`.
pub fn path_hint(paths: &Paths) -> Option<String> {
    let bin = paths.bin();
    let listed = env::var_os("PATH").is_some_and(|path| env::split_paths(&path).any(|d| d == bin));
    (!listed).then(|| {
        if cfg!(windows) {
            format!(
                "{} is not on your PATH yet: add it in the system settings, under \"Edit environment variables for your account\".",
                bin.display()
            )
        } else {
            format!(
                "{} is not on your PATH yet: add `export PATH=\"$HOME/.local/bin:$PATH\"` to the profile of your shell.",
                paths.tilde(&bin)
            )
        }
    })
}

/// The program as hooks and status line call it.
#[derive(Clone, Debug)]
pub struct Program {
    pub path: PathBuf,
    /// It was started from somewhere it may not stay, and is copied to `path`.
    pub copy_from: Option<PathBuf>,
}

impl Program {
    pub fn here(paths: &Paths) -> Result<Program> {
        let exe = env::current_exe().context("the program does not know where it is")?;
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        // On the PATH, maybe through a link that stays the same when the version changes.
        if let Some(path) = which(NAME)
            && real(&path) == real(&exe)
        {
            return Ok(Program {
                path,
                copy_from: None,
            });
        }
        let path = paths.bin().join(if cfg!(windows) {
            format!("{NAME}.exe")
        } else {
            NAME.to_string()
        });
        let copy_from = (real(&path) != real(&exe)).then_some(exe);
        Ok(Program { path, copy_from })
    }

    fn command(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

/// What is to be in settings.json. It is worked out twice: for the plan, and again when it is written,
/// because Claude Code changes the file too.
#[derive(Clone, Debug, Default)]
struct SettingsWanted {
    program: String,
    /// The entry of the status line.
    line: Value,
    hooks: BTreeSet<String>,
    settings: BTreeSet<String>,
}

impl SettingsWanted {
    fn new(paths: &Paths, on: &Selection, program: &Program) -> SettingsWanted {
        let of = |kind: &str| -> BTreeSet<String> {
            on.keys()
                .filter_map(|id| id.strip_prefix(kind))
                .map(str::to_string)
                .collect()
        };
        SettingsWanted {
            line: settings::status_line(&program.command(), &paths.home),
            program: program.command(),
            hooks: of("hook/"),
            settings: of("setting/"),
        }
    }

    /// Changes the settings, and notes in `before` what was there.
    fn apply(&self, value: &mut Value, before: &mut BTreeMap<String, Before>) {
        settings::set_hooks(value, &self.program, &self.hooks);
        let line = self.line.clone();
        if self.hooks.contains(STATUS_LINE) {
            if !settings::status_line_on(value) {
                let old = value.get("statusLine").cloned();
                before.insert(
                    STATUS_LINE.into(),
                    old.map_or(Before::Absent, Before::Value),
                );
            }
            if value["statusLine"]["command"] != line["command"] {
                settings::set(value, "statusLine", line);
            }
        } else if settings::status_line_on(value) {
            match before.get(STATUS_LINE) {
                Some(Before::Value(old)) => settings::set(value, "statusLine", old.clone()),
                _ => settings::remove(value, "statusLine"),
            }
            before.remove(STATUS_LINE);
        }
        // First what goes, or a value that takes its place would be lost again.
        for setting in catalog::settings() {
            if !self.settings.contains(&setting.id) && settings::is_on(value, setting) {
                settings::turn_off(value, setting, before.get(&setting.id));
                before.remove(&setting.id);
            }
        }
        for setting in catalog::settings() {
            if self.settings.contains(&setting.id) && !settings::is_on(value, setting) {
                let old = settings::turn_on(value, setting);
                before.entry(setting.id.clone()).or_insert(old);
            }
        }
        // Changed by the user since: it is theirs now.
        before.retain(|id, _| self.settings.contains(id) || id == STATUS_LINE);
    }
}

/// What becomes of a plugin in Claude Code.
#[derive(Clone, Copy, Debug)]
enum To {
    On,
    /// The new version of one that is on.
    New,
    /// The last one takes the marketplace with it.
    Off {
        last: bool,
    },
}

#[derive(Clone, Debug)]
enum Act {
    Program(Program),
    /// Writes a file of the catalogue.
    Write {
        path: PathBuf,
        content: Vec<u8>,
        program: bool,
    },
    /// Writes a file that is the user's from then on.
    WriteOwn {
        path: PathBuf,
        content: String,
    },
    /// Removes a file that was written here, unless it was changed.
    Remove(PathBuf),
    /// Leaves a file to the user.
    Forget(PathBuf),
    Config(String),
    ClaudeMd {
        text: String,
        /// None: CLAUDE.md goes back to what it was without this program.
        state: Option<ClaudeMd>,
    },
    Settings(SettingsWanted),
    /// The end of an uninstallation: settings.json is as it was before.
    SettingsTidy,
    Trust(Config),
    Untrust,
    /// The entries that wait for Claude Code.
    Wait(BTreeSet<String>),
    Plugin {
        name: String,
        to: To,
    },
    Tool {
        id: String,
        on: bool,
    },
    /// Removes the state of this program; with `true` also the configuration and the backups.
    State(bool),
}

#[derive(Clone, Debug)]
pub struct Step {
    pub what: String,
    act: Act,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// What is shown: a heading and the lines below it.
    pub shown: Vec<(String, Vec<String>)>,
    /// What the user should know.
    pub notes: Vec<String>,
    pub steps: Vec<Step>,
    touched: BTreeSet<PathBuf>,
}

/// How a file of the catalogue stands to the one on the disk.
#[derive(Clone, Copy, PartialEq)]
enum Put {
    Same,
    New,
    Updated,
    /// Changed by the user, or theirs altogether.
    Kept,
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    fn step(&mut self, what: impl Into<String>, act: Act) {
        self.steps.push(Step {
            what: what.into(),
            act,
        });
    }

    fn show(&mut self, heading: &str, lines: Vec<String>) {
        if !lines.is_empty() {
            self.shown.push((heading.to_string(), lines));
        }
    }

    fn put(&mut self, system: &System, path: PathBuf, content: &[u8], program: bool) -> Put {
        let shown = system.paths.tilde(&path);
        let known = system.manifest.hash(&shown);
        let new = files::hash(content);
        let how = match files::hash_of(&path) {
            Some(now) if now == new => {
                if known == Some(&new) {
                    return Put::Same;
                }
                Put::Same
            }
            Some(now) if known != Some(&now) => return Put::Kept,
            Some(_) => Put::Updated,
            None => Put::New,
        };
        if how != Put::Same {
            self.touched.insert(path.clone());
        }
        self.step(
            format!("Writing {shown}"),
            Act::Write {
                path,
                content: content.to_vec(),
                program,
            },
        );
        how
    }

    /// Removes a file of ours. False when the user has changed it: then it stays.
    fn take(&mut self, system: &System, path: &Path) -> bool {
        let shown = system.paths.tilde(path);
        if path.exists() && !system.manifest.untouched(&system.paths, path) {
            self.step(format!("Leaving {shown}"), Act::Forget(path.to_path_buf()));
            return false;
        }
        self.touched.insert(path.to_path_buf());
        self.step(format!("Removing {shown}"), Act::Remove(path.to_path_buf()));
        true
    }
}

/// `3 new, 1 updated`; nothing when nothing changes.
fn counted(counts: &[(usize, &str)]) -> Option<String> {
    let parts: Vec<String> = counts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The titles of entries, by the page they are on.
fn by_page(items: &[Item], ids: &[&String]) -> Vec<String> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for item in items.iter().filter(|i| ids.contains(&&i.id)) {
        let page = readable_page(&item.page);
        match out.iter_mut().find(|(p, _)| *p == page) {
            Some((_, titles)) => titles.push(item.title.clone()),
            None => out.push((page, vec![item.title.clone()])),
        }
    }
    out.into_iter()
        .map(|(page, titles)| format!("{page}: {}", titles.join(", ")))
        .collect()
}

/// The files of a skill as they are to be.
fn skill_files(paths: &Paths, name: &str, config: &Config) -> Vec<(PathBuf, Vec<u8>)> {
    catalog::files_below(&format!("skills/{name}"))
        .into_iter()
        .map(|(file, content)| {
            let content = match std::str::from_utf8(content) {
                Ok(text) if file.ends_with(".md") => {
                    details::fill(text, &config.details).into_bytes()
                }
                _ => content.to_vec(),
            };
            (paths.skills().join(name).join(file), content)
        })
        .collect()
}

/// Works out what has to be done.
pub fn plan(system: &System, wanted: &Wanted, program: &Program) -> Result<Plan> {
    let paths = &system.paths;
    let mut plan = Plan::default();
    let mut lines = Vec::new();
    let items = items::all(paths, &wanted.config, &system.manifest);
    let mut prefs = system.preferences(&wanted.config);
    // A skill of the user's own with the same name is not ours to switch.
    let theirs = |id: &str| {
        id.starts_with("skill/") && items.iter().any(|i| i.id == id && i.blocked.is_some())
    };
    let mut on = wanted.on.clone();
    on.retain(|id, _| !theirs(id));

    // What changes for the user.
    let added: Vec<&String> = on
        .keys()
        .filter(|id| !system.on.contains_key(*id))
        .collect();
    let gone: Vec<&String> = system
        .on
        .keys()
        .filter(|id| !on.contains_key(*id))
        .collect();
    plan.show("Switched on", by_page(&items, &added));
    plan.show("Switched off", by_page(&items, &gone));
    let other_way: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let (new, old) = (on.get(&item.id)?, system.on.get(&item.id)?);
            let how = match (new, old) {
                (Some(Load::Always), Some(Load::OnDemand)) => "in every session",
                (Some(Load::OnDemand), Some(Load::Always)) => "only when needed",
                _ => return None,
            };
            Some(format!("{}: {how}", item.title))
        })
        .collect();
    plan.show("Loaded in another way", other_way);

    if let Some(from) = &program.copy_from {
        let same = files::hash_of(from) == files::hash_of(&program.path);
        if !same {
            plan.step(
                format!("Copying this program to {}", paths.tilde(&program.path)),
                Act::Program(program.clone()),
            );
            lines.push(format!("{}: this program", paths.tilde(&program.path)));
        }
        for (file, content) in COMPLETIONS.iter().filter(|_| !cfg!(windows)) {
            plan.put(system, paths.local.join("share").join(file), content, false);
        }
        if let Some(hint) = path_hint(paths) {
            plan.notes.push(hint);
        }
    }

    let old_config = files::read(&paths.config_toml()).unwrap_or_default();
    let new_config = config::updated(&old_config, &wanted.config)?;
    if new_config != old_config {
        plan.touched.insert(paths.config_toml());
        plan.step(
            format!("Writing {}", paths.tilde(&paths.config_toml())),
            Act::Config(new_config),
        );
        lines.push(format!(
            "{}: your details and numbers",
            paths.tilde(&paths.config_toml())
        ));
    }

    // The files of the preferences: all of them, whether they are on or not.
    let mut kept = Vec::new();
    let (mut new, mut updated, mut removed) = (0, 0, 0);
    let file_of = |id: &str| paths.claude_d().join(format!("{id}.md"));
    for pref in &prefs {
        let path = file_of(&pref.id);
        match pref.origin {
            Origin::Own => {}
            Origin::Changed => kept.push(paths.tilde(&path)),
            Origin::Catalogue if pref.empty() => {
                if path.exists() && plan.take(system, &path) {
                    removed += 1;
                }
            }
            Origin::Catalogue => {
                match plan.put(system, path.clone(), pref.text.as_bytes(), false) {
                    Put::Same => {}
                    Put::New => new += 1,
                    Put::Updated => updated += 1,
                    Put::Kept => kept.push(paths.tilde(&path)),
                }
            }
        }
    }
    // One this version no longer has: it goes, or becomes the user's when it is on.
    let known: BTreeSet<&str> = catalog::preferences()
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    for pref in prefs.iter().filter(|p| !known.contains(p.id.as_str())) {
        let path = file_of(&pref.id);
        if system.manifest.hash(&paths.tilde(&path)).is_none() {
            continue;
        }
        if on.contains_key(&pref.id) {
            plan.step(format!("Leaving {}", paths.tilde(&path)), Act::Forget(path));
        } else if plan.take(system, &path) {
            removed += 1;
        }
    }
    for (id, text) in &wanted.own {
        let path = file_of(id);
        plan.touched.insert(path.clone());
        plan.step(
            format!("Writing {}", paths.tilde(&path)),
            Act::WriteOwn {
                path,
                content: text.clone(),
            },
        );
        new += 1;
        prefs.retain(|p| p.id != *id);
        prefs.push(Preference::read(id, text, Origin::Own));
    }
    if let Some(counts) = counted(&[(new, "new"), (updated, "updated"), (removed, "removed")]) {
        lines.push(format!("{}: {counts}", paths.tilde(&paths.claude_d())));
    }

    // The skills.
    let (mut new, mut updated, mut removed) = (0, 0, 0);
    let mut right = BTreeSet::new();
    for name in catalog::skills() {
        if !on.contains_key(&format!("skill/{name}")) {
            continue;
        }
        for (path, content) in skill_files(paths, &name, &wanted.config) {
            right.insert(paths.tilde(&path));
            let program = content.starts_with(b"#!");
            match plan.put(system, path.clone(), &content, program) {
                Put::Same => {}
                Put::New => new += 1,
                Put::Updated => updated += 1,
                Put::Kept => kept.push(paths.tilde(&path)),
            }
        }
    }
    let skills = format!("{}/", paths.tilde(&paths.skills()));
    for file in system.manifest.files.keys() {
        if !file.starts_with(&skills) || right.contains(file) {
            continue;
        }
        if plan.take(system, &paths.expand(file)) {
            removed += 1;
        } else {
            plan.notes.push(format!(
                "{file} stays, because you have changed it: delete it yourself to switch the skill off."
            ));
        }
    }
    if let Some(counts) = counted(&[(new, "new"), (updated, "updated"), (removed, "removed")]) {
        lines.push(format!("{}: {counts}", paths.tilde(&paths.skills())));
    }
    if !kept.is_empty() {
        plan.notes.push(format!(
            "Left alone, because you have changed them: {}",
            kept.join(", ")
        ));
    }

    // The links.
    let old = system.claude_md.as_deref().unwrap_or("");
    let base = wanted.claude_md.as_deref().unwrap_or(old);
    let linked: Vec<(&Preference, Load)> = prefs
        .iter()
        .filter(|p| !p.empty())
        .filter_map(|p| Some((p, (*on.get(&p.id)?)?)))
        .collect();
    let edited = claudemd::edit(base, &linked, &paths.tilde(&paths.claude_d()))?;
    if edited.text != old {
        plan.touched.insert(paths.claude_md());
        let state = system.manifest.claude_md.clone().unwrap_or(ClaudeMd {
            created: system.claude_md.is_none(),
            separator: edited.separator.clone(),
        });
        plan.step(
            format!(
                "Linking the preferences in {}",
                paths.tilde(&paths.claude_md())
            ),
            Act::ClaudeMd {
                text: edited.text,
                state: Some(state),
            },
        );
        lines.push(format!(
            "{}: links to {} preferences",
            paths.tilde(&paths.claude_md()),
            linked.len()
        ));
    }
    if !edited.stuck.is_empty() {
        plan.notes.push(format!(
            "CLAUDE.md links these in the middle of a sentence of yours, so they stay on until you take the link out: {}",
            edited.stuck.join(", ")
        ));
    }
    if !system.broken.is_empty() {
        plan.notes.push(format!(
            "CLAUDE.md links files that are not there; those links go: {}",
            system.broken.join(", ")
        ));
    }

    // Hooks, status line and settings.
    let settings_wanted = SettingsWanted::new(paths, &on, program);
    let mut value = system.settings.clone();
    let mut before = system.manifest.settings.clone();
    settings_wanted.apply(&mut value, &mut before);
    if value != system.settings || before != system.manifest.settings {
        plan.touched.insert(paths.settings_json());
        plan.step(
            format!("Changing {}", paths.tilde(&paths.settings_json())),
            Act::Settings(settings_wanted.clone()),
        );
        lines.push(format!(
            "{}: hooks and settings",
            paths.tilde(&paths.settings_json())
        ));
    }
    if !settings_wanted.hooks.is_empty() {
        if system.settings["disableAllHooks"] == true {
            plan.notes.push(
                "settings.json switches all hooks off (disableAllHooks), so none of these will run."
                    .into(),
            );
        }
        let others = settings::other_hooks(&system.settings).len();
        if others > 0 && !added.is_empty() {
            plan.notes.push(format!(
                "settings.json has {others} other hooks. They stay; look whether one does the same."
            ));
        }
    }

    let trust = "hook/trust-projects";
    if on.contains_key(trust) {
        let here = Here {
            paths,
            config: &wanted.config,
        };
        let folders = hooks::untrusted_projects(&here)?;
        if !folders.is_empty() {
            plan.touched.insert(paths.claude_json.clone());
            plan.step("Trusting your projects", Act::Trust(wanted.config.clone()));
            lines.push(format!(
                "{}: {} trusted folders",
                paths.tilde(&paths.claude_json),
                folders.len()
            ));
        }
    } else if system.on.contains_key(trust) {
        plan.touched.insert(paths.claude_json.clone());
        plan.step("Asking about your projects again", Act::Untrust);
    }
    plan.show("Files", lines);

    commands(system, &on, &mut plan);

    // The programs come last: they need the network, and may take a while.
    let mut from_net = Vec::new();
    for item in items.iter().filter(|i| i.kind == Kind::Tool) {
        let (now, then) = (system.on.contains_key(&item.id), on.contains_key(&item.id));
        if now == then || item.blocked.is_some() {
            continue;
        }
        plan.step(
            if then {
                format!("Installing {}", item.title)
            } else {
                format!("Removing {}", item.title)
            },
            Act::Tool {
                id: item.id.clone(),
                on: then,
            },
        );
        if then && item.id != tools::SERVICE {
            from_net.push(format!("{}: the newest release, into ~/.local", item.title));
        }
    }
    plan.show("Downloads from GitHub", from_net);
    Ok(plan)
}

/// Everything as it is, in the version of this program; the programs in their newest one.
pub fn update(system: &System, program: &Program) -> Result<Plan> {
    let mut plan = plan(system, &Wanted::now(system), program)?;
    for item in system.items.iter().filter(|i| i.kind == Kind::Tool) {
        if item.id != tools::SERVICE && system.manifest.tools.contains_key(&item.id) {
            plan.step(
                format!("Looking for a new version of {}", item.title),
                Act::Tool {
                    id: item.id.clone(),
                    on: true,
                },
            );
        }
    }
    Ok(plan)
}

/// The plugins: commands such as /info, and what works without being called.
fn commands(system: &System, on: &Selection, plan: &mut Plan) {
    let names = catalog::commands();
    let id = |name: &str| format!("command/{name}");
    let names = || names.iter().map(String::as_str);
    let now: Vec<&str> = names()
        .filter(|n| plugins::is_on(&system.settings, n))
        .collect();
    let then: Vec<&str> = names().filter(|n| on.contains_key(&id(n))).collect();
    let new: Vec<&str> = then.iter().copied().filter(|n| !now.contains(n)).collect();
    // Claude Code itself enters them. When it is not there yet or too old, they wait for the next update.
    let absent = !new.is_empty() && plugins::claude(&system.paths).is_none();
    let have = match new.is_empty() {
        true => None,
        false => plugins::version(&system.paths),
    };
    let needs = |name: &str| plugins::about(name).needs;
    let (later, new): (Vec<&str>, Vec<&str>) = new
        .into_iter()
        .partition(|n| absent || have.is_some_and(|have| have < needs(n)));
    let titles: Vec<String> = later.iter().map(|n| plugins::about(n).title).collect();
    let titles = titles.join(" and ");
    if absent {
        plan.notes.push(format!(
            "Claude Code was not found. When it is installed, run `{NAME} update`: it adds {titles}."
        ));
    } else if let Some((a, b, c)) = later.iter().map(|n| needs(n)).max() {
        plan.notes.push(format!(
            "Claude Code is too old for {titles}: {a}.{b}.{c} is needed. Run `claude update`, then `{NAME} update`."
        ));
    }
    let mut waiting = system.manifest.waiting.clone();
    waiting.retain(|w| !w.starts_with("command/"));
    waiting.extend(later.iter().map(|n| id(n)));
    if waiting != system.manifest.waiting {
        plan.step("Noting what waits for Claude Code", Act::Wait(waiting));
    }
    if !then.is_empty() && !(now.is_empty() && new.is_empty()) {
        for (path, content) in plugins::files(&system.paths) {
            plan.put(system, path, content, false);
        }
    }
    let step = |plan: &mut Plan, what: String, name: &str, to: To| {
        let name = name.to_string();
        plan.step(what, Act::Plugin { name, to });
    };
    for name in &new {
        plan.touched.insert(system.paths.settings_json());
        let what = format!("Adding the plugin {name} to Claude Code");
        step(plan, what, name, To::On);
    }
    // Claude Code works with a copy of its own.
    for name in now.iter().filter(|n| then.contains(n)) {
        let copied = plugins::copied(&system.paths, name);
        if copied.is_some_and(|version| version != plugins::about(name).version) {
            let what = format!("Updating the plugin {name} in Claude Code");
            step(plan, what, name, To::New);
        }
    }
    let off: Vec<_> = now.iter().filter(|n| !then.contains(n)).collect();
    for (n, name) in off.iter().enumerate() {
        plan.touched.insert(system.paths.settings_json());
        let last = then.is_empty() && n + 1 == off.len();
        let what = format!("Taking the plugin {name} out of Claude Code");
        step(plan, what, name, To::Off { last });
    }
    if then.is_empty() {
        for (path, _) in plugins::files(&system.paths) {
            if system.manifest.hash(&system.paths.tilde(&path)).is_some() {
                plan.take(system, &path);
            }
        }
    }
}

/// Everything this program has put on the computer goes. The programs only with `tools`, the
/// configuration and the backups only with `purge`.
pub fn uninstall(system: &System, tools: bool, purge: bool) -> Result<Plan> {
    let paths = &system.paths;
    let mut plan = Plan::default();
    let mut lines = Vec::new();
    let program = Program {
        path: PathBuf::new(),
        copy_from: None,
    };

    // The user's own preferences stay, and stay in force: their links work without this program.
    let stays = |p: &Preference| {
        p.origin != Origin::Catalogue
            || !system
                .manifest
                .untouched(paths, &paths.claude_d().join(format!("{}.md", p.id)))
    };
    let prefs = system.preferences(&system.config);
    if let Some(old) = &system.claude_md {
        let state = system.manifest.claude_md.clone().unwrap_or_default();
        let mut text = claudemd::without_block(old, &state.separator)?;
        let left = claudemd::links(&text);
        let mut links = String::new();
        for pref in prefs
            .iter()
            .filter(|p| stays(p) && !left.contains_key(&p.id))
        {
            match system.on.get(&pref.id) {
                Some(Some(Load::Always)) => {
                    links.push_str(&format!("@claude.d/{}.md\n", pref.id.replace(' ', "\\ ")));
                }
                Some(Some(Load::OnDemand)) => links.push_str(&format!(
                    "- `{}/{}.md`: read it before such work: {}\n",
                    paths.tilde(&paths.claude_d()),
                    pref.id,
                    pref.occasion()
                )),
                _ => {}
            }
        }
        if !links.is_empty() {
            if !text.is_empty() {
                text.push_str(if text.ends_with('\n') { "\n" } else { "\n\n" });
            }
            text.push_str(&links);
            plan.notes
                .push("Your own preferences stay in claude.d, linked in CLAUDE.md.".into());
        }
        if text != *old {
            plan.touched.insert(paths.claude_md());
            plan.step(
                format!(
                    "Taking the links out of {}",
                    paths.tilde(&paths.claude_md())
                ),
                Act::ClaudeMd { text, state: None },
            );
            lines.push(format!(
                "{}: without the links",
                paths.tilde(&paths.claude_md())
            ));
        }
    }

    let mut value = system.settings.clone();
    // A setting the user made without this program stays.
    let theirs: BTreeSet<String> = system
        .on
        .keys()
        .filter_map(|id| id.strip_prefix("setting/"))
        .filter(|id| !system.manifest.settings.contains_key(*id))
        .map(str::to_string)
        .collect();
    let wanted = SettingsWanted {
        settings: theirs,
        ..SettingsWanted::new(paths, &Selection::new(), &program)
    };
    wanted.apply(&mut value, &mut system.manifest.settings.clone());
    if value != system.settings {
        plan.touched.insert(paths.settings_json());
        plan.step(
            format!("Changing {}", paths.tilde(&paths.settings_json())),
            Act::Settings(wanted),
        );
        lines.push(format!(
            "{}: without the hooks and settings",
            paths.tilde(&paths.settings_json())
        ));
    }
    if system.on.contains_key("hook/trust-projects") {
        plan.touched.insert(paths.claude_json.clone());
        plan.step("Asking about your projects again", Act::Untrust);
    }

    commands(system, &Selection::new(), &mut plan);

    let mut removed = 0;
    let mut kept = Vec::new();
    let share = paths.local.join("share");
    let completions: Vec<PathBuf> = COMPLETIONS
        .iter()
        .map(|(file, _)| share.join(file))
        .collect();
    for file in system.manifest.files.keys() {
        let path = paths.expand(file);
        if path.starts_with(plugins::dir(paths))
            || path.starts_with(paths.bin())
            || completions.contains(&path)
        {
            continue;
        }
        if plan.take(system, &path) {
            removed += 1;
        } else {
            kept.push(file.clone());
        }
    }
    if removed > 0 {
        lines.push(format!("{removed} files of preferences and skills removed"));
    }
    if !kept.is_empty() {
        plan.notes.push(format!(
            "These stay, because you have changed them: {}",
            kept.join(", ")
        ));
    }

    for item in system.items.iter().filter(|i| i.kind == Kind::Tool).rev() {
        if !system.manifest.tools.contains_key(&item.id) {
            continue;
        }
        if tools {
            plan.step(
                format!("Removing {}", item.title),
                Act::Tool {
                    id: item.id.clone(),
                    on: false,
                },
            );
            lines.push(format!("{}: removed", item.title));
        } else {
            plan.notes.push(format!(
                "{} stays. `{NAME} uninstall --tools` removes it too.",
                item.title
            ));
        }
    }
    for file in system.manifest.files.keys() {
        let path = paths.expand(file);
        if path.starts_with(paths.bin()) {
            plan.take(system, &path);
            lines.push(format!("{file}: this program"));
        } else if completions.contains(&path) {
            plan.take(system, &path);
        }
    }
    // After cc-hw, which has entries of its own there.
    plan.step("Looking at settings.json once more", Act::SettingsTidy);
    plan.step("Removing what this program remembers", Act::State(purge));
    if purge {
        lines.push(format!(
            "{} and all backups",
            paths.tilde(&paths.config_toml())
        ));
    } else {
        plan.notes.push(format!(
            "{} and the backups in {} stay. `{NAME} uninstall --purge` removes them too.",
            paths.tilde(&paths.config_toml()),
            paths.tilde(&paths.state.join("backups"))
        ));
    }
    plan.show("Goes", lines);
    Ok(plan)
}

#[derive(Debug, Default)]
pub struct Report {
    pub backup: Option<String>,
    pub failed: Vec<String>,
    pub notes: Vec<String>,
}

/// Carries a plan out. A step that fails does not stop the others.
pub fn run(paths: &Paths, plan: &Plan, tell: &mut dyn FnMut(&str)) -> Result<Report> {
    let mut report = Report {
        notes: plan.notes.clone(),
        ..Report::default()
    };
    if plan.is_empty() {
        return Ok(report);
    }
    let missing = missing_directories(paths);
    fs::create_dir_all(&paths.state)
        .with_context(|| format!("cannot make {}", paths.state.display()))?;
    let lock = File::create(paths.state.join("lock"))?;
    lock.lock()?;
    if !plan.touched.is_empty() {
        tell("Making a backup");
        report.backup = Some(backup::make(paths, &plan.touched)?);
    }
    let mut manifest = Manifest::load(paths);
    manifest.directories.extend(missing);
    for step in &plan.steps {
        tell(&step.what);
        match act(paths, &mut manifest, &step.act, tell) {
            Ok(notes) => {
                for note in notes {
                    if !report.notes.contains(&note) {
                        report.notes.push(note);
                    }
                }
            }
            Err(error) => report.failed.push(format!("{}: {error:#}", step.what)),
        }
        if !matches!(step.act, Act::State(_)) {
            manifest.save(paths)?;
        }
    }
    Ok(report)
}

/// The directories this program puts things into, and those above them, that are not there yet.
fn missing_directories(paths: &Paths) -> BTreeSet<String> {
    let used = [
        &paths.claude,
        &paths.config,
        &paths.state,
        &paths.data,
        &paths.cache,
        &paths.bin(),
        &paths.local.join("share"),
        &tools::services(paths),
    ];
    used.iter()
        .flat_map(|dir| dir.ancestors())
        .filter(|dir| dir.starts_with(&paths.home) && !dir.exists())
        .map(|dir| paths.tilde(dir))
        .collect()
}

fn act(
    paths: &Paths,
    manifest: &mut Manifest,
    act: &Act,
    tell: &mut dyn FnMut(&str),
) -> Result<Vec<String>> {
    match act {
        Act::Program(program) => {
            let from = program.copy_from.as_ref().context("nothing to copy")?;
            // A running program cannot be written to, but it can be replaced.
            manifest.write(paths, &program.path, &fs::read(from)?)?;
            files::make_program(&program.path)?;
        }
        Act::Write {
            path,
            content,
            program,
        } => {
            manifest.write(paths, path, content)?;
            if *program {
                files::make_program(path)?;
            }
        }
        Act::WriteOwn { path, content } => {
            files::write(path, content.as_bytes())?;
        }
        Act::Remove(path) => {
            manifest.remove(paths, path)?;
        }
        Act::Forget(path) => {
            manifest.files.remove(&paths.tilde(path));
        }
        Act::Config(text) => {
            files::write(&paths.config_toml(), text.as_bytes())?;
        }
        Act::ClaudeMd { text, state } => {
            let path = paths.claude_md();
            if let Some(old) = files::read(&path)
                && manifest.claude_md.is_none()
            {
                manifest::keep_original(paths, "CLAUDE.md", &old)?;
            }
            let created = manifest.claude_md.as_ref().is_some_and(|c| c.created);
            if state.is_none() && created && text.trim().is_empty() {
                files::remove(&path, &paths.claude)?;
            } else {
                files::write(&path, text.as_bytes())?;
            }
            manifest.claude_md = state.clone();
        }
        Act::Settings(wanted) => {
            let path = paths.settings_json();
            let (mut value, text) = settings::load(&path)?;
            match &text {
                Some(text) => manifest::keep_original(paths, "settings.json", text)?,
                None => manifest.settings_created = true,
            }
            wanted.apply(&mut value, &mut manifest.settings);
            files::write(&path, settings::text(&value).as_bytes())?;
        }
        Act::SettingsTidy => tidy(paths, manifest)?,
        Act::Trust(config) => {
            hooks::trust_projects(&Here { paths, config })?;
        }
        Act::Untrust => hooks::untrust_projects(paths)?,
        Act::Wait(ids) => manifest.waiting = ids.clone(),
        Act::Plugin { name, to } => {
            // Claude Code makes a settings.json when there is none.
            if !paths.settings_json().exists() {
                manifest.settings_created = true;
            }
            match to {
                To::On => {
                    plugins::add(paths, name)?;
                    manifest.waiting.remove(&format!("command/{name}"));
                }
                To::New => plugins::renew(paths, name)?,
                To::Off { last } => plugins::remove(paths, name, *last)?,
            }
        }
        Act::Tool { id, on } => {
            if *on {
                return tools::install(paths, manifest, id, tell);
            }
            tools::remove(paths, manifest, id)?;
        }
        Act::State(purge) => {
            for name in [
                "cleaned",
                "mcp-servers.json",
                "errors.log",
                "errors.old.log",
            ] {
                let _ = fs::remove_file(paths.state.join(name));
            }
            let _ = fs::remove_dir_all(paths.state.join("original"));
            let _ = fs::remove_dir_all(paths.sessions());
            let _ = fs::remove_dir_all(paths.cache.join(NAME));
            let _ = fs::remove_file(paths.state.join("lock"));
            if *purge {
                let _ = fs::remove_dir_all(paths.state.join("backups"));
                let above = paths.config.parent().unwrap_or(&paths.home);
                files::remove(&paths.config_toml(), above)?;
            }
            // What is needed to remove the rest another time.
            let mut rest = Manifest {
                tools: std::mem::take(&mut manifest.tools),
                directories: std::mem::take(&mut manifest.directories),
                ..Manifest::default()
            };
            if *purge && rest.tools.is_empty() {
                let _ = fs::remove_file(paths.state.join("manifest.json"));
            } else {
                rest.save(paths)?;
            }
            // These go only when they are empty, the deepest first.
            let _ = fs::remove_dir(&paths.data);
            let _ = fs::remove_dir(&paths.state);
            for dir in rest.directories.iter().rev() {
                let _ = fs::remove_dir(paths.expand(dir));
            }
        }
    }
    Ok(Vec::new())
}

/// The last look at settings.json: what Claude Code left behind of the commands goes, and when all is
/// as it was, the file is the old one again, byte for byte.
fn tidy(paths: &Paths, manifest: &mut Manifest) -> Result<()> {
    let path = paths.settings_json();
    let (mut value, Some(_)) = settings::load(&path)? else {
        return Ok(());
    };
    let original = manifest::original(paths, "settings.json");
    let old: Value = original
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_else(|| json!({}));
    for key in ["enabledPlugins", "extraKnownMarketplaces"] {
        if value[key].as_object().is_some_and(|o| o.is_empty()) && old.get(key).is_none() {
            settings::remove(&mut value, key);
        }
    }
    if settings::same(&value, &json!({})) && manifest.settings_created {
        files::remove(&path, &paths.claude)?;
    } else if let Some(original) = original.filter(|_| settings::same(&value, &old)) {
        files::write(&path, original.as_bytes())?;
    } else if settings::load(&path)?.0 != value {
        files::write(&path, settings::text(&value).as_bytes())?;
    }
    manifest.settings_created = false;
    Ok(())
}

/// The plan that takes the sections of CLAUDE.md apart into files that can be switched.
pub fn split(system: &System, program: &Program) -> Result<Plan> {
    let old = system
        .claude_md
        .as_deref()
        .context("there is no CLAUDE.md yet")?;
    let (rest, sections) = claudemd::split(old)?;
    let mut wanted = Wanted::now(system);
    for section in sections {
        let mut id = section.id.clone();
        let mut n = 2;
        while system.paths.claude_d().join(format!("{id}.md")).exists() {
            id = format!("{}-{n}", section.id);
            n += 1;
        }
        wanted.on.insert(id.clone(), Some(Load::Always));
        wanted.own.push((id, section.text));
    }
    if wanted.own.is_empty() {
        return Ok(Plan::default());
    }
    wanted.claude_md = Some(rest);
    plan(system, &wanted, program)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::testing::Dir;

    /// A computer: a home directory with what is in `files`.
    struct Computer {
        dir: Dir,
        paths: Paths,
    }

    impl Computer {
        fn new(files: &[(&str, &str)]) -> Computer {
            let dir = Dir::new();
            let mut paths = Paths::of(dir.0.join("home"), None);
            paths.cache = paths.home.join(".cache");
            paths.state = paths.home.join(".local/state/cc-multitool");
            paths.config = paths.home.join(".config/cc-multitool");
            paths.data = paths.home.join(".local/share/cc-multitool");
            fs::create_dir_all(&paths.home).unwrap();
            let computer = Computer { dir, paths };
            for (path, text) in files {
                files::write(&computer.paths.home.join(path), text.as_bytes()).unwrap();
            }
            computer
        }

        fn system(&self) -> System {
            System::load(&self.paths).unwrap()
        }

        fn program(&self) -> Program {
            Program {
                path: "/usr/bin/cc-multitool".into(),
                copy_from: None,
            }
        }

        fn run(&self, plan: &Plan) -> Report {
            let report = run(&self.paths, plan, &mut |_| {}).unwrap();
            assert_eq!(report.failed, Vec::<String>::new());
            report
        }

        /// Switches things on (`x`) and off (`-x`).
        fn switch(&self, ids: &[&str]) -> Report {
            let system = self.system();
            let mut wanted = Wanted::now(&system);
            for id in ids {
                match id.strip_prefix('-') {
                    Some(id) => crate::system::turn_off(&mut wanted.on, &system.items, id),
                    None => {
                        crate::system::turn_on(&mut wanted.on, &system.items, id, None);
                    }
                }
            }
            self.run(&plan(&system, &wanted, &self.program()).unwrap())
        }

        /// Every file, by its path.
        fn all(&self) -> BTreeMap<String, String> {
            fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
                for entry in fs::read_dir(dir).unwrap().flatten() {
                    if entry.path().is_dir() {
                        walk(&entry.path(), out);
                    } else {
                        out.push(entry.path());
                    }
                }
            }
            let mut files = Vec::new();
            walk(&self.dir.0, &mut files);
            files
                .iter()
                .map(|f| (self.paths.tilde(f), files::read(f).unwrap_or_default()))
                .collect()
        }

        fn read(&self, path: &str) -> String {
            files::read(&self.paths.home.join(path)).unwrap_or_default()
        }
    }

    /// Something of every kind that needs neither Claude Code nor the network.
    fn some() -> Vec<String> {
        let mut out: Vec<String> = catalog::preferences()
            .iter()
            .filter(|(_, text)| details::missing(text, &Default::default()).is_empty())
            .take(3)
            .map(|(id, _)| id.clone())
            .collect();
        out.extend(["hook/usage-week".into(), "hook/statusline".into()]);
        out.extend(
            catalog::settings()
                .iter()
                .take(1)
                .map(|s| format!("setting/{}", s.id)),
        );
        out.extend(
            catalog::skills()
                .iter()
                .take(1)
                .map(|s| format!("skill/{s}")),
        );
        out
    }

    #[test]
    fn what_is_installed_is_gone_again_byte_for_byte() {
        let odd = "{\n    \"model\": \"opus\",\n  \"hooks\": {\"Stop\": []},\n\"z\": 1}";
        for files in [
            vec![],
            vec![
                (".claude/CLAUDE.md", "# Mine\n\n- a rule"),
                (".claude/settings.json", odd),
                (".claude/skills/own/SKILL.md", "x"),
                (".bashrc", "y"),
            ],
        ] {
            let computer = Computer::new(&files);
            let before = computer.all();
            let ids = some();
            computer.switch(&ids.iter().map(String::as_str).collect::<Vec<_>>());
            let system = computer.system();
            for id in &ids {
                assert!(system.on.contains_key(id), "{id}");
            }
            // The same again changes nothing.
            let again = plan(&system, &Wanted::now(&system), &computer.program()).unwrap();
            assert!(again.is_empty(), "{:?}", again.steps);
            computer.switch(&[&format!("-{}", ids[0]), "-hook/statusline"]);
            assert!(!computer.system().on.contains_key(&ids[0]));
            assert!(before.len() < computer.all().len());
            computer.run(&uninstall(&computer.system(), false, true).unwrap());
            assert_eq!(computer.all(), before);
        }
    }

    #[test]
    fn a_file_the_user_has_changed_is_theirs() {
        let computer = Computer::new(&[]);
        let id = catalog::preferences()[0].0.clone();
        computer.switch(&[&id]);
        let file = format!(".claude/claude.d/{id}.md");
        let path = computer.paths.home.join(&file);
        fs::write(&path, "- my own words\n").unwrap();
        let system = computer.system();
        let now = plan(&system, &Wanted::now(&system), &computer.program()).unwrap();
        assert!(now.is_empty() && now.notes[0].contains(&id));
        computer.run(&uninstall(&system, false, true).unwrap());
        assert_eq!(computer.read(&file), "- my own words\n");
        assert_eq!(
            computer.read(".claude/CLAUDE.md"),
            format!("@claude.d/{id}.md\n")
        );
    }

    #[test]
    fn a_claude_md_is_split_and_every_word_is_still_there() {
        let text = "# Rules\n\nFirst this.\n\n## 1. Output\n- short\n\n## Git\n- push\n";
        let computer = Computer::new(&[(".claude/CLAUDE.md", text)]);
        computer.run(&split(&computer.system(), &computer.program()).unwrap());
        assert_eq!(
            computer.read(".claude/claude.d/own/output.md"),
            "# Output\n- short\n"
        );
        let new = computer.read(".claude/CLAUDE.md");
        assert!(new.starts_with("# Rules\n\nFirst this.\n\n<!-- cc-multitool"));
        let system = computer.system();
        assert_eq!(system.on["own/output"], Some(Load::Always));
        assert_eq!(system.on["own/git"], Some(Load::Always));
        computer.switch(&["-own/git"]);
        assert!(!computer.read(".claude/CLAUDE.md").contains("own/git"));
        assert!(!computer.read(".claude/claude.d/own/git.md").is_empty());
        // One step back is the backup from before it.
        let names = backup::list(&computer.paths);
        backup::restore(&computer.paths, Some(&names[0])).unwrap();
        assert_eq!(computer.read(".claude/CLAUDE.md"), text);
    }

    #[test]
    fn a_status_line_of_the_user_comes_back() {
        let old = r#"{"statusLine": {"type": "command", "command": "~/mine.sh", "padding": 1}}"#;
        let computer = Computer::new(&[(".claude/settings.json", old)]);
        computer.switch(&["hook/statusline"]);
        assert!(
            computer
                .read(".claude/settings.json")
                .contains("cc-multitool statusline")
        );
        computer.switch(&["-hook/statusline"]);
        let (now, _) = settings::load(&computer.paths.settings_json()).unwrap();
        assert_eq!(now, serde_json::from_str::<Value>(old).unwrap());
    }

    #[test]
    fn nothing_is_changed_when_a_file_is_not_valid() {
        let computer = Computer::new(&[(".claude/settings.json", "{ oops")]);
        assert!(System::load(&computer.paths).is_err());
        let computer = Computer::new(&[(
            ".claude/CLAUDE.md",
            "<!-- cc-multitool: start -->\n@claude.d/x.md\n",
        )]);
        let system = computer.system();
        assert!(plan(&system, &Wanted::now(&system), &computer.program()).is_err());
    }

    #[test]
    fn a_profile_keeps_what_the_user_has_made() {
        let setting = &catalog::settings()[0];
        let mut settings = json!({});
        settings::turn_on(&mut settings, setting);
        let computer = Computer::new(&[
            (".claude/settings.json", &settings.to_string()),
            (".claude/claude.d/own/x.md", "- mine\n"),
            (".claude/CLAUDE.md", "@claude.d/own/x.md\n"),
        ]);
        let system = computer.system();
        let empty = crate::profile::Profile::default();
        // The programs of the computer the tests run on are found too.
        let ids = |on: Selection| -> Vec<String> {
            on.into_keys()
                .filter(|id| !id.starts_with("tool/"))
                .collect()
        };
        let (on, _, left_out) = system.with_profile(&empty).unwrap();
        let theirs = format!("setting/{}", setting.id);
        assert_eq!(ids(on), ["own/x", &theirs]);
        assert!(left_out.is_empty());
        // What this program has switched on goes with a profile without it.
        let id = &catalog::preferences()[0].0;
        computer.switch(&[id, "hook/usage-week"]);
        let (on, _, _) = computer.system().with_profile(&empty).unwrap();
        assert_eq!(ids(on), ["own/x", &theirs]);
    }
}
