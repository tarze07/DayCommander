//! The file operations, search, compare and settings without the screen.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use daycommander::compare::{CompareMode, compare};
use daycommander::ops::{self, ConflictChoice, ConflictResolver, Progress, TransferItem};
use daycommander::panel::{PanelState, SortMode};
use daycommander::search::{SearchOptions, search};
use daycommander::settings::{AppSettings, SettingsStore};

fn tree() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("src/sub")).unwrap();
    fs::write(d.path().join("src/a.txt"), "alpha").unwrap();
    fs::write(d.path().join("src/sub/b.txt"), "bravo bravo").unwrap();
    fs::write(d.path().join("src/c.log"), "charlie").unwrap();
    d
}

fn into(sources: &[PathBuf], dest: &Path) -> Vec<TransferItem> {
    ops::items_into(sources, dest)
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn age(path: &Path, secs: u64) {
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(SystemTime::now() - Duration::from_secs(secs)).unwrap();
}

#[test]
fn copy_tree_copies_everything_and_counts_files() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    let progress = Progress::default();
    let r = ops::copy(&into(&[d.path().join("src")], &dest), &mut ConflictResolver::fail(), &progress, &no_cancel());
    assert!(r.succeeded(), "{:?}", r.errors);
    assert_eq!(r.files_processed, 3);
    assert_eq!(fs::read_to_string(dest.join("src/sub/b.txt")).unwrap(), "bravo bravo");
    assert!(d.path().join("src/a.txt").exists());
    let snap = progress.snapshot();
    assert_eq!(snap.done_bytes, snap.total_bytes);
    assert_eq!(snap.total_bytes, 5 + 11 + 7);
}

#[test]
fn copy_keeps_the_modification_time() {
    let d = tree();
    age(&d.path().join("src/a.txt"), 86_400);
    let dest = d.path().join("a-copy.txt");
    let items = vec![TransferItem { source: d.path().join("src/a.txt"), target: dest.clone() }];
    ops::copy(&items, &mut ConflictResolver::fail(), &Progress::default(), &no_cancel());
    let a = fs::metadata(d.path().join("src/a.txt")).unwrap().modified().unwrap();
    let b = fs::metadata(&dest).unwrap().modified().unwrap();
    let diff = a.duration_since(b).unwrap_or_else(|e| e.duration());
    assert!(diff < Duration::from_secs(2));
}

#[test]
fn copy_into_itself_is_refused() {
    let d = tree();
    let r = ops::copy(
        &into(&[d.path().join("src")], &d.path().join("src/sub")),
        &mut ConflictResolver::fail(),
        &Progress::default(),
        &no_cancel(),
    );
    assert!(!r.succeeded());
    assert!(r.errors.iter().any(|e| e.contains("into itself")), "{:?}", r.errors);
}

#[test]
fn move_tree_removes_the_source() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    let r = ops::move_items(
        &into(&[d.path().join("src")], &dest),
        &mut ConflictResolver::fail(),
        &Progress::default(),
        &no_cancel(),
    );
    assert!(r.succeeded(), "{:?}", r.errors);
    assert!(!d.path().join("src").exists());
    assert!(dest.join("src/sub/b.txt").exists());
}

#[test]
fn move_merges_into_an_existing_directory_and_keeps_skipped_files() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir_all(dest.join("src")).unwrap();
    fs::write(dest.join("src/a.txt"), "existing").unwrap();
    let r = ops::move_items(
        &into(&[d.path().join("src")], &dest),
        &mut ConflictResolver::skip_all(),
        &Progress::default(),
        &no_cancel(),
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(r.skipped, 1);
    assert_eq!(fs::read_to_string(dest.join("src/a.txt")).unwrap(), "existing");
    assert!(dest.join("src/sub/b.txt").exists());
    // The skipped file stays where it was, so the source directory is not removed.
    assert!(d.path().join("src/a.txt").exists());
    assert!(!d.path().join("src/sub").exists(), "emptied directories go away");
}

#[test]
fn overwrite_older_replaces_only_older_targets() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("a.txt"), "old").unwrap();
    age(&dest.join("a.txt"), 3600);
    fs::write(dest.join("c.log"), "new").unwrap();
    age(&d.path().join("src/c.log"), 3600);
    let sources = [d.path().join("src/a.txt"), d.path().join("src/c.log")];
    let r =
        ops::copy(&into(&sources, &dest), &mut ConflictResolver::overwrite_older(), &Progress::default(), &no_cancel());
    assert!(r.errors.is_empty());
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "alpha");
    assert_eq!(fs::read_to_string(dest.join("c.log")).unwrap(), "new");
}

#[test]
fn asking_resolver_sends_questions_and_all_sticks() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    for n in ["a.txt", "c.log"] {
        fs::write(dest.join(n), "x").unwrap();
    }
    let (tx, rx) = mpsc::channel();
    let sources = vec![d.path().join("src/a.txt"), d.path().join("src/c.log")];
    let dest2 = dest.clone();
    let worker = std::thread::spawn(move || {
        let mut resolver = ConflictResolver::ask(tx);
        ops::copy(&into(&sources, &dest2), &mut resolver, &Progress::default(), &no_cancel())
    });
    let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first.conflict.target, dest.join("a.txt"));
    assert_eq!(first.conflict.target_size, 1);
    first.reply.send(ConflictChoice::OverwriteAll).unwrap();
    let r = worker.join().unwrap();
    assert!(rx.try_recv().is_err(), "All: no second question");
    assert!(r.succeeded());
    assert_eq!(fs::read_to_string(dest.join("c.log")).unwrap(), "charlie");
}

#[test]
fn abort_stops_and_leaves_the_target_alone() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("a.txt"), "keep").unwrap();
    let (tx, rx) = mpsc::channel();
    let sources = vec![d.path().join("src/a.txt"), d.path().join("src/c.log")];
    let dest2 = dest.clone();
    let worker = std::thread::spawn(move || {
        ops::copy(&into(&sources, &dest2), &mut ConflictResolver::ask(tx), &Progress::default(), &no_cancel())
    });
    rx.recv_timeout(Duration::from_secs(5)).unwrap().reply.send(ConflictChoice::Abort).unwrap();
    let r = worker.join().unwrap();
    assert!(r.cancelled);
    assert!(r.message("Copy").unwrap().contains("Stopped"));
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "keep");
    assert!(!dest.join("c.log").exists());
    let leftovers: Vec<_> = fs::read_dir(&dest)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".dctmp"))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn cancel_before_start_copies_nothing() {
    let d = tree();
    let dest = d.path().join("dest");
    fs::create_dir(&dest).unwrap();
    let cancel = AtomicBool::new(true);
    let r =
        ops::copy(&into(&[d.path().join("src")], &dest), &mut ConflictResolver::fail(), &Progress::default(), &cancel);
    assert!(r.cancelled);
    assert!(!dest.join("src/a.txt").exists());
}

#[test]
fn delete_removes_trees_and_files() {
    let d = tree();
    let r = ops::delete(&[d.path().join("src")], &Progress::default(), &no_cancel());
    assert!(r.succeeded(), "{:?}", r.errors);
    assert_eq!(r.files_processed, 3);
    assert!(!d.path().join("src").exists());
}

#[test]
fn search_by_mask_and_content() {
    let d = tree();
    let mut options = SearchOptions::new(&d.path().join("src"));
    options.masks = "*.txt".into();
    let mut hits = Vec::new();
    search(&options, &no_cancel(), |h| hits.push(h), |_| {});
    let names: Vec<String> = hits.iter().map(|h| h.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["a.txt", "b.txt"]);

    options.masks = "*".into();
    options.content = "BRAVO".into();
    let mut hits = Vec::new();
    search(&options, &no_cancel(), |h| hits.push(h), |_| {});
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, Some(1));

    options.case_sensitive = true;
    let mut hits = Vec::new();
    search(&options, &no_cancel(), |h| hits.push(h), |_| {});
    assert!(hits.is_empty());

    options.case_sensitive = false;
    options.recursive = false;
    options.content = String::new();
    options.masks = "*.txt".into();
    let mut hits = Vec::new();
    search(&options, &no_cancel(), |h| hits.push(h), |_| {});
    assert_eq!(hits.len(), 1, "not recursive: only a.txt");
}

#[test]
fn search_validation() {
    let d = tree();
    let mut o = SearchOptions::new(&d.path().join("missing"));
    assert!(o.validate().unwrap_err().contains("Directory not found"));
    o.start = d.path().to_path_buf();
    o.regex = true;
    o.content = "(".into();
    assert!(o.validate().unwrap_err().contains("Invalid regular expression"));
}

#[test]
fn compare_directories() {
    let l = tempfile::tempdir().unwrap();
    let r = tempfile::tempdir().unwrap();
    fs::write(l.path().join("same.txt"), "1").unwrap();
    fs::write(r.path().join("same.txt"), "1").unwrap();
    fs::write(l.path().join("only-left.txt"), "1").unwrap();
    fs::write(l.path().join("diff.txt"), "abc").unwrap();
    fs::write(r.path().join("diff.txt"), "abd").unwrap();
    let pl = PanelState::new(l.path());
    let pr = PanelState::new(r.path());
    let (left, right) = compare(pl.entries(), pr.entries(), CompareMode::Thorough);
    assert_eq!(left, ["diff.txt", "only-left.txt"]);
    assert_eq!(right, ["diff.txt"]);
    let (left, _) = compare(pl.entries(), pr.entries(), CompareMode::Size);
    assert_eq!(left, ["only-left.txt"]);
}

#[test]
fn panel_sorting_and_navigation() {
    let d = tree();
    let mut p = PanelState::new(&d.path().join("src"));
    let names = |p: &PanelState| p.entries().iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&p), ["..", "sub", "a.txt", "c.log"], "directories first");
    p.sort = SortMode::Size;
    p.refresh(None);
    assert_eq!(names(&p), ["..", "sub", "c.log", "a.txt"], "largest first");
    assert!(p.focus("sub"));
    p.enter_current().unwrap();
    assert_eq!(p.path(), d.path().join("src/sub"));
    p.go_parent();
    assert_eq!(p.current().unwrap().name, "sub");
    assert_eq!(p.select_pattern("*.txt", true), 1);
    assert_eq!(p.selected_bytes(), 5);
}

#[test]
fn settings_round_trip_and_broken_file_backup() {
    let d = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::new(d.path().join("settings-rs.json"));
    assert_eq!(store.load(), AppSettings::default(), "missing file: defaults");
    let settings = AppSettings { skin: "nord".into(), confirm_quit: false, ..AppSettings::default() };
    store.save(&settings).unwrap();
    assert_eq!(store.load(), settings);

    fs::write(&store.file, "{ not json").unwrap();
    assert_eq!(store.load(), AppSettings::default());
    assert!(store.load_error.is_some());
    assert!(d.path().join("settings-rs.json.bak").exists());
}
