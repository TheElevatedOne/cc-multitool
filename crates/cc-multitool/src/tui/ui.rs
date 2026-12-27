//! Drawing, in the manner of Claude Code and CC Manager: no boxes, thin rules, dim hints, a `❯`
//! pointer and one accent colour. Everything else is the palette of the terminal.

use super::{
    App, Dialog, Entry, Purpose, Spot, View, Work,
    text::{cut, dim, markdown, width, wrapped},
};
use cc_multitool_core::{
    catalog,
    install::Plan,
    items::{Item, Kind, readable_page},
    prefs::{Load, Origin},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};

/// The signs Claude Code goes through while it works.
const SPINNER: [&str; 6] = ["·", "✢", "✳", "✶", "✻", "✽"];
/// From this width on the text stands beside the list.
const TWO_PANES: u16 = 72;

/// Claude's orange, or what comes closest to it in a terminal with 256 colours.
fn accent() -> Style {
    let true_colour = cfg!(windows)
        || std::env::var("COLORTERM").is_ok_and(|v| v.contains("truecolor") || v.contains("24bit"));
    Style::new().fg(if true_colour {
        Color::Rgb(0xd7, 0x77, 0x57)
    } else {
        Color::Indexed(173)
    })
}

fn code() -> Style {
    Style::new().fg(Color::Cyan)
}

/// `3261` → `3,261`
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn rule(frame: &mut Frame, area: Rect, style: Style) {
    frame.render_widget(
        Paragraph::new(Line::styled("─".repeat(area.width.into()), style)),
        area,
    );
}

pub fn draw(frame: &mut Frame, app: &mut App) {
    app.rows.clear();
    app.pane = Rect::default();
    let [head, line, body, line_below, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    header(frame, head, app);
    rule(frame, line, dim());
    match app.view() {
        View::Text(_) => {
            let lines = app
                .current()
                .map(|item| about(app, item, inner(body).width.into()))
                .unwrap_or_default();
            pane(frame, inner(body), app, lines);
        }
        View::Review(_) => review(frame, body, app),
        View::Work(_) => work(frame, body, app),
        _ => list_and_text(frame, body, app),
    }
    rule(frame, line_below, dim());
    footer(frame, foot, app);
    if app.dialog.is_some() {
        dialog(frame, body, app);
    }
}

/// With a column free on both sides.
fn inner(area: Rect) -> Rect {
    Rect {
        x: area.x + 1.min(area.width),
        width: area.width.saturating_sub(2),
        ..area
    }
}

fn header(frame: &mut Frame, area: Rect, app: &App) {
    let place = match app.view() {
        View::Main(_) => None,
        View::Page { id, .. } => Some(readable_page(id)),
        View::Search { .. } => Some("Search".into()),
        View::Details(_) => Some("Your details".into()),
        View::Profiles(_) => Some("Profile".into()),
        View::Text(_) => app.current().map(|i| i.title.clone()),
        View::Review(review) => Some(review.title.clone()),
        View::Work(_) => Some("Installing".into()),
    };
    let mut left = vec![Span::styled(" cc-multitool", accent().bold())];
    match place {
        Some(place) => {
            left.push(Span::styled(" › ", dim()));
            left.push(Span::raw(place).bold());
        }
        None => left.push(Span::styled(
            format!(" {}", cc_multitool_core::VERSION),
            dim(),
        )),
    }
    let left = Line::from(left);
    let room = usize::from(area.width).saturating_sub(left.width() + 2);
    let tokens = format!("about {} tokens in every session", grouped(app.tokens()));
    let count = format!("{} on · {tokens}", app.on.len());
    let short = format!("~{} tokens", grouped(app.tokens()));
    let right = [count, tokens, short]
        .into_iter()
        .find(|t| width(t) <= room)
        .unwrap_or_default();
    frame.render_widget(Paragraph::new(left), area);
    frame.render_widget(
        Paragraph::new(Line::styled(format!("{right} "), dim())).right_aligned(),
        area,
    );
}

/// A line of a list: what stands on the left, and on the right.
struct Row {
    left: Vec<Span<'static>>,
    right: Span<'static>,
}

impl Row {
    fn new(left: impl Into<String>, right: impl Into<String>) -> Row {
        Row {
            left: vec![Span::raw(left.into())],
            right: Span::styled(right.into(), dim()),
        }
    }
}

fn list(frame: &mut Frame, area: Rect, app: &mut App, rows: Vec<Row>) {
    let height = usize::from(area.height);
    let Some(spot) = app.spot() else { return };
    spot.fit(height, rows.len());
    let Spot { at, top } = *spot;
    for (i, row) in rows.into_iter().enumerate().skip(top).take(height) {
        let line_area = Rect {
            y: area.y + (i - top) as u16,
            height: 1,
            ..area
        };
        let here = i == at;
        let mut spans = vec![Span::styled(
            if here { " ❯ " } else { "   " },
            accent().bold(),
        )];
        let room = usize::from(area.width);
        let right = cut(&row.right.content, room / 2);
        let mut left_room = room.saturating_sub(3 + width(&right) + 2);
        for span in row.left {
            let text = cut(&span.content, left_room);
            left_room = left_room.saturating_sub(width(&text));
            let style = if here { span.style.bold() } else { span.style };
            spans.push(Span::styled(text, style));
        }
        let left = Line::from(spans);
        let gap = room.saturating_sub(left.width() + width(&right) + 1);
        let mut line = left;
        line.push_span(Span::raw(" ".repeat(gap)));
        line.push_span(Span::styled(right, row.right.style));
        frame.render_widget(Paragraph::new(line), line_area);
        app.rows.push((line_area, i));
    }
    // Something is above or below.
    let edge = |frame: &mut Frame, y: u16, sign: &str| {
        let place = Rect {
            x: area.x,
            y,
            width: 1,
            height: 1,
        };
        frame.render_widget(Paragraph::new(Span::styled(sign.to_string(), dim())), place);
    };
    let total = app.total();
    if top > 0 {
        edge(frame, area.y, "↑");
    }
    if top + height < total && height > 0 {
        edge(frame, area.y + area.height - 1, "↓");
    }
}

/// A text that can be moved up and down.
fn pane(frame: &mut Frame, area: Rect, app: &mut App, lines: Vec<Line<'static>>) {
    let height = usize::from(area.height);
    let most = lines.len().saturating_sub(height);
    app.scroll = app.scroll.min(most);
    app.pane = area;
    let below = app.scroll < most;
    let shown: Vec<Line> = lines.into_iter().skip(app.scroll).take(height).collect();
    frame.render_widget(Paragraph::new(shown), area);
    if below && height > 1 {
        let place = Rect {
            y: area.y + area.height - 1,
            height: 1,
            ..area
        };
        frame.render_widget(Clear, place);
        frame.render_widget(
            Paragraph::new(Line::styled("↓ more", dim())).right_aligned(),
            place,
        );
    }
}

fn list_and_text(frame: &mut Frame, area: Rect, app: &mut App) {
    let area = if let View::Search { text, typing, .. } = app.view() {
        let [field, rest] =
            Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(area);
        let mut line = vec![
            Span::styled(" / ", accent().bold()),
            Span::raw(text.clone()),
        ];
        if *typing {
            line.push(Span::styled("█", accent()));
        }
        frame.render_widget(Paragraph::new(Line::from(line)), field);
        rest
    } else {
        area
    };
    if area.width < TWO_PANES {
        // Below the list only the most important about the entry; Enter shows all of it.
        let below: u16 = if area.height >= 14 { 5 } else { 0 };
        let [top, line, text] = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(u16::from(below > 0)),
            Constraint::Length(below.saturating_sub(1)),
        ])
        .areas(area);
        let rows = rows(app);
        list(frame, top, app, rows);
        if below > 0 {
            rule(frame, line, dim());
            let lines = short(app, inner(text).width.into());
            frame.render_widget(Paragraph::new(lines), inner(text));
        }
        return;
    }
    let left = (area.width * 45 / 100).clamp(34, 52);
    let [left, line, right] = Layout::horizontal([
        Constraint::Length(left),
        Constraint::Length(3),
        Constraint::Min(1),
    ])
    .areas(area);
    let rows = rows(app);
    list(frame, left, app, rows);
    let bars: Vec<Line> = (0..line.height)
        .map(|_| Line::styled(" │", dim()))
        .collect();
    frame.render_widget(Paragraph::new(bars), line);
    let right = Rect {
        width: right.width.saturating_sub(1),
        ..right
    };
    let lines = beside(app, right.width.into());
    pane(frame, right, app, lines);
}

/// How many entries of a page are on, and how many there are.
fn counted(app: &App, page: &str) -> (usize, usize) {
    let here = app.items.iter().filter(|i| i.page == page);
    here.fold((0, 0), |(on, all), i| {
        (on + usize::from(app.on.contains_key(&i.id)), all + 1)
    })
}

/// The sign of an entry and the word beside it.
fn state(app: &App, item: &Item) -> (Span<'static>, &'static str) {
    match app.on.get(&item.id) {
        Some(Some(Load::OnDemand)) => (Span::styled("◐ ", accent()), "when needed"),
        Some(Some(Load::Always)) => (Span::styled("● ", accent()), "always"),
        Some(None) => (Span::styled("● ", accent()), "on"),
        None if item.blocked.is_some() => (Span::styled("· ", dim()), "not here"),
        None => (Span::styled("○ ", dim()), ""),
    }
}

fn item_row(app: &App, item: &Item, page: bool) -> Row {
    let (sign, word) = state(app, item);
    let off = !app.on.contains_key(&item.id);
    let name = if off && item.blocked.is_some() {
        Span::styled(item.title.clone(), dim())
    } else {
        Span::raw(item.title.clone())
    };
    let right = if page {
        readable_page(&item.page)
    } else {
        word.into()
    };
    Row {
        left: vec![sign, name],
        right: Span::styled(right, dim()),
    }
}

fn rows(app: &App) -> Vec<Row> {
    match app.view() {
        View::Main(_) => app
            .entries()
            .iter()
            .map(|entry| match entry {
                Entry::Gap => Row::new("", ""),
                Entry::Profile => Row::new("Profile", app.profile_name()),
                Entry::Details => {
                    let filled = catalog::fields()
                        .iter()
                        .filter(|f| app.config.details.contains_key(&f.key))
                        .count();
                    Row::new(
                        "Your details",
                        format!("{filled} of {}", catalog::fields().len()),
                    )
                }
                Entry::Page(id) => {
                    let (on, all) = counted(app, id);
                    Row::new(readable_page(id), format!("{on} of {all}"))
                }
                Entry::Split(n) => Row::new("Split your CLAUDE.md", format!("{n} sections")),
                Entry::Save => Row::new("Save configuration", ""),
                Entry::Install => Row {
                    left: vec![Span::styled("Install", accent().bold())],
                    right: Span::styled(
                        if app.changed() {
                            "ready"
                        } else if app.update {
                            "update"
                        } else {
                            "nothing new"
                        },
                        dim(),
                    ),
                },
                Entry::Quit => Row::new("Quit", ""),
            })
            .collect(),
        View::Page { .. } => app
            .listed()
            .into_iter()
            .map(|n| item_row(app, &app.items[n], false))
            .collect(),
        View::Search { .. } => app
            .listed()
            .into_iter()
            .map(|n| item_row(app, &app.items[n], true))
            .collect(),
        View::Details(_) => catalog::fields()
            .iter()
            .map(|field| {
                let value = app.config.details.get(&field.key);
                Row::new(field.title.clone(), value.map_or("–", String::as_str))
            })
            .collect(),
        View::Profiles(_) => {
            let mut out: Vec<Row> = catalog::profiles()
                .iter()
                .map(|p| {
                    Row::new(
                        p.title.clone(),
                        if app.is_profile(&p.title) {
                            "chosen"
                        } else {
                            ""
                        },
                    )
                })
                .collect();
            out.push(Row::new("From a file …", ""));
            out
        }
        _ => Vec::new(),
    }
}

/// The titles of what is on, page by page.
fn overview(app: &App, on: &dyn Fn(&str) -> bool, max: usize) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for page in &app.pages {
        let titles: Vec<&str> = app
            .items
            .iter()
            .filter(|i| i.page == page.id && on(&i.id))
            .map(|i| i.title.as_str())
            .collect();
        if !titles.is_empty() {
            out.push(Line::styled(page.title.clone(), Style::new().bold()));
            out.extend(wrapped(&titles.join(", "), max, dim()));
        }
    }
    out
}

/// What stands beside the list.
fn beside(app: &App, max: usize) -> Vec<Line<'static>> {
    let plain = |text: &str| wrapped(text, max, Style::new());
    match app.view() {
        View::Main(spot) => match &app.entries()[spot.at] {
            Entry::Gap => Vec::new(),
            Entry::Profile => {
                let mut out = plain(
                    "Where to start from. A profile switches entries on; change what you like afterwards.",
                );
                out.push(Line::default());
                for profile in catalog::profiles() {
                    out.push(Line::styled(profile.title.clone(), Style::new().bold()));
                    out.extend(wrapped(&profile.summary, max, dim()));
                }
                out
            }
            Entry::Details => {
                let mut out = plain(
                    "What differs from person to person. A line of a preference that needs a detail you leave empty is left out.",
                );
                out.push(Line::default());
                for field in catalog::fields() {
                    let (value, style) = match app.config.details.get(&field.key) {
                        Some(value) => (value.as_str(), Style::new()),
                        None => ("–", dim()),
                    };
                    let head = format!("{}: ", field.title);
                    let value = cut(value, max.saturating_sub(width(&head)));
                    out.push(Line::from(vec![
                        Span::styled(head, dim()),
                        Span::styled(value, style),
                    ]));
                }
                out
            }
            Entry::Page(id) => {
                let page = app.pages.iter().find(|p| p.id == *id);
                let mut out = plain(page.map_or("", |p| p.summary.as_str()));
                out.push(Line::default());
                for item in app.items.iter().filter(|i| i.page == *id) {
                    let (sign, _) = state(app, item);
                    let style = if app.on.contains_key(&item.id) {
                        Style::new()
                    } else {
                        dim()
                    };
                    out.push(Line::from(vec![
                        sign,
                        Span::styled(cut(&item.title, max.saturating_sub(2)), style),
                    ]));
                }
                out
            }
            Entry::Split(n) => plain(&format!(
                "Your CLAUDE.md has {n} sections of your own. Each one becomes a file in claude.d that can be switched on and off like the others. Nothing gets lost: the changes are shown first, and there is a backup."
            )),
            Entry::Save => plain(
                "Writes what is chosen here into a file, for another computer or to give it to somebody. It holds your details too, but no passwords or keys.",
            ),
            Entry::Install => {
                let mut out = plain(
                    "Shows every change and makes a backup before it does anything. Files that you have changed yourself stay as they are.",
                );
                out.push(Line::default());
                out.extend(overview(app, &|id| app.on.contains_key(id), max));
                out
            }
            Entry::Quit => plain("Leaves the menu. Without Install nothing is changed."),
        },
        View::Details(spot) => {
            let field = &catalog::fields()[spot.at];
            let mut out = plain(&field.help);
            out.push(Line::default());
            match app.config.details.get(&field.key) {
                Some(value) => out.extend(wrapped(value, max, Style::new().bold())),
                None => out.push(Line::styled("Not filled in.", dim())),
            }
            if app.found.contains(&field.key) {
                out.push(Line::styled("Found on this computer.", dim()));
            }
            out.push(Line::default());
            out.extend(wrapped(&format!("Example: {}", field.example), max, dim()));
            out
        }
        View::Profiles(spot) => match catalog::profiles().get(spot.at) {
            Some(profile) => {
                let mut out = plain(&profile.summary);
                out.push(Line::default());
                let named = |id: &str| {
                    profile
                        .on
                        .iter()
                        .any(|o| o == id || o.starts_with(&format!("{id}:")))
                };
                out.extend(overview(app, &named, max));
                out
            }
            None => plain(
                "Reads a file that \"Save configuration\" has written, here or on another computer.",
            ),
        },
        _ => match app.current() {
            Some(item) => about(app, item, max),
            None => vec![Line::styled("Nothing fits.", dim())],
        },
    }
}

/// How an entry is loaded, what it costs and what goes with it.
fn facts(app: &App, item: &Item, max: usize) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    let mut say = |text: String, style: Style| out.extend(wrapped(&text, max, style));
    let cost = format!("about {} tokens", grouped(item.tokens));
    if item.load.is_some() {
        let load = app.on.get(&item.id).copied().flatten().or(item.load);
        say(
            match load {
                Some(Load::OnDemand) => format!("Read only when it is needed, {cost}."),
                _ => format!("Read in every session, {cost}."),
            },
            dim(),
        );
        if item.repeat {
            let every = grouped(app.config.reminder.every_tokens as usize);
            let how = if app.on.contains_key("hook/rules-reminder") {
                format!("Sent again every {every} tokens.")
            } else {
                "Sent again and again if the hook \"Rules reminder\" is on.".into()
            };
            say(how, dim());
        }
    } else if item.kind == Kind::Skill {
        say(
            format!("Only its description is in every session, {cost}."),
            dim(),
        );
    }
    let title = |id: &String| {
        app.items
            .iter()
            .find(|i| i.id == *id)
            .map(|i| i.title.clone())
    };
    let against: Vec<String> = item.conflicts.iter().filter_map(title).collect();
    if !against.is_empty() {
        say(
            format!("Says the opposite of: {}.", against.join(", ")),
            dim(),
        );
    }
    let with: Vec<String> = item.requires.iter().filter_map(title).collect();
    if !with.is_empty() {
        say(format!("Switches on with it: {}.", with.join(", ")), dim());
    }
    match item.kind {
        Kind::Preference(Origin::Own) => say(
            format!("Your own file: ~/.claude/claude.d/{}.md", item.id),
            dim(),
        ),
        Kind::Preference(Origin::Changed) => say(
            format!(
                "Changed by you, updates leave it alone: ~/.claude/claude.d/{}.md",
                item.id
            ),
            dim(),
        ),
        _ => {}
    }
    let warn = Style::new().fg(Color::Yellow);
    if let Some(why) = item
        .blocked
        .as_ref()
        .filter(|_| !app.on.contains_key(&item.id))
    {
        say(why.clone(), warn);
    }
    if let Some(hint) = &item.hint {
        say(hint.clone(), warn);
    }
    out
}

/// All about an entry.
fn about(app: &App, item: &Item, max: usize) -> Vec<Line<'static>> {
    let (sign, word) = state(app, item);
    let word = if word.is_empty() { "off" } else { word };
    let title = cut(&item.title, max.saturating_sub(width(word) + 4));
    let gap = max.saturating_sub(2 + width(&title) + width(word));
    let mut out = vec![Line::from(vec![
        sign,
        Span::raw(title).bold(),
        Span::raw(" ".repeat(gap)),
        Span::styled(word, dim()),
    ])];
    out.extend(wrapped(&item.summary, max, Style::new()));
    out.push(Line::default());
    let facts = facts(app, item, max);
    if !facts.is_empty() {
        out.extend(facts);
        out.push(Line::default());
    }
    out.extend(markdown(&item.text, max, code()));
    out
}

/// The few lines below the list on a narrow screen.
fn short(app: &App, max: usize) -> Vec<Line<'static>> {
    match app.current() {
        Some(item) => {
            let mut out = wrapped(&item.summary, max, Style::new());
            out.extend(facts(app, item, max));
            out
        }
        None => beside(app, max),
    }
}

fn plan_lines(plan: &Plan, max: usize) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for (heading, lines) in &plan.shown {
        out.push(Line::styled(heading.clone(), Style::new().bold()));
        for line in lines {
            for (i, mut part) in wrapped(line, max.saturating_sub(4), Style::new())
                .into_iter()
                .enumerate()
            {
                part.spans
                    .insert(0, Span::raw(if i == 0 { "  " } else { "    " }));
                out.push(part);
            }
        }
        out.push(Line::default());
    }
    for note in &plan.notes {
        out.extend(wrapped(note, max, Style::new().fg(Color::Yellow)));
    }
    out
}

/// Buttons side by side; the chosen one stands out.
fn buttons(frame: &mut Frame, area: Rect, app: &mut App, names: &[&str], at: usize) {
    let mut x = area.x + 1;
    for (i, name) in names.iter().enumerate() {
        let text = format!(" {name} ");
        let place = Rect {
            x,
            y: area.y,
            width: (width(&text) as u16).min((area.x + area.width).saturating_sub(x)),
            height: 1,
        };
        let style = if i == at {
            accent().bold().reversed()
        } else {
            dim()
        };
        frame.render_widget(Paragraph::new(Span::styled(text, style)), place);
        app.rows.push((place, i));
        x += place.width + 2;
    }
}

fn review(frame: &mut Frame, area: Rect, app: &mut App) {
    let [text, _, foot] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let View::Review(review) = app.view() else {
        return;
    };
    let lines = plan_lines(&review.plan, inner(text).width.into());
    let (go, back) = (
        if review.aside { "Split" } else { "Install" },
        usize::from(review.back),
    );
    pane(frame, inner(text), app, lines);
    buttons(frame, foot, app, &[go, "Back"], back);
}

fn work(frame: &mut Frame, area: Rect, app: &mut App) {
    let [text, _, foot] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let sign = SPINNER[(app.started.elapsed().as_millis() / 140) as usize % SPINNER.len()];
    let max = usize::from(inner(text).width);
    let View::Work(work) = app.view() else { return };
    let Work { lines, result, .. } = work;
    let mut out: Vec<Line> = Vec::new();
    let done = result.is_some();
    for (i, line) in lines.iter().enumerate() {
        let last = i + 1 == lines.len() && !done;
        let sign = if last {
            Span::styled(format!("{sign} "), accent())
        } else {
            Span::styled("✔ ", dim())
        };
        for (n, mut part) in wrapped(line, max.saturating_sub(2), Style::new())
            .into_iter()
            .enumerate()
        {
            part.spans.insert(
                0,
                if n == 0 {
                    sign.clone()
                } else {
                    Span::raw("  ")
                },
            );
            out.push(part);
        }
    }
    if lines.is_empty() && !done {
        out.push(Line::styled(format!("{sign} Starting"), accent()));
    }
    let warn = Style::new().fg(Color::Yellow);
    let bad = Style::new().fg(Color::Red);
    match result {
        None => {}
        Some(Err(error)) => {
            out.push(Line::default());
            out.extend(wrapped(&format!("Nothing was finished: {error}"), max, bad));
        }
        Some(Ok(report)) => {
            out.push(Line::default());
            for failed in &report.failed {
                out.extend(wrapped(&format!("Failed: {failed}"), max, bad));
            }
            for note in &report.notes {
                out.extend(wrapped(note, max, warn));
            }
            if !report.failed.is_empty() || !report.notes.is_empty() {
                out.push(Line::default());
            }
            let end = if report.failed.is_empty() {
                "Done. New sessions of Claude Code use it."
            } else {
                "The rest is done. Install again to try what failed once more."
            };
            out.extend(wrapped(end, max, Style::new().bold()));
        }
    }
    if !done {
        // The newest line stays in sight.
        app.scroll = usize::MAX / 2;
    }
    pane(frame, inner(text), app, out);
    if done {
        buttons(frame, foot, app, &["Close"], 0);
    }
}

fn footer(frame: &mut Frame, area: Rect, app: &App) {
    if let Some((text, bad)) = &app.status {
        let style = if *bad {
            Style::new().fg(Color::Yellow)
        } else {
            accent()
        };
        let text = cut(text, usize::from(area.width).saturating_sub(2));
        frame.render_widget(
            Paragraph::new(Line::styled(format!(" {text}"), style)),
            area,
        );
        return;
    }
    let hints: &[(&str, &str)] = match (&app.dialog, app.view()) {
        (Some(Dialog::Input { .. }), _) => {
            &[("enter", "done"), ("esc", "cancel"), ("ctrl+u", "clear")]
        }
        (Some(Dialog::Leave), _) => &[("y", "leave"), ("n", "stay")],
        (Some(Dialog::Sure { .. }), _) => &[("y", "switch it on"), ("n", "leave it off")],
        (Some(Dialog::Help), _) => &[("any key", "back")],
        (_, View::Main(_)) => &[
            ("↑↓", "move"),
            ("enter", "open"),
            ("/", "search"),
            ("i", "install"),
            ("?", "help"),
            ("q", "quit"),
        ],
        (_, View::Search { typing: true, .. }) => &[("enter", "to the list"), ("esc", "back")],
        (_, View::Page { .. } | View::Search { .. }) => &[
            ("space", "on/off"),
            ("a", "always/when needed"),
            ("enter", "read"),
            ("esc", "back"),
            ("/", "search"),
            ("?", "help"),
        ],
        (_, View::Details(_)) => &[("enter", "change"), ("esc", "back"), ("?", "help")],
        (_, View::Profiles(_)) => &[("enter", "choose"), ("esc", "back"), ("?", "help")],
        (_, View::Text(_)) => &[
            ("↑↓", "scroll"),
            ("space", "on/off"),
            ("a", "always/when needed"),
            ("esc", "back"),
        ],
        (_, View::Review(_)) => &[
            ("enter", "choose"),
            ("←→", "button"),
            ("↑↓", "scroll"),
            ("esc", "back"),
        ],
        (_, View::Work(work)) if work.result.is_some() => &[("enter", "close"), ("↑↓", "scroll")],
        (_, View::Work(_)) => &[],
    };
    let mut line = vec![Span::raw(" ")];
    let mut used = 1;
    for (i, (key, what)) in hints.iter().enumerate() {
        let sep = if i > 0 { " · " } else { "" };
        let long = width(sep) + width(key) + 1 + width(what);
        if used + long > usize::from(area.width) {
            break;
        }
        used += long;
        line.push(Span::styled(sep, dim()));
        line.push(Span::raw(*key));
        line.push(Span::styled(format!(" {what}"), dim()));
    }
    frame.render_widget(Paragraph::new(Line::from(line)), area);
}

const HELP: &[(&str, &str)] = &[
    ("↑ ↓, j k", "move; Page up and down, Home, End"),
    ("enter, →", "open a page, read a text"),
    ("space", "switch an entry on or off"),
    ("a", "read it in every session, or only when it is needed"),
    ("/", "search in all entries"),
    ("i", "install: shows the changes first"),
    ("s", "save the configuration to a file"),
    ("esc, ←", "back"),
    ("q", "back, on the first page quit"),
    ("● ◐ ○ ·", "on, on when needed, off, not for this computer"),
];

/// A sheet over the lower part of the page.
fn dialog(frame: &mut Frame, body: Rect, app: &App) {
    let max = usize::from(body.width).saturating_sub(2);
    let (title, lines): (String, Vec<Line>) = match &app.dialog {
        None => return,
        Some(Dialog::Help) => {
            let lines = HELP
                .iter()
                .map(|(key, what)| {
                    Line::from(vec![
                        Span::styled(format!("{key:<10}"), accent()),
                        Span::raw(cut(what, max.saturating_sub(11))),
                    ])
                })
                .collect();
            ("Keys".into(), lines)
        }
        Some(Dialog::Leave) => (
            "Quit".into(),
            wrapped(
                "Leave without installing? What you have chosen here is not kept.",
                max,
                Style::new(),
            ),
        ),
        Some(Dialog::Sure {
            title, question, ..
        }) => (title.clone(), wrapped(question, max, Style::new())),
        Some(Dialog::Input {
            title,
            help,
            text,
            purpose,
        }) => {
            let mut lines = wrapped(help, max, dim());
            if matches!(purpose, Purpose::Detail(_)) {
                lines.extend(wrapped("Leave it empty if you do not need it.", max, dim()));
            }
            lines.push(Line::default());
            // The end of a long text is what is being typed.
            let room = max.saturating_sub(4);
            let mut shown: String = text.clone();
            while width(&shown) > room {
                shown.remove(0);
            }
            lines.push(Line::from(vec![
                Span::styled("❯ ", accent().bold()),
                Span::raw(shown),
                Span::styled("█", accent()),
            ]));
            (title.clone(), lines)
        }
    };
    let height = (lines.len() as u16 + 2).min(body.height);
    let area = Rect {
        y: body.y + body.height - height,
        height,
        ..body
    };
    frame.render_widget(Clear, area);
    let [line, rest] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
    let used = 5 + width(&title);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("── ", accent()),
            Span::raw(title).bold(),
            Span::styled(
                format!(
                    " {}",
                    "─".repeat(usize::from(line.width).saturating_sub(used - 1))
                ),
                accent(),
            ),
        ])),
        line,
    );
    frame.render_widget(Paragraph::new(lines), inner(rest));
}
