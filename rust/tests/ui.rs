//! The whole program on a fake 100x30 terminal, driven by key presses, like a user would.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use common::Ui;
use daycommander::app::Modal;
use daycommander::settings::AppSettings;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

fn dirs() -> (tempfile::TempDir, tempfile::TempDir) {
    let left = tempfile::tempdir().unwrap();
    let right = tempfile::tempdir().unwrap();
    fs::write(left.path().join("readme.txt"), "hello from the left").unwrap();
    fs::create_dir(left.path().join("docs")).unwrap();
    fs::write(left.path().join("docs").join("guide.md"), "# Guide\nline two\n").unwrap();
    (left, right)
}

fn set_time(path: &Path, secs_ago: u64) {
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(secs_ago)).unwrap();
}

#[test]
fn start_screen_shows_both_panels_menu_and_key_bar() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    let s = ui.screen();
    assert!(s.contains("Left") && s.contains("File") && s.contains("Command") && s.contains("Options"));
    assert!(s.contains("/docs"));
    assert!(s.contains("readme.txt"));
    assert!(s.contains("UP--DIR"));
    assert!(s.contains("1Help") && s.contains("5Copy") && s.contains("10Quit"));
    assert!(s.contains(&format!("{}>", l.path().display())), "command prompt shows the active directory");
}

#[test]
fn enter_opens_a_directory_and_backspace_goes_back() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("docs");
    ui.enter();
    assert_eq!(ui.app.active_panel().path(), l.path().join("docs"));
    assert!(ui.screen().contains("guide.md"));
    // Long paths are shortened to "...", so look at the end of the prompt only.
    assert!(ui.screen().contains(&format!("{}docs>", std::path::MAIN_SEPARATOR)));
    ui.key(KeyCode::Backspace);
    assert_eq!(ui.app.active_panel().path(), l.path());
    assert_eq!(ui.current_name(), "docs", "the cursor goes back to the directory we came from");
}

#[test]
fn tab_switches_panels() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    assert_eq!(ui.app.active, 0);
    ui.key(KeyCode::Tab);
    assert_eq!(ui.app.active, 1);
    assert!(ui.screen().contains(&format!("{}>", r.path().display())));
}

#[test]
fn f7_makes_a_directory_and_focuses_it() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.f(7);
    assert!(ui.screen().contains("Make directory"));
    ui.type_text("new folder");
    ui.enter();
    assert!(l.path().join("new folder").is_dir());
    assert_eq!(ui.current_name(), "new folder");
    assert!(ui.app.modals.is_empty());
}

#[test]
fn f5_copies_to_the_other_panel() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("docs");
    ui.f(5);
    let s = ui.screen();
    assert!(s.contains("Copy \"docs\" to:"));
    assert!(s.contains(&r.path().display().to_string()));
    ui.enter();
    ui.wait_idle();
    assert_eq!(fs::read_to_string(r.path().join("docs").join("guide.md")).unwrap(), "# Guide\nline two\n");
    assert!(l.path().join("docs").exists(), "copy keeps the source");
    assert!(ui.screen().contains("/docs"), "the other panel shows the copy");
}

#[test]
fn f5_with_selection_copies_every_selected_file() {
    let (l, r) = dirs();
    fs::write(l.path().join("b.txt"), "b").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.key(KeyCode::Char('+'));
    ui.type_text("*.txt");
    ui.enter();
    assert_eq!(ui.app.active_panel().selected_count(), 2);
    assert!(ui.screen().contains("in 2 file(s)"));
    ui.f(5);
    assert!(ui.screen().contains("2 files/directories"));
    ui.enter();
    ui.wait_idle();
    assert!(r.path().join("readme.txt").exists() && r.path().join("b.txt").exists());
    assert!(!r.path().join("docs").exists());
    assert_eq!(ui.app.active_panel().selected_count(), 0, "a successful copy clears the selection");
}

#[test]
fn insert_and_star_change_the_selection() {
    let (l, r) = dirs();
    fs::write(l.path().join("b.txt"), "b").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.key(KeyCode::Insert);
    assert_eq!(ui.app.active_panel().selected_count(), 1);
    assert!(ui.screen().contains("*readme.txt"));
    ui.key(KeyCode::Char('*'));
    // Like mc: "*" inverts files only, directories stay as they are.
    assert_eq!(ui.app.active_panel().selected_count(), 1, "invert: b.txt instead of readme.txt");
    assert!(ui.screen().contains("*b.txt"));
    assert!(!ui.screen().contains("*docs"));
    ui.key(KeyCode::Char('\\'));
    ui.enter();
    assert_eq!(ui.app.active_panel().selected_count(), 0);
}

fn copy_with_conflict(answer: impl FnOnce(&mut Ui)) -> (tempfile::TempDir, tempfile::TempDir, Ui) {
    let (l, r) = dirs();
    fs::write(r.path().join("readme.txt"), "old right").unwrap();
    set_time(&r.path().join("readme.txt"), 3600);
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(5);
    ui.enter();
    ui.wait_until("the overwrite question", |ui| ui.app.modals.iter().any(|m| matches!(m, Modal::Conflict { .. })));
    let s = ui.screen();
    assert!(s.contains("Target file \"readme.txt\" already exists!"), "{s}");
    assert!(s.contains("the new file is newer"));
    assert!(s.contains("[>No<]"), "No has the focus");
    answer(&mut ui);
    ui.wait_idle();
    (l, r, ui)
}

#[test]
fn overwrite_question_enter_keeps_the_existing_file() {
    let (_l, r, _ui) = copy_with_conflict(|ui| ui.enter());
    assert_eq!(fs::read_to_string(r.path().join("readme.txt")).unwrap(), "old right");
}

#[test]
fn overwrite_question_y_overwrites() {
    let (_l, r, ui) = copy_with_conflict(|ui| ui.key(KeyCode::Char('y')));
    assert_eq!(fs::read_to_string(r.path().join("readme.txt")).unwrap(), "hello from the left");
    assert!(ui.app.modals.is_empty());
}

#[test]
fn overwrite_question_older_overwrites_only_older_files() {
    let (_l, r, _ui) = copy_with_conflict(|ui| ui.key(KeyCode::Char('o')));
    assert_eq!(fs::read_to_string(r.path().join("readme.txt")).unwrap(), "hello from the left");
}

#[test]
fn overwrite_question_esc_aborts_and_says_so() {
    let (_l, r, mut ui) = copy_with_conflict(|ui| ui.esc());
    assert_eq!(fs::read_to_string(r.path().join("readme.txt")).unwrap(), "old right");
    assert!(ui.screen().contains("Stopped"));
    ui.enter();
    assert!(ui.app.modals.is_empty());
}

#[test]
fn no_question_when_overwrite_confirmation_is_off() {
    let (l, r) = dirs();
    fs::write(r.path().join("readme.txt"), "old right").unwrap();
    let settings = AppSettings { confirm_overwrite: false, ..AppSettings::default() };
    let mut ui = Ui::with_settings(l.path(), r.path(), settings);
    ui.focus("readme.txt");
    ui.f(5);
    ui.enter();
    ui.wait_idle();
    assert_eq!(fs::read_to_string(r.path().join("readme.txt")).unwrap(), "hello from the left");
}

#[test]
fn f6_moves_to_the_other_panel() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("docs");
    ui.f(6);
    assert!(ui.screen().contains("Move/rename \"docs\" to:"));
    ui.enter();
    ui.wait_idle();
    assert!(!l.path().join("docs").exists());
    assert!(r.path().join("docs").join("guide.md").exists());
}

#[test]
fn f6_renames_in_place() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(6);
    // The prefilled path is replaced by the first key typed.
    ui.type_text("notes.txt");
    ui.enter();
    assert!(l.path().join("notes.txt").exists());
    assert!(!l.path().join("readme.txt").exists());
    assert_eq!(ui.current_name(), "notes.txt");
}

#[test]
fn f8_deletes_after_confirmation() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("docs");
    ui.f(8);
    assert!(ui.screen().contains("Delete \"docs\"?"));
    ui.key(KeyCode::Char('n'));
    assert!(l.path().join("docs").exists(), "No keeps it");
    ui.f(8);
    ui.enter();
    ui.wait_idle();
    assert!(!l.path().join("docs").exists());
    assert!(!ui.screen().contains("/docs"));
}

#[test]
fn f3_views_a_file_and_f4_in_the_viewer_shows_hex() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(3);
    let s = ui.screen();
    assert!(s.contains("hello from the left"));
    assert!(s.contains("TEXT"));
    ui.f(4);
    let s = ui.screen();
    assert!(s.contains("HEX"));
    assert!(s.contains("68 65 6c 6c 6f") || s.contains("68 65 6C 6C 6F"), "{s}");
    ui.esc();
    assert!(ui.app.modals.is_empty());
    assert!(ui.screen().contains("10Quit"));
}

#[test]
fn f4_asks_for_the_editor() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(4);
    match &ui.app.external {
        Some(daycommander::shell::External::Edit { path, .. }) => assert_eq!(path, &l.path().join("readme.txt")),
        other => panic!("expected an edit request, got {other:?}"),
    }
}

#[test]
fn command_line_cd_changes_directory_and_other_commands_go_to_the_shell() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.type_text("cd docs");
    assert!(ui.screen().contains("> cd docs"));
    ui.enter();
    assert_eq!(ui.app.active_panel().path(), l.path().join("docs"));
    assert!(ui.screen().contains(&format!("{}docs>", std::path::MAIN_SEPARATOR)), "the prompt follows cd");

    ui.type_text("echo hi");
    ui.enter();
    match ui.app.external.take() {
        Some(daycommander::shell::External::Run { command, cwd }) => {
            assert_eq!(command, "echo hi");
            assert_eq!(cwd, l.path().join("docs"));
        }
        other => panic!("expected a command, got {other:?}"),
    }
    ui.app.after_external(None);
    assert!(ui.app.command.is_empty());
}

#[test]
fn f9_opens_the_menu_and_hot_keys_run_items() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.f(9);
    assert!(ui.screen().contains("Sort order..."));
    ui.key(KeyCode::Right);
    let s = ui.screen();
    assert!(s.contains("Rename/Move") && s.contains("Invert selection"));
    ui.key(KeyCode::Char('m')); // Mkdir
    assert!(ui.app.menu.is_none());
    assert!(ui.screen().contains("Make directory"));
    ui.esc();
    ui.f(9);
    ui.esc();
    assert!(ui.app.menu.is_none() && ui.app.modals.is_empty());
}

#[test]
fn sort_by_size_from_the_left_menu() {
    let (l, r) = dirs();
    fs::write(l.path().join("big.bin"), vec![0u8; 5000]).unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.f(9);
    ui.enter(); // Left > Sort order...
    assert!(ui.screen().contains("Sort order"));
    while !ui.screen().contains("Size") {
        ui.key(KeyCode::Down);
    }
    let pick = ui.app.modals.last().and_then(|m| match m {
        Modal::Choose { items, .. } => items.iter().position(|i| i.contains("Size")),
        _ => None,
    });
    for _ in 0..pick.unwrap() {
        ui.key(KeyCode::Down);
    }
    ui.enter();
    let names: Vec<String> = ui.app.active_panel().entries().iter().map(|e| e.name.clone()).collect();
    let files: Vec<&String> = names.iter().filter(|n| n.contains('.') && *n != "..").collect();
    assert_eq!(files.first().map(|s| s.as_str()), Some("big.bin"), "{names:?}");
}

#[test]
fn ctrl_u_swaps_panels() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.ctrl('u');
    assert_eq!(ui.app.panels[0].path(), r.path());
    assert_eq!(ui.app.panels[1].path(), l.path());
}

#[test]
fn alt_f7_finds_files_by_name_and_content() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.alt_f(7);
    assert!(ui.screen().contains("Find file"));
    // The form starts on the file name mask, prefilled: typing replaces it.
    ui.type_text("*.md");
    ui.key(KeyCode::Tab); // content
    ui.type_text("two");
    ui.enter();
    ui.wait_until("the search", |ui| ui.screen().contains("Finished"));
    let s = ui.screen();
    assert!(s.contains("guide.md:2: line two"), "{s}");
    assert!(s.contains("1 found"));
    // Enter: go to the file in the panel.
    ui.enter();
    assert!(ui.app.modals.is_empty());
    assert_eq!(ui.app.active_panel().path(), l.path().join("docs"));
    assert_eq!(ui.current_name(), "guide.md");
}

#[test]
fn find_reports_a_bad_start_directory_and_keeps_the_form() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.alt_f(7);
    ui.key(KeyCode::BackTab); // start directory
    ui.ctrl('u');
    ui.type_text("/no/such/place");
    ui.enter();
    assert!(ui.screen().contains("Directory not found"));
    ui.enter();
    assert!(matches!(ui.app.modals.last(), Some(Modal::Find(_))));
}

#[test]
fn filter_hides_other_files() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.f(9);
    ui.key(KeyCode::Char('f'));
    ui.type_text("*.md");
    ui.enter();
    let s = ui.screen();
    assert!(s.contains("[*.md]"));
    assert!(!s.contains("readme.txt"));
    assert!(s.contains("/docs"), "directories stay visible");
}

#[test]
fn quit_asks_first_and_saves_the_setup() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("docs");
    ui.enter();
    ui.f(10);
    assert!(ui.screen().contains("Do you really want to quit?"));
    ui.key(KeyCode::Char('n'));
    assert!(!ui.app.quit);
    ui.f(10);
    ui.key(KeyCode::Char('y'));
    assert!(ui.app.quit);
    let saved = fs::read_to_string(&ui.app.store.file).unwrap();
    assert!(saved.contains("docs"), "the directory is remembered: {saved}");
}

#[test]
fn skin_chooser_previews_and_esc_restores() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    let before = ui.app.skin.id.clone();
    ui.app.menu_action(daycommander::app::MenuAction::Skin);
    let s = ui.screen();
    assert!(s.contains("Your own skins"), "{s}");
    ui.key(KeyCode::Down);
    assert_ne!(ui.app.skin.id, before, "moving previews another skin");
    ui.esc();
    assert_eq!(ui.app.skin.id, before);

    ui.app.menu_action(daycommander::app::MenuAction::Skin);
    ui.key(KeyCode::Down);
    let chosen = ui.app.skin.id.clone();
    ui.enter();
    assert_eq!(ui.app.settings.skin, chosen);
    let saved = fs::read_to_string(&ui.app.store.file).unwrap();
    assert!(saved.contains(&format!("\"skin\": \"{chosen}\"")), "{saved}");
}

#[test]
fn user_skin_from_json_is_offered() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    let skins = ui.app.store.skins_dir();
    fs::create_dir_all(&skins).unwrap();
    fs::write(
        skins.join("mine.json"),
        r#"{ "name": "My skin", "base": "dark", "colors": { "panel": "yellow on black" } }"#,
    )
    .unwrap();
    ui.app.menu_action(daycommander::app::MenuAction::Skin);
    assert!(ui.screen().contains("My skin"));
}

#[test]
fn ctrl_h_hides_hidden_files() {
    let (l, r) = dirs();
    fs::write(l.path().join(".secret"), "x").unwrap();
    // On Windows "hidden" is a file attribute, not a leading dot.
    #[cfg(windows)]
    std::process::Command::new("attrib").arg("+h").arg(l.path().join(".secret")).status().unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    assert!(ui.screen().contains(".secret"));
    ui.ctrl('h');
    assert!(!ui.screen().contains(".secret"));
}

#[test]
fn small_terminal_does_not_panic() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    for (w, h) in [(20, 5), (40, 12), (60, 15)] {
        ui.term.backend_mut().resize(w, h);
        ui.term.resize(ratatui::layout::Rect::new(0, 0, w, h)).unwrap();
        ui.f(9);
        ui.esc();
        ui.f(7);
        let _ = ui.screen();
        ui.esc();
    }
}

#[test]
fn key_release_events_are_ignored() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.app.handle_event(ratatui::crossterm::event::Event::Key(ratatui::crossterm::event::KeyEvent {
        code: KeyCode::F(7),
        modifiers: KeyModifiers::NONE,
        kind: ratatui::crossterm::event::KeyEventKind::Release,
        state: ratatui::crossterm::event::KeyEventState::NONE,
    }));
    assert!(ui.app.modals.is_empty());
}
