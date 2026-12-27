use super::*;
use ratatui::{Terminal, backend::TestBackend};
use std::{path::PathBuf, sync::atomic::AtomicUsize};

/// A home of its own for each test.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("cc-multitool-menu-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }

    fn app(&self) -> App {
        let paths = Paths::of(self.0.clone(), None);
        let program = Program {
            path: "/usr/bin/cc-multitool".into(),
            copy_from: None,
        };
        App::new(&paths, program).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn drawn(app: &mut App, wide: u16, high: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(wide, high)).unwrap();
    terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    let buffer = terminal.backend().buffer().clone();
    (0..high)
        .map(|y| {
            let line: String = (0..wide).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_string() + "\n"
        })
        .collect()
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        let code = match c {
            '\n' => KeyCode::Enter,
            '\x1b' => KeyCode::Esc,
            '\t' => KeyCode::Tab,
            c => KeyCode::Char(c),
        };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

fn open_page(app: &mut App, id: &str) {
    app.open(View::Page {
        id: id.into(),
        spot: Spot::default(),
    });
}

#[test]
fn the_first_start_proposes_the_first_profile() {
    let home = Home::new();
    std::fs::create_dir_all(home.0.join("code")).unwrap();
    let mut app = home.app();
    assert_eq!(app.profile_name(), "Recommended");
    assert!(app.changed() && app.on.contains_key("output/short-replies"));
    assert!(app.found.contains("projects_dir"));
    let screen = drawn(&mut app, 100, 40);
    for text in [
        "Profile",
        "Recommended",
        "Output and tokens",
        "4 of 5",
        "Install",
        "tokens in every session",
    ] {
        assert!(screen.contains(text), "{text} is missing:\n{screen}");
    }
}

#[test]
fn every_page_can_be_drawn_at_every_size() {
    let home = Home::new();
    std::fs::create_dir_all(home.0.join(".claude")).unwrap();
    std::fs::write(
        home.0.join(".claude/CLAUDE.md"),
        "# Mine\n\n## One\n- a\n\n## Two\n- b\n",
    )
    .unwrap();
    let mut app = home.app();
    assert_eq!(app.sections, 2);
    let mut views: Vec<View> = app
        .pages
        .iter()
        .map(|p| View::Page {
            id: p.id.clone(),
            spot: Spot { at: 1, top: 0 },
        })
        .collect();
    views.extend(app.items.iter().map(|i| View::Text(i.id.clone())));
    views.push(View::Details(Spot { at: 5, top: 0 }));
    views.push(View::Profiles(Spot { at: 2, top: 0 }));
    views.push(View::Search {
        text: "git".into(),
        typing: true,
        spot: Spot::default(),
    });
    let sizes = [(120, 40), (80, 24), (50, 20), (30, 8), (10, 4), (1, 1)];
    for (wide, high) in sizes {
        for at in 0..app.entries().len() {
            app.go(at, true);
            drawn(&mut app, wide, high);
        }
        press(&mut app, "i");
        drawn(&mut app, wide, high);
        press(&mut app, "\x1b?");
        drawn(&mut app, wide, high);
        press(&mut app, "x");
    }
    for view in views {
        app.open(view);
        for (wide, high) in sizes {
            drawn(&mut app, wide, high);
        }
        app.back();
    }
}

#[test]
fn an_entry_is_switched_with_what_belongs_to_it() {
    let home = Home::new();
    let mut app = home.app();
    open_page(&mut app, "working");
    let place = |app: &App, id: &str| {
        app.listed()
            .iter()
            .position(|n| app.items[*n].id == id)
            .unwrap()
    };
    assert!(app.on.contains_key("working/test-before-done"));
    let at = place(&app, "working/build-not-test");
    app.go(at, true);
    press(&mut app, " ");
    assert!(
        app.on.contains_key("working/build-not-test")
            && !app.on.contains_key("working/test-before-done")
    );
    assert!(app.status.as_ref().unwrap().0.contains("opposite"));
    assert_eq!(app.profile_name(), "Recommended, changed");
    press(&mut app, "a");
    assert_eq!(app.on["working/build-not-test"], Some(Load::OnDemand));
    press(&mut app, "a ");
    assert!(!app.on.contains_key("working/build-not-test"));
    // Needs a detail, which it says.
    let at = place(&app, "working/follow-my-projects");
    app.go(at, true);
    press(&mut app, " ");
    let screen = drawn(&mut app, 110, 40);
    assert!(
        app.on.contains_key("working/follow-my-projects"),
        "{screen}"
    );
}

#[test]
fn what_uses_up_the_limits_asks_first() {
    let home = Home::new();
    let helpers = |app: &mut App| {
        open_page(app, "skills");
        let listed = app.listed();
        let at = listed
            .iter()
            .position(|n| app.items[*n].id == "command/helpers");
        app.go(at.unwrap(), true);
    };
    let is_on = |app: &App| app.on.contains_key("command/helpers");
    let mut app = home.app();
    helpers(&mut app);
    assert!(!is_on(&app));
    press(&mut app, " ");
    let screen = drawn(&mut app, 100, 30);
    assert!(!is_on(&app) && screen.contains("Are you sure?"), "{screen}");
    // Enter and space are pressed too easily.
    press(&mut app, "\n ");
    assert!(!is_on(&app) && app.dialog.is_some());
    press(&mut app, "n");
    assert!(!is_on(&app) && app.dialog.is_none());
    press(&mut app, " y");
    assert!(is_on(&app) && app.dialog.is_none());
    press(&mut app, " ");
    assert!(!is_on(&app) && app.dialog.is_none());

    // On a big plan there is no question.
    let account = r#"{"oauthAccount": {"organizationType": "claude_max"}}"#;
    std::fs::write(home.0.join(".claude.json"), account).unwrap();
    let mut app = home.app();
    helpers(&mut app);
    press(&mut app, " ");
    assert!(is_on(&app) && app.dialog.is_none());
}

#[test]
fn a_detail_brings_what_waited_for_it() {
    let home = Home::new();
    let mut app = home.app();
    press(&mut app, "\n");
    let author = catalog::profiles()
        .iter()
        .position(|p| p.title == "TheElevatedOne")
        .unwrap();
    app.go(author, true);
    press(&mut app, "\n");
    assert_eq!(app.profile_name(), "TheElevatedOne");
    assert!(!app.on.contains_key("desktop/latest-screenshot"));
    press(&mut app, "j\n");
    assert!(matches!(app.view(), View::Details(_)));
    let at = catalog::fields()
        .iter()
        .position(|f| f.key == "screenshots_dir")
        .unwrap();
    app.go(at, true);
    press(&mut app, "\n~/shots\n");
    assert_eq!(app.config.details["screenshots_dir"], "~/shots");
    assert!(app.on.contains_key("desktop/latest-screenshot"));
    assert_eq!(app.profile_name(), "TheElevatedOne");
    // Emptied again.
    press(&mut app, "\n");
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    press(&mut app, "\n");
    assert!(!app.config.details.contains_key("screenshots_dir"));
    assert!(!app.on.contains_key("desktop/latest-screenshot"));
}

#[test]
fn searching_finds_entries_of_all_pages() {
    let home = Home::new();
    let mut app = home.app();
    press(&mut app, "/pull request");
    let found: Vec<String> = app
        .listed()
        .iter()
        .map(|n| app.items[*n].id.clone())
        .collect();
    assert!(found.contains(&"skill/github-gh".to_string()), "{found:?}");
    let screen = drawn(&mut app, 80, 24);
    assert!(screen.contains("/ pull request"), "{screen}");
    press(&mut app, "\n\n");
    assert!(matches!(app.view(), View::Text(_)));
    press(&mut app, "\x1b\x1b");
    assert!(matches!(app.view(), View::Main(_)));
}

#[test]
fn installing_shows_the_changes_and_then_makes_them() {
    let home = Home::new();
    let mut app = home.app();
    let minimal = catalog::profiles()
        .iter()
        .find(|p| p.title == "Minimal")
        .unwrap();
    app.choose(minimal).unwrap();
    press(&mut app, "i");
    let screen = drawn(&mut app, 100, 30);
    assert!(
        screen.contains("Switched on") && screen.contains("Short replies"),
        "{screen}"
    );
    assert!(!home.0.join(".claude").exists());
    // First back, then yes.
    press(&mut app, "\t\ni\n");
    let start = Instant::now();
    while matches!(app.view(), View::Work(work) if work.result.is_none()) {
        assert!(start.elapsed() < Duration::from_secs(60));
        app.listen();
        thread::sleep(Duration::from_millis(5));
    }
    let screen = drawn(&mut app, 100, 30);
    assert!(screen.contains("Done."), "{screen}");
    press(&mut app, "\n");
    assert!(matches!(app.view(), View::Main(_)) && !app.changed());
    assert!(
        home.0
            .join(".claude/claude.d/output/short-replies.md")
            .exists()
    );
    assert!(drawn(&mut app, 100, 30).contains("nothing new"));
    // Another version brings another text: the menu says so.
    let file = home.0.join(".claude/claude.d/languages/rust.md");
    std::fs::remove_file(file).unwrap();
    let mut later = home.app();
    assert!(later.update && !later.changed());
    assert!(drawn(&mut later, 100, 30).contains("update"));
    press(&mut app, "i\n");
    while matches!(app.view(), View::Work(work) if work.result.is_none()) {
        app.listen();
        thread::sleep(Duration::from_millis(5));
    }
    press(&mut app, "\n");
    assert!(!app.update);
    // Nothing is left to do, and leaving asks nothing.
    press(&mut app, "i");
    assert!(app.status.as_ref().unwrap().0.contains("already"));
    press(&mut app, "q");
    assert!(app.quit);
}

#[test]
fn leaving_with_changes_asks_first() {
    let home = Home::new();
    let mut app = home.app();
    press(&mut app, "q");
    assert!(!app.quit && matches!(app.dialog, Some(Dialog::Leave)));
    press(&mut app, "n");
    assert!(!app.quit && app.dialog.is_none());
    press(&mut app, "qy");
    assert!(app.quit);
}

#[test]
fn a_configuration_is_saved_and_read_again() {
    let home = Home::new();
    let mut app = home.app();
    let on = app.on.clone();
    press(&mut app, "s\n");
    assert!(
        home.0.join("cc-multitool.toml").exists(),
        "{:?}",
        app.status
    );
    let empty = catalog::profiles()
        .iter()
        .find(|p| p.title == "Empty")
        .unwrap();
    app.choose(empty).unwrap();
    assert!(app.on.is_empty() || app.on.keys().all(|id| id.starts_with("tool/")));
    app.answer(Purpose::Load, "~/cc-multitool.toml").unwrap();
    assert_eq!(app.on, on);
}

#[test]
fn the_mouse_opens_switches_and_goes_back() {
    let home = Home::new();
    let mut app = home.app();
    drawn(&mut app, 100, 40);
    let entries = app.entries();
    let output = entries
        .iter()
        .position(|e| *e == Entry::Page("output".into()))
        .unwrap();
    let click = |app: &mut App, column: u16, row: u16| {
        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        })
    };
    let row = app.rows.iter().find(|(_, at)| *at == output).unwrap().0;
    click(&mut app, row.x + 6, row.y);
    assert!(matches!(app.view(), View::Page { .. }));
    drawn(&mut app, 100, 40);
    let was = app.on.contains_key("output/filter-tool-output");
    let second = app.rows[1].0;
    click(&mut app, second.x + 3, second.y);
    assert_ne!(app.on.contains_key("output/filter-tool-output"), was);
    click(&mut app, 5, 0);
    assert!(matches!(app.view(), View::Main(_)));
}
