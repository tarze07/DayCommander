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

// ---- features that match the C# version ------------------------------------------------------

fn many_files(n: usize) -> (tempfile::TempDir, tempfile::TempDir) {
    let (l, r) = dirs();
    for i in 0..n {
        fs::write(l.path().join(format!("file{i:03}.txt")), "x").unwrap();
    }
    (l, r)
}

#[test]
fn left_and_right_page_through_the_panel_when_nothing_is_typed() {
    let (l, r) = many_files(80);
    let mut ui = Ui::new(l.path(), r.path());
    assert_eq!(ui.app.active_panel().cursor(), 0);
    ui.key(KeyCode::Right);
    let page = ui.app.active_panel().cursor();
    assert!(page > 10, "Right moves a page down, got {page}");
    ui.key(KeyCode::Left);
    assert_eq!(ui.app.active_panel().cursor(), 0);

    // While a command is typed, the arrows move in the command line instead.
    ui.type_text("ab");
    ui.key(KeyCode::Left);
    ui.type_text("X");
    assert_eq!(ui.app.command.text(), "aXb");
    assert_eq!(ui.app.active_panel().cursor(), 0);
}

#[test]
fn viewer_backspace_pages_up_home_goes_to_the_start_and_the_wheel_scrolls() {
    let (l, r) = dirs();
    let text: String = (1..=200).map(|i| format!("line {i:03} {}\n", "x".repeat(150))).collect();
    fs::write(l.path().join("long.txt"), text).unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("long.txt");
    ui.f(3);
    ui.key(KeyCode::Char(' '));
    ui.key(KeyCode::Char(' '));
    assert!(!ui.screen().contains("line 001"));
    ui.key(KeyCode::Backspace);
    ui.key(KeyCode::Backspace);
    assert!(ui.screen().contains("line 001"), "Backspace pages back up");

    ui.key(KeyCode::Right);
    assert!(!ui.screen().contains("line 001"), "scrolled sideways");
    ui.key(KeyCode::End);
    ui.key(KeyCode::Home);
    assert!(ui.screen().contains("line 001"), "Home: first line, first column");

    let wheel = |kind| {
        ratatui::crossterm::event::Event::Mouse(ratatui::crossterm::event::MouseEvent {
            kind,
            column: 10,
            row: 10,
            modifiers: KeyModifiers::NONE,
        })
    };
    ui.app.handle_event(wheel(ratatui::crossterm::event::MouseEventKind::ScrollDown));
    let s = ui.screen();
    assert!(!s.contains("line 001") && s.contains("line 004"), "the wheel scrolls three lines");
    ui.app.handle_event(wheel(ratatui::crossterm::event::MouseEventKind::ScrollUp));
    assert!(ui.screen().contains("line 001"));
}

#[test]
fn narrow_panels_show_names_only() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    assert!(ui.screen().contains("Modify time"));
    ui.term.backend_mut().resize(56, 20);
    ui.term.resize(ratatui::layout::Rect::new(0, 0, 56, 20)).unwrap();
    let s = ui.screen();
    assert!(!s.contains("Modify time") && !s.contains("<DIR>"), "{s}");
    assert!(s.contains("readme.txt") && s.contains("/docs"));
}

#[test]
fn progress_shows_preparing_elapsed_time_and_stopping() {
    use daycommander::app::{JobKind, RunningJob};
    use daycommander::ops::{Job, JobOutcome, OpResult};
    use std::sync::atomic::Ordering;

    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    let job = Job::spawn("Copy", None, |progress, cancel| {
        progress.set_totals(3, 3000);
        while !cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        JobOutcome::Transfer(OpResult { cancelled: true, ..OpResult::default() })
    });
    ui.app.job = Some(RunningJob { job, kind: JobKind::Transfer { is_move: false } });
    ui.app.modals.push(Modal::Progress);
    ui.wait_for_text("of 2.9 KB");
    let s = ui.screen();
    assert!(s.contains("Preparing..."), "{s}");
    assert!(s.contains("Files 0/3"));
    assert!(s.contains("elapsed 0:0"));
    assert!(s.contains("Cancel"));

    // Esc asks the job to stop; the button says so until it has.
    let cancel = ui.app.job.as_ref().unwrap().job.cancel.clone();
    ui.app.handle_event(ratatui::crossterm::event::Event::Key(ratatui::crossterm::event::KeyEvent::new(
        KeyCode::Esc,
        KeyModifiers::NONE,
    )));
    assert!(cancel.load(Ordering::Relaxed));
    ui.draw();
    assert!(daycommander::ui::buffer_text(ui.term.backend().buffer()).contains("Stopping..."));
    ui.wait_idle();
    assert!(ui.screen().contains("Stopped"));
}

#[test]
fn drive_list_shows_free_space() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.alt_f(1);
    let Some(Modal::Choose { items, .. }) = ui.app.modals.last() else { panic!("no drive list") };
    assert!(items.iter().any(|i| i.contains(" free")), "{items:?}");
    if cfg!(windows) {
        // "C:\  <label or Fixed>, 57G free"
        assert!(items.iter().any(|i| i.contains(", ") && i.contains(" free")), "{items:?}");
    }
}

#[test]
fn find_results_show_paths_relative_to_the_start_directory() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.alt_f(7);
    ui.type_text("guide.md");
    ui.enter();
    ui.wait_until("the search", |ui| ui.screen().contains("Finished"));
    let s = ui.screen();
    let sep = std::path::MAIN_SEPARATOR;
    assert!(s.contains(&format!(" docs{sep}guide.md")), "{s}");
    assert!(!s.contains(&l.path().join("docs").join("guide.md").display().to_string()));
}

// ---- Ctrl+O and the command history ----------------------------------------------------------

fn run_command(ui: &mut Ui, command: &str) {
    ui.type_text(command);
    ui.enter();
    // The main loop would run it in the console; here we only take the request.
    if let Some(daycommander::shell::External::Run { .. }) = ui.app.external.take() {
        ui.app.after_external(None);
    }
}

#[test]
fn ctrl_o_hides_the_panels_and_the_panel_follows_a_cd_made_there() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.ctrl('o');
    assert_eq!(ui.app.external, Some(daycommander::shell::External::Shell { cwd: l.path().to_path_buf() }));
    ui.app.external = None;
    // The console ended in another directory: the active panel goes there.
    ui.app.after_shell(&l.path().join("docs"));
    assert_eq!(ui.app.active_panel().path(), l.path().join("docs"));
    assert!(ui.screen().contains("guide.md"));
}

#[test]
fn alt_p_and_alt_n_browse_the_command_history() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    run_command(&mut ui, "echo one");
    run_command(&mut ui, "echo two");
    ui.type_text("dra");
    ui.alt('p');
    assert_eq!(ui.app.command.text(), "echo two");
    assert!(ui.screen().contains("> echo two"));
    ui.alt('p');
    assert_eq!(ui.app.command.text(), "echo one");
    ui.alt('n');
    assert_eq!(ui.app.command.text(), "echo two");
    ui.alt('n');
    assert_eq!(ui.app.command.text(), "dra", "back to what was typed");
}

#[test]
fn history_is_saved_and_cd_is_remembered_too() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    run_command(&mut ui, "cd docs");
    run_command(&mut ui, "cd ..");
    run_command(&mut ui, "echo hi");
    assert_eq!(ui.app.active_panel().path(), l.path());
    let saved = daycommander::history::History::load(&ui.app.store.history_file());
    assert_eq!(saved.items(), ["cd docs", "cd ..", "echo hi"]);

    // A new start reads it back.
    let store = daycommander::settings::SettingsStore::new(ui.app.store.file.clone());
    let again = daycommander::app::App::new(store, AppSettings::default(), l.path(), r.path());
    assert_eq!(again.history.items(), ["cd docs", "cd ..", "echo hi"]);
}

#[test]
fn alt_h_lists_the_history_and_puts_the_choice_on_the_command_line() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.alt('h');
    assert!(ui.screen().contains("No commands yet."));
    ui.enter();
    run_command(&mut ui, "echo one");
    run_command(&mut ui, "echo two");
    ui.alt('h');
    let s = ui.screen();
    assert!(s.contains("Command history") && s.contains("echo one") && s.contains("echo two"), "{s}");
    ui.key(KeyCode::Up); // the newest is chosen first
    ui.enter();
    assert!(ui.app.modals.is_empty());
    assert_eq!(ui.app.command.text(), "echo one");
}

#[test]
fn viewer_f7_finds_text_highlights_it_and_n_goes_to_the_next() {
    let (l, r) = dirs();
    let text: String = (1..=100)
        .map(|i| if i % 40 == 0 { format!("line {i} NEEDLE here\n") } else { format!("line {i}\n") })
        .collect();
    fs::write(l.path().join("big.txt"), text).unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("big.txt");
    ui.f(3);
    assert!(ui.screen().contains("F7 search"));
    ui.f(7);
    assert!(ui.screen().contains("Search for:"));
    ui.type_text("needle");
    ui.enter();
    let s = ui.screen();
    assert!(s.contains("line 40 NEEDLE here"), "scrolled to the match:\n{s}");
    let Some(Modal::Viewer(v)) = ui.app.modals.last() else { panic!("viewer closed") };
    assert_eq!(v.found, Some((39, 8, 6)));
    // The match is drawn in the highlight colour.
    let buf = ui.term.backend().buffer().clone();
    let row = (0..30u16)
        .find(|&y| (0..100u16).map(|x| buf[(x, y)].symbol()).collect::<String>().contains("line 40 "))
        .unwrap();
    assert_eq!(buf[(8, row)].style().bg, ui.app.skin.get("cursor").bg);
    assert_ne!(buf[(2, row)].style().bg, ui.app.skin.get("cursor").bg);

    ui.key(KeyCode::Char('n'));
    assert!(ui.screen().contains("line 80 NEEDLE here"));
    ui.key(KeyCode::Char('n'));
    assert!(ui.screen().contains("continued from the top"));
    ui.f(7);
    ui.type_text("missing");
    ui.enter();
    assert!(ui.screen().contains("Not found: missing"));
    ui.esc();
    assert!(ui.app.modals.is_empty());
}

#[test]
fn f4_opens_the_built_in_editor_and_f2_saves() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(4);
    let s = ui.screen();
    assert!(s.contains("hello from the left") && s.contains("Ln 1/1") && s.contains("2Save"), "{s}");
    ui.key_with(KeyCode::End, KeyModifiers::NONE);
    ui.type_text("!");
    ui.enter();
    ui.type_text("second");
    assert!(ui.screen().contains(" *"), "marked as changed");
    ui.f(2);
    assert!(ui.screen().contains("Saved"));
    assert_eq!(fs::read_to_string(l.path().join("readme.txt")).unwrap(), "hello from the left!\nsecond");
    ui.f(10);
    assert!(ui.app.modals.is_empty(), "saved, so it leaves without asking");
}

#[test]
fn the_editor_asks_before_dropping_changes_and_f1_shows_its_keys() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("readme.txt");
    ui.f(4);
    ui.f(1);
    let s = ui.screen();
    assert!(s.contains("Built-in editor") && s.contains("hello from the left"), "help over the text:\n{s}");
    ui.esc();
    ui.type_text("x");
    ui.esc();
    assert!(ui.screen().contains("Save the changes to"));
    ui.key(KeyCode::Char('d'));
    assert!(ui.app.modals.is_empty());
    assert_eq!(fs::read_to_string(l.path().join("readme.txt")).unwrap(), "hello from the left");
}

#[test]
fn shift_f4_creates_a_new_file_and_the_panel_shows_it() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    ui.shift_f(4);
    assert!(ui.screen().contains("File to edit"));
    ui.type_text("notes.md");
    ui.enter();
    ui.type_text("# Notes");
    ui.ctrl('s');
    ui.f(10);
    assert_eq!(fs::read_to_string(l.path().join("notes.md")).unwrap(), "# Notes");
    assert_eq!(ui.current_name(), "notes.md");
}

#[test]
fn the_editor_search_replace_and_clipboard_work_through_the_app() {
    let (l, r) = dirs();
    fs::write(l.path().join("code.txt"), "let a = 1;\nlet b = a;\n").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("code.txt");
    ui.f(4);
    ui.f(7);
    ui.type_text("B =");
    ui.enter();
    let Some(Modal::Editor(e)) = ui.app.modals.last() else { panic!() };
    assert_eq!(e.selected_text().as_deref(), Some("b ="));
    ui.ctrl('c');
    ui.ctrl('g');
    ui.type_text("1");
    ui.enter();
    ui.ctrl('v');
    ui.f(4);
    ui.type_text("let");
    ui.enter();
    ui.type_text("const");
    ui.enter();
    assert!(ui.screen().contains("Replaced 2 times"));
    ui.f(2);
    ui.f(10);
    assert_eq!(fs::read_to_string(l.path().join("code.txt")).unwrap(), "b =const a = 1;\nconst b = a;\n");
}

#[test]
fn with_the_built_in_editor_off_f4_runs_the_external_one() {
    let (l, r) = dirs();
    let settings = AppSettings { internal_editor: false, ..AppSettings::default() };
    let mut ui = Ui::with_settings(l.path(), r.path(), settings);
    ui.focus("readme.txt");
    ui.f(4);
    assert!(ui.app.modals.is_empty());
    match &ui.app.external {
        Some(daycommander::shell::External::Edit { path, .. }) => assert_eq!(path, &l.path().join("readme.txt")),
        other => panic!("expected an edit request, got {other:?}"),
    }
}

#[test]
fn binary_files_are_not_opened_in_the_editor() {
    let (l, r) = dirs();
    fs::write(l.path().join("app.bin"), b"MZ\0\0\0").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("app.bin");
    ui.f(4);
    assert!(ui.screen().contains("binary"));
}

fn row_of(ui: &mut Ui, text: &str) -> u16 {
    let s = ui.screen();
    s.lines().position(|l| l.contains(text)).unwrap_or_else(|| panic!("{text} not on screen:\n{s}")) as u16
}

fn col_of(ui: &mut Ui, row: u16, text: &str) -> u16 {
    let s = ui.screen();
    let line = s.lines().nth(row as usize).unwrap();
    line[..line.find(text).unwrap()].chars().count() as u16
}

#[test]
fn markdown_in_the_viewer_frames_tables_and_code_blocks_and_f8_shows_the_source() {
    let (l, r) = dirs();
    let md = "# Keys\n\n| Key | Action |\n|-----|--------|\n| F4 | edit |\n\n```rust\nfn main() {}\n```\n";
    fs::write(l.path().join("notes.md"), md).unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("notes.md");
    ui.f(3);
    let s = ui.screen();
    assert!(s.contains("MD") && s.contains("F8 source"), "{s}");
    assert!(s.contains("Keys") && s.contains("════") && !s.contains("# Keys"), "the title is underlined");
    assert!(s.contains("┌─────┬────────┐") && s.contains("│ F4  │ edit   │") && s.contains("└─────┴────────┘"), "{s}");
    assert!(s.contains("┌─ rust ─") && s.contains("│ fn main() {}"), "{s}");
    assert!(!s.contains("```") && !s.contains("|-----|"));

    // "fn" in the code block is coloured as a keyword.
    let row = row_of(&mut ui, "fn main()");
    let x = col_of(&mut ui, row, "fn main()");
    let keyword = daycommander::highlight::style(&ui.app.skin, daycommander::highlight::Kind::Keyword);
    assert_eq!(ui.term.backend().buffer()[(x, row)].style().fg, keyword.fg);

    ui.f(8);
    let s = ui.screen();
    assert!(s.contains("```rust") && s.contains("|-----|--------|") && s.contains("F8 formatted"), "{s}");
    ui.f(8);
    assert!(ui.screen().contains("┌─────┬────────┐"));
    // Search works on what is shown.
    ui.f(7);
    ui.type_text("edit");
    ui.enter();
    let Some(Modal::Viewer(v)) = ui.app.modals.last() else { panic!() };
    assert!(v.found.is_some());
}

#[test]
fn source_code_is_coloured_in_the_viewer_and_the_editor() {
    let (l, r) = dirs();
    fs::write(l.path().join("main.rs"), "// note\nfn main() { let s = \"txt\"; }\n").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    let style = |ui: &Ui, k| daycommander::highlight::style(&ui.app.skin, k).fg;
    ui.focus("main.rs");
    for key in [3, 4] {
        ui.f(key);
        let row = row_of(&mut ui, "// note");
        let x = col_of(&mut ui, row, "// note");
        let buf = ui.term.backend().buffer().clone();
        assert_eq!(buf[(x, row)].style().fg, style(&ui, daycommander::highlight::Kind::Comment), "F{key}: comment");
        let row = row_of(&mut ui, "fn main()");
        let x = col_of(&mut ui, row, "fn main()");
        let s = col_of(&mut ui, row, "\"txt\"");
        let buf = ui.term.backend().buffer().clone();
        assert_eq!(buf[(x, row)].style().fg, style(&ui, daycommander::highlight::Kind::Keyword), "F{key}: keyword");
        assert_eq!(buf[(s, row)].style().fg, style(&ui, daycommander::highlight::Kind::String), "F{key}: string");
        ui.f(10);
        assert!(ui.app.modals.is_empty());
    }
}

fn mouse(ui: &mut Ui, kind: ratatui::crossterm::event::MouseEventKind, x: u16, y: u16) {
    use ratatui::crossterm::event::{Event, KeyModifiers, MouseEvent};
    ui.app.handle_event(Event::Mouse(MouseEvent { kind, column: x, row: y, modifiers: KeyModifiers::NONE }));
    ui.draw();
}

#[test]
fn text_dragged_in_the_viewer_is_copied_and_pastes_in_the_editor() {
    use ratatui::crossterm::event::{MouseButton, MouseEventKind};
    let (l, r) = dirs();
    fs::write(l.path().join("notes.txt"), "first line\nsecond line\nthird\n").unwrap();
    fs::write(l.path().join("target.txt"), "").unwrap();
    let mut ui = Ui::new(l.path(), r.path());
    ui.focus("notes.txt");
    ui.f(3);
    // From "line" on row 1 (the first text row) to "second" on row 2.
    mouse(&mut ui, MouseEventKind::Down(MouseButton::Left), 6, 1);
    mouse(&mut ui, MouseEventKind::Drag(MouseButton::Left), 5, 2);
    mouse(&mut ui, MouseEventKind::Up(MouseButton::Left), 5, 2);
    assert!(ui.screen().contains("Selected: 2 line(s)"));
    // The selection is drawn in the cursor colours.
    let mark = ui.app.skin.get("cursor");
    assert_eq!(ui.term.backend().buffer()[(6, 1)].style().bg, mark.bg);
    assert_ne!(ui.term.backend().buffer()[(5, 1)].style().bg, mark.bg);
    ui.ctrl('c');
    assert_eq!(ui.app.clipboard, "line\nsecond");
    assert!(ui.screen().contains("Copied 2 lines (11 characters) to the clipboard"), "{}", ui.screen());
    // Right click copies too; Ctrl+A selects everything.
    ui.ctrl('a');
    mouse(&mut ui, MouseEventKind::Down(MouseButton::Right), 0, 1);
    assert_eq!(ui.app.clipboard, "first line\nsecond line\nthird\n");
    ui.esc();
    ui.esc();
    assert!(ui.app.modals.is_empty(), "Esc drops the selection, then closes");

    ui.focus("target.txt");
    ui.f(4);
    ui.ctrl('v');
    ui.key_with(KeyCode::Char('s'), KeyModifiers::CONTROL);
    ui.f(10);
    assert_eq!(fs::read_to_string(l.path().join("target.txt")).unwrap(), "first line\nsecond line\nthird\n");
}

#[test]
fn configuration_has_the_shell_follows_the_panel_option() {
    let (l, r) = dirs();
    let mut ui = Ui::new(l.path(), r.path());
    assert!(ui.app.settings.shell_follows_panel);
    ui.f(9);
    while !ui.screen().contains("Configuration") {
        ui.key(KeyCode::Right);
    }
    ui.key(KeyCode::Char('c'));
    assert!(ui.screen().contains("Shell follows the panel on exit (F10)"), "{}", ui.screen());
    for _ in 0..3 {
        ui.key(KeyCode::Down);
    }
    ui.key(KeyCode::Char(' '));
    ui.enter();
    assert!(!ui.app.settings.shell_follows_panel);
}
