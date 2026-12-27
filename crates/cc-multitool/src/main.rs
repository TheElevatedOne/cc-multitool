//! The command line. Without a command the menu opens.

mod fmt;
mod tui;

use anyhow::{Context, Result, bail};
use cc_multitool_core::{
    backup, catalog,
    config::Config,
    details, doctor, guess,
    hooks::{self, Answer, Call, Here},
    install::{self, Plan, Program, Wanted},
    items::{self, Kind},
    paths::Paths,
    prefs::{self, Load},
    profile::{self, Profile},
    prompts, statusline,
    system::{self, System},
    usage,
};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};
use std::{
    io::{IsTerminal, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "cc-multitool",
    version,
    about = "Installer for a way to use Claude Code",
    after_help = "Without a command the menu opens."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Install a profile without the menu
    Install {
        /// One of the profiles that `list profiles` shows
        #[arg(short, long, conflicts_with = "config")]
        profile: Option<String>,
        /// A file made with "Save configuration" or with `save`
        #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        config: Option<PathBuf>,
        /// Fill in one of your details, such as projects_dir=~/projects; can be given several times
        #[arg(long = "set", value_name = "KEY=VALUE")]
        set: Vec<String>,
        #[command(flatten)]
        ask: Ask,
    },
    /// List what there is and what is on
    #[command(visible_alias = "ls")]
    List {
        /// A page such as `languages`, or `profiles`, `details`, `backups`
        page: Option<String>,
        /// Only what is on
        #[arg(long)]
        on: bool,
    },
    /// Print what an entry says
    Show {
        /// Its id, as `list` prints it
        id: String,
    },
    /// Switch entries on
    Enable {
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
        /// Load a preference in every session
        #[arg(long, conflicts_with = "on_demand")]
        always: bool,
        /// Load a preference only when it is needed
        #[arg(long)]
        on_demand: bool,
        #[command(flatten)]
        ask: Ask,
    },
    /// Switch entries off
    Disable {
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
        #[command(flatten)]
        ask: Ask,
    },
    /// Fill in one of your details: `set projects_dir ~/projects`
    Set {
        /// `cc-multitool list details` shows them
        key: String,
        /// An empty text clears it
        value: String,
        /// Add to what is there, after a comma
        #[arg(long)]
        add: bool,
        #[command(flatten)]
        ask: Ask,
    },
    /// Write a new preference and switch it on
    New {
        /// The folder and the name: `git/signed-commits`. A new folder is a new page
        id: String,
        /// What it says, in markdown; without it the text is read from the standard input
        #[arg(short = 'm', long)]
        text: Option<String>,
        /// Its name in the menu
        #[arg(short, long)]
        title: Option<String>,
        /// The work it is for; it is then loaded only before such work
        #[arg(short, long)]
        when: Option<String>,
        /// Files that show that such work has begun: "*.rs, Cargo.toml"
        #[arg(short, long)]
        paths: Option<String>,
        /// Replace a file that is there already
        #[arg(long)]
        replace: bool,
    },
    /// Take the sections of your CLAUDE.md apart into files that can be switched on and off
    Split {
        #[command(flatten)]
        ask: Ask,
    },
    /// Save what is on, your details and numbers to a file for another computer
    Save {
        #[arg(value_hint = ValueHint::FilePath)]
        file: PathBuf,
    },
    /// List what you have asked Claude for in all projects
    Prompts {
        /// Only since a day: 2026-01-31, or the last days: 30
        #[arg(short, long)]
        since: Option<String>,
        /// Only of projects whose path contains this
        #[arg(short, long)]
        project: Option<String>,
        /// What comes up again and again, instead of all of them
        #[arg(short, long)]
        repeats: bool,
    },
    /// Show how much of the usage limits is used
    Usage {
        /// Ask Claude's usage endpoint first
        #[arg(long)]
        ask: bool,
    },
    /// Look for what keeps the installation from working
    Doctor,
    /// Bring everything that is installed to the version of this program
    Update {
        #[command(flatten)]
        ask: Ask,
    },
    /// Put files back from a backup; every change makes one
    Restore {
        /// Its name, as `list backups` prints it; without one the newest
        name: Option<String>,
    },
    /// Remove everything this program has installed
    Uninstall {
        /// CC Manager and cc-hw too
        #[arg(long)]
        tools: bool,
        /// Your details, the configuration and the backups too
        #[arg(long)]
        purge: bool,
        #[command(flatten)]
        ask: Ask,
    },
    /// Print a shell completion script
    Completions { shell: Target },
    /// Draw the status line of Claude Code
    #[command(hide = true)]
    Statusline,
    /// Answer a hook of Claude Code
    #[command(hide = true)]
    Hook { id: String, args: Vec<String> },
}

#[derive(clap::Args, Clone, Copy)]
struct Ask {
    /// Do it without asking
    #[arg(short, long)]
    yes: bool,
    /// Only show what would be done
    #[arg(short = 'n', long)]
    dry_run: bool,
}

const SURE: Ask = Ask {
    yes: true,
    dry_run: false,
};

#[derive(Clone, Copy, ValueEnum)]
enum Target {
    Bash,
    Zsh,
    Fish,
    #[value(name = "powershell")]
    PowerShell,
}

fn main() -> ExitCode {
    // `cc-multitool list | head` ends quietly, like every other program.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    // Claude Code runs these many times an hour: they start without the parser, and an error
    // must not get into its way.
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("hook") if args.len() > 1 => return hook(&args[1], &args[2..]),
        Some("statusline") if args.len() == 1 => return status_line(),
        _ => {}
    }
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("cc-multitool: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn stdin() -> String {
    let mut bytes = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

fn hook(id: &str, args: &[String]) -> ExitCode {
    let paths = Paths::new();
    let answer = Call::parse(&stdin()).and_then(|call| {
        let config = Config::load_or_default(&paths);
        let here = Here {
            paths: &paths,
            config: &config,
        };
        Ok((hooks::run(&here, id, args, &call)?, call.event))
    });
    match answer {
        Ok((Answer::Wake(text), _)) => {
            eprintln!("{text}");
            ExitCode::from(2)
        }
        Ok((answer, event)) => {
            if let Some(text) = hooks::output(&event, &answer) {
                let _ = writeln!(std::io::stdout(), "{text}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            hooks::log(&paths, id, &error);
            ExitCode::SUCCESS
        }
    }
}

fn status_line() -> ExitCode {
    let paths = Paths::new();
    let config = Config::load_or_default(&paths);
    let data = serde_json::from_str(&stdin()).unwrap_or_default();
    let _ = writeln!(
        std::io::stdout(),
        "{}",
        statusline::draw(&paths, &config, &data)
    );
    usage::ask_in_background(&paths, &config);
    ExitCode::SUCCESS
}

fn run(cli: Cli) -> Result<ExitCode> {
    let paths = Paths::new();
    let load = || System::load(&paths);
    let program = || Program::here(&paths);
    match cli.command {
        None => {
            if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
                bail!(
                    "the menu needs a terminal. Without one: `cc-multitool install --profile recommended --yes`, or `cc-multitool --help`"
                );
            }
            tui::run(&paths)
        }
        Some(Cmd::Install {
            profile,
            config,
            set,
            ask,
        }) => {
            let mut system = load()?;
            // The first time, details that this computer knows need not be typed.
            let mut found = Vec::new();
            if !paths.config_toml().exists() {
                for (key, value) in guess::all(&paths) {
                    if !set.iter().any(|s| s.starts_with(&format!("{key}="))) {
                        found.push(format!("{key} = {value}"));
                        system.config.details.insert(key, value);
                    }
                }
            }
            for entry in &set {
                let (key, value) = entry
                    .split_once('=')
                    .with_context(|| format!("`{entry}` is not KEY=VALUE"))?;
                detail(key)?;
                system.config.details.insert(key.into(), value.into());
            }
            let chosen = match (&profile, &config) {
                (Some(name), _) => catalog::profiles()
                    .iter()
                    .find(|p| p.title.eq_ignore_ascii_case(name))
                    .cloned()
                    .with_context(|| {
                        format!(
                            "there is no profile {name}; `cc-multitool list profiles` shows them"
                        )
                    })?,
                (None, Some(file)) => Profile::parse(
                    &std::fs::read_to_string(file)
                        .with_context(|| format!("cannot read {}", file.display()))?,
                )?,
                (None, None) => bail!(
                    "say what to install with --profile or --config, or start the menu with `cc-multitool`"
                ),
            };
            let (on, config, left_out) = system.with_profile(&chosen)?;
            let wanted = Wanted {
                on,
                config,
                ..Wanted::default()
            };
            let mut plan = install::plan(&System::load(&paths)?, &wanted, &program()?)?;
            for entry in left_out {
                plan.notes.push(format!("Not switched on: {entry}"));
            }
            if !found.is_empty() {
                plan.notes.push(format!(
                    "Found on this computer: {}. `cc-multitool set KEY VALUE` changes it.",
                    found.join(", ")
                ));
            }
            carry_out(&paths, &plan, ask)
        }
        Some(Cmd::List { page, on }) => list(&paths, page.as_deref(), on),
        Some(Cmd::Show { id }) => {
            let system = load()?;
            let item = system.item(&id).with_context(|| no_entry(&id))?;
            println!("{}", item.text);
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Enable {
            ids,
            always,
            on_demand,
            ask,
        }) => {
            let how = match (always, on_demand) {
                (true, _) => Some(Load::Always),
                (_, true) => Some(Load::OnDemand),
                _ => None,
            };
            let system = load()?;
            let mut wanted = Wanted::now(&system);
            let mut notes = Vec::new();
            for id in &ids {
                let item = system.item(id).with_context(|| no_entry(id))?;
                if let Some(why) = item
                    .blocked
                    .as_ref()
                    .filter(|_| !system.on.contains_key(id))
                {
                    bail!("{}: {why}", item.title);
                }
                let sure = ask.yes || ask.dry_run || system.on.contains_key(id);
                if let Some(question) = item.ask.as_ref().filter(|_| !sure)
                    && !yes(&format!("{}: {question}", item.title), false)?
                {
                    println!("Nothing was changed.");
                    return Ok(ExitCode::SUCCESS);
                }
                for other in system::turn_on(&mut wanted.on, &system.items, id, how) {
                    notes.push(format!(
                        "{other} says the opposite of {} and goes off.",
                        item.title
                    ));
                }
            }
            let mut plan = install::plan(&system, &wanted, &program()?)?;
            plan.notes.extend(notes);
            carry_out(&paths, &plan, Ask { yes: true, ..ask })
        }
        Some(Cmd::Disable { ids, ask }) => {
            let system = load()?;
            let mut wanted = Wanted::now(&system);
            for id in &ids {
                if !wanted.on.contains_key(id) {
                    system.item(id).with_context(|| no_entry(id))?;
                }
                system::turn_off(&mut wanted.on, &system.items, id);
            }
            let plan = install::plan(&system, &wanted, &program()?)?;
            carry_out(&paths, &plan, Ask { yes: true, ..ask })
        }
        Some(Cmd::Set {
            key,
            value,
            add,
            ask,
        }) => {
            detail(&key)?;
            let system = load()?;
            let mut wanted = Wanted::now(&system);
            let details = &mut wanted.config.details;
            let old = details.get(&key).map_or("", |v| v.trim()).to_string();
            let value = match value.trim() {
                new if add && old.split(", ").any(|v| v == new) => old,
                new if add && !old.is_empty() && !new.is_empty() => format!("{old}, {new}"),
                new => new.to_string(),
            };
            if value.is_empty() {
                details.remove(&key);
            } else {
                details.insert(key, value);
            }
            let plan = install::plan(&system, &wanted, &program()?)?;
            carry_out(&paths, &plan, Ask { yes: true, ..ask })
        }
        Some(Cmd::New {
            id,
            text,
            title,
            when,
            paths: files,
            replace,
        }) => {
            let id = id.trim_end_matches(".md").to_string();
            if !prefs::valid_id(&id) {
                bail!(
                    "`{id}` is no name for a preference: use a folder and a name such as git/signed-commits"
                );
            }
            let file = paths.claude_d().join(format!("{id}.md"));
            if file.exists() && !replace {
                bail!(
                    "{} is there already: change it, or use --replace",
                    paths.tilde(&file)
                );
            }
            let text = match text {
                Some(text) => text,
                None if std::io::stdin().is_terminal() => {
                    eprintln!("Write the preference, then press Ctrl+D:");
                    stdin()
                }
                None => stdin(),
            };
            if !details::says_something(&text) {
                bail!("the preference says nothing");
            }
            let own = prefs::written(
                &id,
                &text,
                title.as_deref(),
                when.as_deref(),
                files.as_deref(),
            );
            let system = load()?;
            let mut wanted = Wanted::now(&system);
            let how = if when.is_some() {
                Load::OnDemand
            } else {
                Load::Always
            };
            wanted.on.insert(id.clone(), Some(how));
            wanted.own.push((id, own));
            let plan = install::plan(&system, &wanted, &program()?)?;
            let code = carry_out(&paths, &plan, SURE)?;
            println!("New: {}", paths.tilde(&file));
            Ok(code)
        }
        Some(Cmd::Split { ask }) => {
            let plan = install::split(&load()?, &program()?)?;
            if plan.is_empty() {
                println!("Your CLAUDE.md has no sections `## ...` outside of the links.");
                return Ok(ExitCode::SUCCESS);
            }
            carry_out(&paths, &plan, ask)
        }
        Some(Cmd::Save { file }) => {
            let system = load()?;
            let text = profile::written(&system.on, &system.config)?;
            std::fs::write(&file, text)
                .with_context(|| format!("cannot write {}", file.display()))?;
            println!(
                "Saved. On another computer: cc-multitool install --config {}",
                file.display()
            );
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Prompts {
            since,
            project,
            repeats,
        }) => {
            let since = since.map(|s| fmt::since(&s)).transpose()?.unwrap_or(0);
            let mut all = prompts::read(&paths, since);
            if let Some(project) = project {
                all.retain(|p| p.project.contains(&project));
            }
            if repeats {
                for repeat in prompts::repeats(&all, 40) {
                    println!(
                        "{} ({} prompts, {} projects)",
                        repeat.words, repeat.prompts, repeat.projects
                    );
                    for example in repeat.examples {
                        println!(
                            "  {}: {}",
                            example.project,
                            fmt::one_line(&example.text, 160)
                        );
                    }
                }
            } else {
                for prompt in all {
                    println!(
                        "{} {}: {}",
                        fmt::day(prompt.at),
                        prompt.project,
                        fmt::one_line(&prompt.text, 600)
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Usage { ask }) => {
            if ask {
                usage::ask(&paths)?;
            }
            let known = usage::known(&paths);
            let mut meters = vec![
                ("Session".to_string(), known.session),
                ("Week".into(), known.week),
            ];
            meters.extend(known.models.into_iter().map(|(name, m)| (name, Some(m))));
            for (name, meter) in meters {
                match meter {
                    None => println!("{name}: not known yet"),
                    Some(m) => println!(
                        "{name}: {}%{}",
                        m.at(cc_multitool_core::files::now()),
                        m.resets_at
                            .map(|r| format!(", resets {}", usage::clock(r)))
                            .unwrap_or_default()
                    ),
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Doctor) => {
            println!("cc-multitool {}", cc_multitool_core::VERSION);
            let found = doctor::check(&load()?)?;
            for finding in &found {
                println!("{} {}", fmt::level(finding.level), finding.text);
            }
            Ok(if found.iter().any(|f| f.level == doctor::Level::Bad) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
        Some(Cmd::Update { ask }) => {
            let system = load()?;
            let plan = install::update(&system, &program()?)?;
            carry_out(&paths, &plan, Ask { yes: true, ..ask })
        }
        Some(Cmd::Restore { name }) => {
            for line in backup::restore(&paths, name.as_deref())? {
                println!("{line}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Uninstall { tools, purge, ask }) => {
            let plan = install::uninstall(&load()?, tools, purge)?;
            carry_out_until(&paths, &plan, ask, "Done.")
        }
        Some(Cmd::Completions { shell }) => {
            use clap_complete::Shell;
            let to = match shell {
                Target::Bash => Shell::Bash,
                Target::Zsh => Shell::Zsh,
                Target::Fish => Shell::Fish,
                Target::PowerShell => Shell::PowerShell,
            };
            let mut text = Vec::new();
            clap_complete::generate(to, &mut Cli::command(), "cc-multitool", &mut text);
            std::io::stdout().write_all(&text)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Cmd::Statusline) => Ok(status_line()),
        Some(Cmd::Hook { id, args }) => Ok(hook(&id, &args)),
    }
}

/// Whether there is such a field in "Your details".
fn detail(key: &str) -> Result<()> {
    if catalog::fields().iter().any(|f| f.key == key) {
        return Ok(());
    }
    bail!("there is no detail `{key}`; `cc-multitool list details` shows them")
}

fn no_entry(id: &str) -> String {
    format!("there is no entry `{id}`; `cc-multitool list` shows them")
}

/// Asks a question in the terminal. Enter says what `usual` says.
fn yes(question: &str, usual: bool) -> Result<bool> {
    if !std::io::stdin().is_terminal() {
        bail!("{question} Nobody is there to ask: use --yes");
    }
    print!("{question} {} ", if usual { "[Y/n]" } else { "[y/N]" });
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(match line.trim().to_lowercase().as_str() {
        "" => usual,
        answer => matches!(answer, "y" | "yes"),
    })
}

/// Shows a plan, asks when it has to, and carries it out.
fn carry_out(paths: &Paths, plan: &Plan, ask: Ask) -> Result<ExitCode> {
    carry_out_until(
        paths,
        plan,
        ask,
        "Done. New sessions of Claude Code use it.",
    )
}

fn carry_out_until(paths: &Paths, plan: &Plan, ask: Ask, end: &str) -> Result<ExitCode> {
    print!("{}", fmt::plan(plan));
    if plan.is_empty() {
        println!("Nothing to do.");
        return Ok(ExitCode::SUCCESS);
    }
    if ask.dry_run {
        println!("Nothing was changed.");
        return Ok(ExitCode::SUCCESS);
    }
    if !ask.yes && !yes("Go on?", true)? {
        println!("Nothing was changed.");
        return Ok(ExitCode::SUCCESS);
    }
    let report = install::run(paths, plan, &mut |what| {
        // Files by the dozen are not worth a line each.
        if !what.starts_with("Writing ") && !what.starts_with("Removing ~") {
            println!("  {what}");
        }
    })?;
    for note in report.notes.iter().filter(|n| !plan.notes.contains(n)) {
        println!("Note: {note}");
    }
    for failed in &report.failed {
        eprintln!("Failed: {failed}");
    }
    if report.failed.is_empty() {
        println!("{end}");
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn list(paths: &Paths, page: Option<&str>, only_on: bool) -> Result<ExitCode> {
    match page {
        Some("profiles") => {
            for profile in catalog::profiles() {
                println!("{:<16} {}", profile.title, profile.summary);
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some("details") => {
            let config = Config::load(paths)?;
            for field in catalog::fields() {
                let value = config.details.get(&field.key).map_or("", String::as_str);
                println!("{:<18} {:<28} {value}", field.key, field.title);
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some("backups") => {
            for name in backup::list(paths) {
                println!("{name}");
            }
            return Ok(ExitCode::SUCCESS);
        }
        _ => {}
    }
    let system = System::load(paths)?;
    let pages = items::pages(&system.items);
    if let Some(page) = page
        && !pages.iter().any(|p| p.id == page)
    {
        let names: Vec<&str> = pages.iter().map(|p| p.id.as_str()).collect();
        bail!(
            "there is no page {page}; there are: {}, profiles, details, backups",
            names.join(", ")
        );
    }
    let wide = system
        .items
        .iter()
        .map(|i| i.id.chars().count())
        .max()
        .unwrap_or(0);
    for p in pages
        .iter()
        .filter(|p| page.is_none_or(|page| page == p.id))
    {
        let here: Vec<_> = system
            .items
            .iter()
            .filter(|i| i.page == p.id && (!only_on || system.on.contains_key(&i.id)))
            .collect();
        if here.is_empty() {
            continue;
        }
        println!("{}", p.title);
        for item in here {
            let state = match system.on.get(&item.id) {
                Some(Some(Load::OnDemand)) => "demand",
                Some(_) => "on",
                None if item.blocked.is_some() => "-",
                None => "off",
            };
            let own = match item.kind {
                Kind::Preference(prefs::Origin::Own) => " (yours)",
                Kind::Preference(prefs::Origin::Changed) => " (changed by you)",
                _ => "",
            };
            println!("  {state:<6} {:<wide$}  {}{own}", item.id, item.title);
        }
    }
    let always: usize = system
        .items
        .iter()
        .filter(|i| match system.on.get(&i.id) {
            Some(Some(load)) => *load == Load::Always,
            Some(None) => true,
            None => false,
        })
        .map(|i| i.tokens)
        .sum();
    if page.is_none() {
        println!("About {always} tokens in every session.");
    }
    Ok(ExitCode::SUCCESS)
}
