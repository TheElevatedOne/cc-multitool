//! The menu: `cc-multitool` without a command. Nothing is changed on the computer before
//! "Install" has shown what it is going to do.

mod text;
mod ui;

use anyhow::{Context, Result, bail};
use cc_multitool_core::{
    catalog, claudemd,
    config::Config,
    files, guess,
    install::{self, Plan, Program, Report, Wanted},
    items::{self, Item, Kind, Page},
    paths::Paths,
    prefs::Load,
    profile::{self, Profile},
    system::{self, Selection, System},
};
use ratatui::{
    crossterm::{
        event::{
            self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste,
            EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton,
            MouseEvent, MouseEventKind,
        },
        execute,
    },
    layout::{Position, Rect},
};
use std::{
    collections::BTreeSet,
    process::ExitCode,
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

/// A place in a list, and the first line of it that is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub at: usize,
    pub top: usize,
}

impl Spot {
    /// Moves what is drawn so that the place can be seen.
    fn fit(&mut self, height: usize, total: usize) {
        self.at = self.at.min(total.saturating_sub(1));
        let edge = usize::from(height > 4);
        if self.at < self.top + edge {
            self.top = self.at.saturating_sub(edge);
        } else if self.at + edge >= self.top + height {
            self.top = self.at + edge + 1 - height.max(1);
        }
        self.top = self.top.min(total.saturating_sub(height));
    }
}

/// A line of the first page.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Gap,
    Profile,
    Details,
    Page(String),
    /// The sections of CLAUDE.md that could be files of their own.
    Split(usize),
    Save,
    Install,
    Quit,
}

/// What Install shows, and what follows a yes.
pub struct Review {
    pub title: String,
    pub plan: Plan,
    /// The button: go on, or back.
    pub back: bool,
    /// Something else than the choices in the menu: they stay as they are after it.
    aside: bool,
}

/// An installation that runs or has run.
pub struct Work {
    pub lines: Vec<String>,
    pub result: Option<Result<Report, String>>,
    aside: bool,
    from: Option<Receiver<Msg>>,
}

enum Msg {
    Said(String),
    Done(Result<Report, String>),
}

pub enum View {
    Main(Spot),
    Page {
        id: String,
        spot: Spot,
    },
    Search {
        text: String,
        typing: bool,
        spot: Spot,
    },
    Details(Spot),
    Profiles(Spot),
    /// The whole text of an entry.
    Text(String),
    Review(Box<Review>),
    Work(Work),
}

/// What an answer is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Purpose {
    Detail(String),
    Save,
    Load,
}

pub enum Dialog {
    Input {
        title: String,
        help: String,
        text: String,
        purpose: Purpose,
    },
    /// Leave without installing what was chosen?
    Leave,
    /// Something that asks before it goes on.
    Sure {
        id: String,
        title: String,
        question: String,
    },
    Help,
}

pub struct App {
    pub paths: Paths,
    program: Program,
    pub system: System,
    pub on: Selection,
    pub config: Config,
    /// The chosen profile, and what it switched on.
    profile: Option<(String, Selection)>,
    /// Entries of the profile that wait for a detail.
    later: Vec<(String, Option<Load>)>,
    pub items: Vec<Item>,
    pub pages: Vec<Page>,
    /// What is installed is not what this version brings.
    pub update: bool,
    /// Details that were found on the computer.
    pub found: BTreeSet<String>,
    pub sections: usize,
    /// The last one is shown.
    pub views: Vec<View>,
    pub dialog: Option<Dialog>,
    pub scroll: usize,
    pub status: Option<(String, bool)>,
    said_at: Instant,
    pub started: Instant,
    /// Where the lines of the list, the text and the buttons were drawn, for the mouse.
    pub rows: Vec<(Rect, usize)>,
    pub pane: Rect,
    quit: bool,
}

impl App {
    pub fn new(paths: &Paths, program: Program) -> Result<App> {
        let system = System::load(paths)?;
        let first = !paths.config_toml().exists() && system.manifest.files.is_empty();
        let mut app = App {
            paths: paths.clone(),
            program,
            on: system.on.clone(),
            config: system.config.clone(),
            system,
            profile: None,
            later: Vec::new(),
            items: Vec::new(),
            pages: Vec::new(),
            update: false,
            found: BTreeSet::new(),
            sections: 0,
            views: vec![View::Main(Spot::default())],
            dialog: None,
            scroll: 0,
            status: None,
            said_at: Instant::now(),
            started: Instant::now(),
            rows: Vec::new(),
            pane: Rect::default(),
            quit: false,
        };
        if first {
            let found = guess::all(paths);
            app.found = found.keys().cloned().collect();
            app.config.details.extend(found);
            app.refresh();
            if let Some(profile) = catalog::profiles().first() {
                app.choose(profile)?;
                app.status = None;
            }
        }
        app.refresh();
        app.compare();
        if app.update {
            app.say("This version brings something new: i shows what.", false);
        }
        Ok(app)
    }

    /// Looks whether what is installed is that of this version.
    fn compare(&mut self) {
        let now = Wanted::now(&self.system);
        self.update = !self.system.manifest.files.is_empty()
            && install::plan(&self.system, &now, &self.program).is_ok_and(|p| !p.is_empty());
    }

    /// The entries and pages for the details as they are now.
    fn refresh(&mut self) {
        self.items = items::all(&self.paths, &self.config, &self.system.manifest);
        self.pages = items::pages(&self.items);
        self.sections = self
            .system
            .claude_md
            .as_deref()
            .and_then(|text| claudemd::split(text).ok())
            .map_or(0, |(_, sections)| sections.len());
    }

    fn say(&mut self, text: impl Into<String>, bad: bool) {
        self.status = Some((text.into(), bad));
        self.said_at = Instant::now();
    }

    pub fn view(&self) -> &View {
        self.views.last().expect("there is always a view")
    }

    fn view_mut(&mut self) -> &mut View {
        self.views.last_mut().expect("there is always a view")
    }

    fn open(&mut self, view: View) {
        self.views.push(view);
        self.scroll = 0;
    }

    fn back(&mut self) {
        if self.views.len() > 1 {
            self.views.pop();
        }
        self.scroll = 0;
    }

    /// Whether something was chosen that is not installed.
    pub fn changed(&self) -> bool {
        self.on != self.system.on || self.config != self.system.config
    }

    /// The name of the profile as the first page shows it.
    pub fn profile_name(&self) -> String {
        match &self.profile {
            Some((name, on)) if *on == self.on => name.clone(),
            Some((name, _)) => format!("{name}, changed"),
            None if self.changed() => "your own choice".into(),
            None => "as installed".into(),
        }
    }

    pub fn is_profile(&self, name: &str) -> bool {
        self.profile
            .as_ref()
            .is_some_and(|(n, on)| n == name && *on == self.on)
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut out = vec![Entry::Profile, Entry::Details, Entry::Gap];
        out.extend(self.pages.iter().map(|p| Entry::Page(p.id.clone())));
        out.push(Entry::Gap);
        if self.sections > 0 {
            out.push(Entry::Split(self.sections));
        }
        out.extend([Entry::Save, Entry::Install, Entry::Quit]);
        out
    }

    /// The entries of the list that is shown, as places in `items`.
    pub fn listed(&self) -> Vec<usize> {
        let all = self.items.iter().enumerate();
        match self.view() {
            View::Page { id, .. } => all.filter(|(_, i)| i.page == *id).map(|(n, _)| n).collect(),
            View::Search { text, .. } => {
                let words: Vec<String> = text
                    .to_lowercase()
                    .split_whitespace()
                    .map(String::from)
                    .collect();
                let fits = |item: &Item| {
                    let head =
                        format!("{} {} {}", item.id, item.title, item.summary).to_lowercase();
                    let whole = item.text.to_lowercase();
                    words.iter().all(|w| {
                        head.contains(w.as_str()) || (w.len() > 2 && whole.contains(w.as_str()))
                    })
                };
                all.filter(|(_, i)| fits(i)).map(|(n, _)| n).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The entry the pointer is on, or whose text is shown.
    pub fn current(&self) -> Option<&Item> {
        match self.view() {
            View::Page { spot, .. } | View::Search { spot, .. } => {
                self.listed().get(spot.at).map(|n| &self.items[*n])
            }
            View::Text(id) => self.items.iter().find(|i| i.id == *id),
            _ => None,
        }
    }

    /// How many lines the list has that is shown.
    fn total(&self) -> usize {
        match self.view() {
            View::Main(_) => self.entries().len(),
            View::Page { .. } | View::Search { .. } => self.listed().len(),
            View::Details(_) => catalog::fields().len(),
            // The last line reads a file.
            View::Profiles(_) => catalog::profiles().len() + 1,
            _ => 0,
        }
    }

    fn spot(&mut self) -> Option<&mut Spot> {
        match self.view_mut() {
            View::Main(spot) | View::Details(spot) | View::Profiles(spot) => Some(spot),
            View::Page { spot, .. } | View::Search { spot, .. } => Some(spot),
            _ => None,
        }
    }

    fn go(&mut self, to: usize, down: bool) {
        let total = self.total();
        if total == 0 {
            return;
        }
        let mut to = to.min(total - 1);
        if let View::Main(_) = self.view() {
            // Over the empty lines.
            let entries = self.entries();
            while entries[to] == Entry::Gap {
                to = if down { to + 1 } else { to - 1 };
            }
        }
        if let Some(spot) = self.spot() {
            spot.at = to;
            self.scroll = 0;
        }
    }

    fn step(&mut self, down: bool, far: usize) {
        let total = self.total();
        let Some(spot) = self.spot() else {
            // Only a text: it moves.
            self.scroll = if down {
                self.scroll + far
            } else {
                self.scroll.saturating_sub(far)
            };
            return;
        };
        let at = spot.at;
        let to = match (down, far) {
            // One step further than the end is the start.
            (true, 1) if at + 1 >= total => 0,
            (false, 1) if at == 0 => total.saturating_sub(1),
            (true, _) => at + far,
            (false, _) => at.saturating_sub(far),
        };
        self.go(to, down);
    }

    // Choices

    fn choose(&mut self, profile: &Profile) -> Result<()> {
        // The details from here on, not those on the disk.
        let old = std::mem::replace(&mut self.system.config, self.config.clone());
        let chosen = self.system.with_profile(profile);
        self.system.config = old;
        let (on, config, left_out) = chosen?;
        let asks = |id: &str| self.items.iter().any(|i| i.id == id && i.ask.is_some());
        self.later = profile
            .selection()?
            .into_iter()
            .filter(|(id, _)| !on.contains_key(id) && !asks(id))
            .collect();
        self.on = on;
        self.config = config;
        self.profile = Some((profile.title.clone(), self.on.clone()));
        self.refresh();
        self.say(
            match left_out.len() {
                0 => format!("{} is chosen.", profile.title),
                n => format!(
                    "{} is chosen, without {n} {}: not for this computer, a detail is missing, or it asks first.",
                    profile.title,
                    if n == 1 { "entry" } else { "entries" },
                ),
            },
            false,
        );
        Ok(())
    }

    fn toggle(&mut self) {
        let Some(item) = self.current().cloned() else {
            return;
        };
        if self.on.contains_key(&item.id) {
            system::turn_off(&mut self.on, &self.items, &item.id);
            return;
        }
        if let Some(why) = &item.blocked {
            return self.say(why.clone(), true);
        }
        if let Some(question) = item.ask.filter(|_| !self.system.on.contains_key(&item.id)) {
            self.dialog = Some(Dialog::Sure {
                id: item.id,
                title: item.title,
                question,
            });
            return;
        }
        self.switch_on(&item.id);
    }

    fn switch_on(&mut self, id: &str) {
        let off = system::turn_on(&mut self.on, &self.items, id, None);
        if !off.is_empty() {
            self.say(
                format!("{} says the opposite and went off.", off.join(", ")),
                false,
            );
        }
    }

    /// Loaded in every session, or only when it is needed.
    fn other_way(&mut self) {
        let Some(item) = self.current().cloned() else {
            return;
        };
        let Some(own) = item.load else {
            return self.say("Only preferences can be loaded when they are needed.", true);
        };
        let new = match self.on.get(&item.id) {
            Some(Some(Load::Always)) => Load::OnDemand,
            Some(Some(Load::OnDemand)) => Load::Always,
            _ => {
                if let Some(why) = &item.blocked {
                    return self.say(why.clone(), true);
                }
                own
            }
        };
        system::turn_on(&mut self.on, &self.items, &item.id, Some(new));
    }

    fn set_detail(&mut self, key: &str, value: &str) {
        let value = value.trim();
        self.found.remove(key);
        if value.is_empty() {
            self.config.details.remove(key);
        } else {
            self.config.details.insert(key.into(), value.into());
        }
        self.refresh();
        // What the profile wanted and could not have before.
        let was_profile = self.profile.as_ref().is_some_and(|(_, on)| *on == self.on);
        let mut came = Vec::new();
        for (id, load) in std::mem::take(&mut self.later) {
            match self.items.iter().find(|i| i.id == id) {
                Some(item) if item.blocked.is_none() && !self.on.contains_key(&id) => {
                    came.push(item.title.clone());
                    system::turn_on(&mut self.on, &self.items, &id, load);
                }
                Some(_) => self.later.push((id, load)),
                None => {}
            }
        }
        // What cannot be had without it goes off again.
        let gone: Vec<String> = self
            .items
            .iter()
            .filter(|i| {
                i.blocked.is_some()
                    && self.on.contains_key(&i.id)
                    && !self.system.on.contains_key(&i.id)
            })
            .map(|i| i.id.clone())
            .collect();
        for id in gone {
            let load = self.on.get(&id).copied().flatten();
            system::turn_off(&mut self.on, &self.items, &id);
            self.later.push((id, load));
        }
        if was_profile && let Some((_, on)) = &mut self.profile {
            *on = self.on.clone();
        }
        if !came.is_empty() {
            self.say(format!("Now on: {}.", came.join(", ")), false);
        }
    }

    fn wanted(&self) -> Wanted {
        Wanted {
            on: self.on.clone(),
            config: self.config.clone(),
            ..Wanted::default()
        }
    }

    pub fn plan(&self) -> Result<Plan> {
        install::plan(&self.system, &self.wanted(), &self.program)
    }

    fn review(&mut self, title: &str, plan: Result<Plan>, aside: bool) {
        match plan {
            Ok(plan) if plan.is_empty() => self.say("All of it is installed already.", false),
            Ok(plan) => self.open(View::Review(Box::new(Review {
                title: title.into(),
                plan,
                back: false,
                aside,
            }))),
            Err(error) => self.say(format!("{error:#}"), true),
        }
    }

    fn start(&mut self) {
        let Some(View::Review(review)) = self.views.pop() else {
            return;
        };
        let (tx, rx) = channel();
        let (paths, plan) = (self.paths.clone(), review.plan);
        thread::spawn(move || {
            let said = tx.clone();
            let result = install::run(&paths, &plan, &mut |what| {
                let _ = said.send(Msg::Said(what.to_string()));
            });
            let _ = tx.send(Msg::Done(result.map_err(|e| format!("{e:#}"))));
        });
        self.open(View::Work(Work {
            lines: Vec::new(),
            result: None,
            aside: review.aside,
            from: Some(rx),
        }));
    }

    /// What the installation has said since the last look. True when something is new.
    fn listen(&mut self) -> bool {
        let View::Work(work) = self.view_mut() else {
            return false;
        };
        let Some(from) = &work.from else {
            return false;
        };
        let mut news = false;
        while let Ok(msg) = from.try_recv() {
            news = true;
            match msg {
                // Files by the dozen are not worth a line each.
                Msg::Said(what)
                    if what.starts_with("Writing ") || what.starts_with("Removing ~") => {}
                Msg::Said(what) => work.lines.push(what),
                Msg::Done(result) => {
                    work.result = Some(result);
                    work.from = None;
                    break;
                }
            }
        }
        news
    }

    fn finish(&mut self) {
        let Some(View::Work(work)) = self.views.pop() else {
            return;
        };
        self.scroll = 0;
        match System::load(&self.paths) {
            Ok(system) => {
                if work.aside {
                    for (id, load) in &system.on {
                        if !self.system.on.contains_key(id) {
                            self.on.insert(id.clone(), *load);
                        }
                    }
                } else {
                    self.on = system.on.clone();
                    self.config = system.config.clone();
                    self.found.clear();
                    if let Some((_, on)) = &mut self.profile {
                        *on = self.on.clone();
                    }
                }
                self.system = system;
                self.refresh();
                self.compare();
            }
            Err(error) => self.say(format!("{error:#}"), true),
        }
        if !work.aside {
            // To the first page, on "Quit".
            self.views.truncate(1);
            let last = self.entries().len() - 1;
            self.go(last, true);
        }
    }

    // Keys and mouse

    fn enter(&mut self) {
        match self.view() {
            View::Main(spot) => {
                let entry = self.entries()[spot.at].clone();
                self.open_entry(entry);
            }
            View::Page { .. } | View::Search { .. } => {
                if let Some(id) = self.current().map(|i| i.id.clone()) {
                    self.open(View::Text(id));
                }
            }
            View::Details(spot) => {
                let field = &catalog::fields()[spot.at];
                self.dialog = Some(Dialog::Input {
                    title: field.title.clone(),
                    help: format!("{}\nExample: {}", field.help, field.example),
                    text: self
                        .config
                        .details
                        .get(&field.key)
                        .cloned()
                        .unwrap_or_default(),
                    purpose: Purpose::Detail(field.key.clone()),
                });
            }
            View::Profiles(spot) => match catalog::profiles().get(spot.at) {
                Some(profile) => match self.choose(profile) {
                    Ok(()) => self.back(),
                    Err(error) => self.say(format!("{error:#}"), true),
                },
                None => {
                    self.dialog = Some(Dialog::Input {
                        title: "Read a saved configuration".into(),
                        help: "A file that \"Save configuration\" has written.".into(),
                        text: "~/cc-multitool.toml".into(),
                        purpose: Purpose::Load,
                    });
                }
            },
            View::Text(_) => self.back(),
            View::Review(review) => {
                if review.back {
                    self.back();
                } else {
                    self.start();
                }
            }
            View::Work(work) => {
                if work.result.is_some() {
                    self.finish();
                }
            }
        }
    }

    fn open_entry(&mut self, entry: Entry) {
        match entry {
            Entry::Gap => {}
            Entry::Profile => {
                let at = catalog::profiles()
                    .iter()
                    .position(|p| {
                        self.profile
                            .as_ref()
                            .is_some_and(|(name, _)| *name == p.title)
                    })
                    .unwrap_or(0);
                self.open(View::Profiles(Spot { at, top: 0 }));
            }
            Entry::Details => self.open(View::Details(Spot::default())),
            Entry::Page(id) => self.open(View::Page {
                id,
                spot: Spot::default(),
            }),
            Entry::Split(_) => {
                let plan = install::split(&self.system, &self.program);
                self.review("Split your CLAUDE.md", plan, true);
            }
            Entry::Save => {
                self.dialog = Some(Dialog::Input {
                    title: "Save configuration".into(),
                    help: "For another computer: cc-multitool install --config FILE --yes".into(),
                    text: "~/cc-multitool.toml".into(),
                    purpose: Purpose::Save,
                });
            }
            Entry::Install => {
                let plan = self.plan();
                self.review("Install", plan, false);
            }
            Entry::Quit => self.leave(),
        }
    }

    fn leave(&mut self) {
        if self.changed() {
            self.dialog = Some(Dialog::Leave);
        } else {
            self.quit = true;
        }
    }

    fn answer(&mut self, purpose: Purpose, text: &str) -> Result<()> {
        match purpose {
            Purpose::Detail(key) => self.set_detail(&key, text),
            Purpose::Save => {
                let file = self.paths.expand(text.trim());
                let written = profile::written(&self.on, &self.config)?;
                files::write(&file, written.as_bytes())
                    .with_context(|| format!("cannot write {}", file.display()))?;
                self.say(format!("Saved: {}", self.paths.tilde(&file)), false);
            }
            Purpose::Load => {
                let file = self.paths.expand(text.trim());
                let Some(read) = files::read(&file) else {
                    bail!("cannot read {}", file.display());
                };
                let mut profile = Profile::parse(&read)?;
                if let Some(name) = file.file_name() {
                    profile.title = name.to_string_lossy().into_owned();
                }
                self.choose(&profile)?;
                self.back();
            }
        }
        Ok(())
    }

    fn key_dialog(&mut self, key: KeyEvent, dialog: Dialog) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match dialog {
            Dialog::Help => {}
            Dialog::Leave => match key.code {
                KeyCode::Char('y' | 'Y') | KeyCode::Enter => self.quit = true,
                KeyCode::Char('c') if ctrl => self.quit = true,
                KeyCode::Char('n' | 'N' | 'q') | KeyCode::Esc => {}
                _ => self.dialog = Some(Dialog::Leave),
            },
            // Enter does not do it: it is pressed too easily.
            Dialog::Sure {
                id,
                title,
                question,
            } => match key.code {
                KeyCode::Char('y' | 'Y') => self.switch_on(&id),
                KeyCode::Char('n' | 'N' | 'q') | KeyCode::Esc => {}
                KeyCode::Char('c') if ctrl => {}
                _ => {
                    self.dialog = Some(Dialog::Sure {
                        id,
                        title,
                        question,
                    })
                }
            },
            Dialog::Input {
                title,
                help,
                mut text,
                purpose,
            } => {
                match key.code {
                    KeyCode::Esc => return,
                    KeyCode::Char('c') if ctrl => return,
                    KeyCode::Enter => {
                        if let Err(error) = self.answer(purpose, &text) {
                            self.say(format!("{error:#}"), true);
                        }
                        return;
                    }
                    KeyCode::Char('u') if ctrl => text.clear(),
                    KeyCode::Char('w') if ctrl => {
                        let end = text.trim_end().rfind(['/', ' ']).map_or(0, |i| i + 1);
                        text.truncate(if end == text.len() { 0 } else { end });
                    }
                    KeyCode::Backspace => drop(text.pop()),
                    KeyCode::Char(c) if !ctrl => text.push(c),
                    _ => {}
                }
                self.dialog = Some(Dialog::Input {
                    title,
                    help,
                    text,
                    purpose,
                });
            }
        }
    }

    pub fn key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if let Some(dialog) = self.dialog.take() {
            return self.key_dialog(key, dialog);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if let View::Work(work) = self.view()
            && work.result.is_none()
        {
            return;
        }
        if ctrl && key.code == KeyCode::Char('c') {
            return self.leave();
        }
        if let View::Search { text, typing, spot } = self.view_mut()
            && *typing
        {
            match key.code {
                KeyCode::Char('u') if ctrl => text.clear(),
                KeyCode::Char(c) if !ctrl => {
                    text.push(c);
                    *spot = Spot::default();
                }
                KeyCode::Backspace if text.is_empty() => self.back(),
                KeyCode::Backspace => drop(text.pop()),
                KeyCode::Enter | KeyCode::Down | KeyCode::Tab => *typing = false,
                KeyCode::Esc => self.back(),
                _ => {}
            }
            return;
        }
        let page = 10;
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.step(true, 1),
            KeyCode::Up | KeyCode::Char('k') => self.step(false, 1),
            KeyCode::PageDown => self.step(true, page),
            KeyCode::PageUp => self.step(false, page),
            KeyCode::Home | KeyCode::Char('g') => match self.spot() {
                Some(_) => self.go(0, true),
                None => self.scroll = 0,
            },
            KeyCode::End | KeyCode::Char('G') => match self.spot() {
                Some(_) => self.go(usize::MAX, false),
                None => self.scroll = usize::MAX / 2,
            },
            KeyCode::Tab | KeyCode::BackTab => match self.view_mut() {
                View::Review(review) => review.back = !review.back,
                _ => self.step(key.code == KeyCode::Tab, 1),
            },
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') => {
                let right = matches!(key.code, KeyCode::Right | KeyCode::Char('l'));
                match self.view_mut() {
                    View::Review(review) => review.back = right,
                    View::Work(_) => {}
                    View::Text(_) if right => {}
                    View::Main(_) if !right => {}
                    _ if right => self.enter(),
                    _ => self.back(),
                }
            }
            KeyCode::Enter => self.enter(),
            KeyCode::Char(' ') => match self.view() {
                View::Page { .. } | View::Search { .. } | View::Text(_) => self.toggle(),
                _ => self.enter(),
            },
            KeyCode::Char('a') => self.other_way(),
            KeyCode::Char('i') if matches!(self.view(), View::Main(_) | View::Page { .. }) => {
                self.open_entry(Entry::Install)
            }
            KeyCode::Char('s') if matches!(self.view(), View::Main(_)) => {
                self.open_entry(Entry::Save)
            }
            KeyCode::Char('/') => match self.view_mut() {
                View::Search { typing, .. } => *typing = true,
                View::Main(_) | View::Page { .. } => self.open(View::Search {
                    text: String::new(),
                    typing: true,
                    spot: Spot::default(),
                }),
                _ => {}
            },
            KeyCode::Char('?') => self.dialog = Some(Dialog::Help),
            KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => match self.view() {
                View::Main(_) if key.code == KeyCode::Backspace => {}
                View::Main(_) => self.leave(),
                View::Work(_) => self.finish(),
                _ => self.back(),
            },
            _ => {}
        }
    }

    pub fn mouse(&mut self, mouse: MouseEvent) {
        if self.dialog.is_some() {
            return;
        }
        let place = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                let down = mouse.kind == MouseEventKind::ScrollDown;
                if self.pane.contains(place) || self.spot().is_none() {
                    self.scroll = if down {
                        self.scroll + 2
                    } else {
                        self.scroll.saturating_sub(2)
                    };
                } else if let Some(spot) = self.spot().map(|s| *s) {
                    // Not around the end, as a key does.
                    let to = if down {
                        spot.at + 1
                    } else {
                        spot.at.saturating_sub(1)
                    };
                    if to < self.total() {
                        self.go(to, down);
                    }
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if mouse.row == 0 && self.views.len() > 1 {
                    if !matches!(self.view(), View::Work(_)) {
                        self.back();
                    }
                    return;
                }
                let Some((row, at)) = self.rows.iter().find(|(r, _)| r.contains(place)).copied()
                else {
                    return;
                };
                match self.view_mut() {
                    View::Review(review) => {
                        review.back = at == 1;
                        self.enter();
                    }
                    View::Work(_) => self.enter(),
                    View::Main(_) => {
                        if self.entries()[at] != Entry::Gap {
                            self.go(at, true);
                            self.enter();
                        }
                    }
                    View::Page { .. } | View::Search { .. } => {
                        let again = self.spot().is_some_and(|s| s.at == at);
                        self.go(at, true);
                        // On the sign in front it switches, on the name it shows the entry first.
                        if place.x < row.x + 5 || again {
                            self.toggle();
                        }
                    }
                    _ => {
                        self.go(at, true);
                        self.enter();
                    }
                }
            }
            _ => {}
        }
    }

    fn paste(&mut self, pasted: &str) {
        let pasted: String = pasted.chars().filter(|c| !c.is_control()).collect();
        if let Some(Dialog::Input { text, .. }) = &mut self.dialog {
            text.push_str(&pasted);
        } else if let View::Search {
            text, typing: true, ..
        } = self.view_mut()
        {
            text.push_str(&pasted);
        }
    }

    /// The tokens that what is chosen costs in every session.
    pub fn tokens(&self) -> usize {
        self.items
            .iter()
            .filter(|i| match self.on.get(&i.id) {
                Some(Some(load)) => *load == Load::Always,
                Some(None) => i.kind == Kind::Skill,
                None => false,
            })
            .map(|i| i.tokens)
            .sum()
    }
}

/// Shows the menu until the user leaves it.
pub fn run(paths: &Paths) -> Result<ExitCode> {
    let mut app = App::new(paths, Program::here(paths)?)?;
    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    // The mouse belongs to the terminal again, also when the program breaks down.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(
            std::io::stdout(),
            DisableBracketedPaste,
            DisableMouseCapture
        );
        before(info);
    }));
    let result = (|| -> Result<()> {
        while !app.quit {
            terminal.draw(|frame| ui::draw(frame, &mut app))?;
            // A running installation is looked at more often, and its sign moves.
            let busy = matches!(app.view(), View::Work(work) if work.result.is_none());
            let wait = Duration::from_millis(if busy { 120 } else { 1000 });
            if event::poll(wait)? {
                match event::read()? {
                    Event::Key(key) => app.key(key),
                    Event::Mouse(mouse) => app.mouse(mouse),
                    Event::Paste(text) => app.paste(&text),
                    _ => {}
                }
            }
            app.listen();
            if app.said_at.elapsed() > Duration::from_secs(8) {
                app.status = None;
            }
        }
        Ok(())
    })();
    let _ = execute!(
        std::io::stdout(),
        DisableBracketedPaste,
        DisableMouseCapture
    );
    ratatui::restore();
    result?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests;
