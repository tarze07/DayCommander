//! Copy, move and delete with progress, cancellation and per-file overwrite questions.
//! Everything here runs on a worker thread; the UI only reads [`Progress`].

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const CHUNK: usize = 1024 * 1024;

/// Thread-safe progress counters shared between the worker and the progress dialog.
#[derive(Debug)]
pub struct Progress {
    total_bytes: AtomicU64,
    done_bytes: AtomicU64,
    total_files: AtomicU64,
    done_files: AtomicU64,
    file_size: AtomicU64,
    file_done: AtomicU64,
    paused_ms: AtomicU64,
    current: Mutex<String>,
    started: Instant,
    pause_started: Mutex<Option<Instant>>,
}

/// A consistent picture of [`Progress`] for drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub current: String,
    pub done_files: u64,
    pub total_files: u64,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub file_fraction: f64,
    pub total_fraction: f64,
    pub bytes_per_second: f64,
    pub remaining: Option<Duration>,
    /// Running time without pauses.
    pub elapsed: Duration,
}

impl Default for Progress {
    fn default() -> Self {
        Progress {
            total_bytes: AtomicU64::new(0),
            done_bytes: AtomicU64::new(0),
            total_files: AtomicU64::new(0),
            done_files: AtomicU64::new(0),
            file_size: AtomicU64::new(0),
            file_done: AtomicU64::new(0),
            paused_ms: AtomicU64::new(0),
            current: Mutex::new(String::new()),
            started: Instant::now(),
            pause_started: Mutex::new(None),
        }
    }
}

impl Progress {
    pub fn set_totals(&self, files: u64, bytes: u64) {
        self.total_files.store(files, Ordering::Relaxed);
        self.total_bytes.store(bytes, Ordering::Relaxed);
    }

    pub fn start_file(&self, name: &str, size: u64) {
        *self.current.lock().unwrap() = name.to_string();
        self.file_size.store(size, Ordering::Relaxed);
        self.file_done.store(0, Ordering::Relaxed);
    }

    pub fn add_bytes(&self, n: u64) {
        self.done_bytes.fetch_add(n, Ordering::Relaxed);
        self.file_done.fetch_add(n, Ordering::Relaxed);
    }

    pub fn complete_file(&self) {
        self.done_files.fetch_add(1, Ordering::Relaxed);
    }

    /// A skipped or failed file still counts towards the totals, so the bar reaches the end.
    pub fn skip_file(&self, size: u64) {
        let rest = size.saturating_sub(self.file_done.load(Ordering::Relaxed));
        self.done_bytes.fetch_add(rest, Ordering::Relaxed);
        self.done_files.fetch_add(1, Ordering::Relaxed);
    }

    /// Stops the clock while a question is open, so the speed is not spoiled.
    pub fn pause(&self) {
        *self.pause_started.lock().unwrap() = Some(Instant::now());
    }

    pub fn resume(&self) {
        if let Some(started) = self.pause_started.lock().unwrap().take() {
            self.paused_ms.fetch_add(started.elapsed().as_millis() as u64, Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let total_bytes = self.total_bytes.load(Ordering::Relaxed);
        let done_bytes = self.done_bytes.load(Ordering::Relaxed).min(total_bytes.max(1));
        let file_size = self.file_size.load(Ordering::Relaxed);
        let file_done = self.file_done.load(Ordering::Relaxed);
        let mut paused = self.paused_ms.load(Ordering::Relaxed);
        if let Some(p) = *self.pause_started.lock().unwrap() {
            paused += p.elapsed().as_millis() as u64;
        }
        let elapsed = self.started.elapsed().as_secs_f64() - paused as f64 / 1000.0;
        let speed = if elapsed > 0.2 { done_bytes as f64 / elapsed } else { 0.0 };
        let remaining = (speed > 0.0 && total_bytes > done_bytes)
            .then(|| Duration::from_secs_f64((total_bytes - done_bytes) as f64 / speed));
        Snapshot {
            current: self.current.lock().unwrap().clone(),
            done_files: self.done_files.load(Ordering::Relaxed),
            total_files: self.total_files.load(Ordering::Relaxed),
            done_bytes,
            total_bytes,
            file_fraction: if file_size == 0 { 1.0 } else { (file_done as f64 / file_size as f64).min(1.0) },
            total_fraction: if total_bytes == 0 {
                let total_files = self.total_files.load(Ordering::Relaxed);
                if total_files == 0 { 1.0 } else { self.done_files.load(Ordering::Relaxed) as f64 / total_files as f64 }
            } else {
                (done_bytes as f64 / total_bytes as f64).min(1.0)
            },
            bytes_per_second: speed,
            remaining,
            elapsed: Duration::from_secs_f64(elapsed.max(0.0)),
        }
    }
}

/// The answer to "Target file already exists".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictChoice {
    Overwrite,
    Skip,
    OverwriteAll,
    OverwriteOlder,
    SkipAll,
    Abort,
}

/// Details for the overwrite question.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub target: PathBuf,
    pub source_size: u64,
    pub source_time: Option<SystemTime>,
    pub target_size: u64,
    pub target_time: Option<SystemTime>,
    pub is_move: bool,
}

/// A question sent from the worker to the UI; the worker waits for the reply.
#[derive(Debug)]
pub struct ConflictRequest {
    pub conflict: Conflict,
    pub reply: Sender<ConflictChoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sticky {
    None,
    All,
    Older,
    Skip,
}

/// Decides what to do with existing targets. "All", "Older" and "None" stick for the rest of the operation.
pub struct ConflictResolver {
    ask: Option<Sender<ConflictRequest>>,
    sticky: Sticky,
}

impl ConflictResolver {
    /// Asks the user through `requests` for each conflict.
    pub fn ask(requests: Sender<ConflictRequest>) -> ConflictResolver {
        ConflictResolver { ask: Some(requests), sticky: Sticky::None }
    }

    pub fn overwrite_all() -> ConflictResolver {
        ConflictResolver { ask: None, sticky: Sticky::All }
    }

    pub fn skip_all() -> ConflictResolver {
        ConflictResolver { ask: None, sticky: Sticky::Skip }
    }

    pub fn overwrite_older() -> ConflictResolver {
        ConflictResolver { ask: None, sticky: Sticky::Older }
    }

    /// No answers at all: every conflict is an error.
    pub fn fail() -> ConflictResolver {
        ConflictResolver { ask: None, sticky: Sticky::None }
    }

    /// Ok(true) = overwrite, Ok(false) = skip; Err(Aborted) stops everything.
    fn should_overwrite(&mut self, conflict: Conflict, progress: &Progress) -> Result<bool, OpError> {
        let older = conflict.target_time < conflict.source_time;
        match self.sticky {
            Sticky::All => return Ok(true),
            Sticky::Skip => return Ok(false),
            Sticky::Older => return Ok(older),
            Sticky::None => {}
        }

        let Some(ask) = &self.ask else {
            return Err(OpError::Io(format!("{} already exists", conflict.target.display())));
        };

        let (reply_tx, reply_rx) = mpsc::channel();
        progress.pause();
        let answer = ask
            .send(ConflictRequest { conflict, reply: reply_tx })
            .ok()
            .and_then(|_| reply_rx.recv().ok())
            .unwrap_or(ConflictChoice::Abort);
        progress.resume();

        match answer {
            ConflictChoice::Overwrite => Ok(true),
            ConflictChoice::Skip => Ok(false),
            ConflictChoice::OverwriteAll => {
                self.sticky = Sticky::All;
                Ok(true)
            }
            ConflictChoice::SkipAll => {
                self.sticky = Sticky::Skip;
                Ok(false)
            }
            ConflictChoice::OverwriteOlder => {
                self.sticky = Sticky::Older;
                Ok(older)
            }
            ConflictChoice::Abort => Err(OpError::Aborted),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum OpError {
    Aborted,
    Io(String),
}

impl From<io::Error> for OpError {
    fn from(e: io::Error) -> Self {
        OpError::Io(e.to_string())
    }
}

/// How an operation ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpResult {
    pub files_processed: u64,
    pub files_total: u64,
    pub skipped: u64,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

impl OpResult {
    pub fn succeeded(&self) -> bool {
        self.errors.is_empty() && !self.cancelled
    }

    /// The text for the message box after an operation, or None when there is nothing to say.
    pub fn message(&self, what: &str) -> Option<String> {
        let mut lines = Vec::new();
        if self.cancelled {
            lines.push(format!("Stopped. {} of {} file(s) were done.", self.files_processed, self.files_total));
            if what != "Delete" {
                lines.push("No partly copied file is left behind.".to_string());
            }
        }
        if self.skipped > 0 {
            lines.push(format!("{} file(s) skipped.", self.skipped));
        }
        if !self.errors.is_empty() {
            lines.push(format!("{} error(s):", self.errors.len()));
            lines.extend(self.errors.iter().take(8).cloned());
            if self.errors.len() > 8 {
                lines.push(format!("... and {} more", self.errors.len() - 8));
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
}

/// One source and where it should end up (full target path, not the directory).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferItem {
    pub source: PathBuf,
    pub target: PathBuf,
}

/// Items for copying `sources` into `dest_dir`.
pub fn items_into(sources: &[PathBuf], dest_dir: &Path) -> Vec<TransferItem> {
    sources
        .iter()
        .map(|s| TransferItem { source: s.clone(), target: dest_dir.join(s.file_name().unwrap_or_default()) })
        .collect()
}

/// Counts files and bytes below the given paths.
pub fn measure(paths: &[PathBuf], cancel: &AtomicBool) -> (u64, u64) {
    let mut files = 0;
    let mut bytes = 0;
    let mut stack: Vec<PathBuf> = paths.to_vec();
    while let Some(p) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(meta) = fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            if let Ok(read) = fs::read_dir(&p) {
                stack.extend(read.flatten().map(|e| e.path()));
            }
        } else {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes)
}

struct Ctx<'a> {
    is_move: bool,
    resolver: &'a mut ConflictResolver,
    progress: &'a Progress,
    cancel: &'a AtomicBool,
    result: OpResult,
}

impl Ctx<'_> {
    fn check_cancel(&self) -> Result<(), OpError> {
        if self.cancel.load(Ordering::Relaxed) { Err(OpError::Aborted) } else { Ok(()) }
    }

    fn error(&mut self, path: &Path, message: impl std::fmt::Display) {
        self.result.errors.push(format!("{}: {message}", path.display()));
    }
}

pub fn copy(
    items: &[TransferItem],
    resolver: &mut ConflictResolver,
    progress: &Progress,
    cancel: &AtomicBool,
) -> OpResult {
    transfer(items, false, resolver, progress, cancel)
}

pub fn move_items(
    items: &[TransferItem],
    resolver: &mut ConflictResolver,
    progress: &Progress,
    cancel: &AtomicBool,
) -> OpResult {
    transfer(items, true, resolver, progress, cancel)
}

/// Copies or moves files and directory trees.
pub fn transfer(
    items: &[TransferItem],
    is_move: bool,
    resolver: &mut ConflictResolver,
    progress: &Progress,
    cancel: &AtomicBool,
) -> OpResult {
    let sources: Vec<PathBuf> = items.iter().map(|i| i.source.clone()).collect();
    let (files, bytes) = measure(&sources, cancel);
    progress.set_totals(files, bytes);
    let mut ctx =
        Ctx { is_move, resolver, progress, cancel, result: OpResult { files_total: files, ..OpResult::default() } };

    for item in items {
        let outcome = transfer_one(&mut ctx, &item.source, &item.target);
        if outcome == Err(OpError::Aborted) || cancel.load(Ordering::Relaxed) {
            ctx.result.cancelled = true;
            break;
        }
    }
    ctx.result
}

fn transfer_one(ctx: &mut Ctx, source: &Path, target: &Path) -> Result<(), OpError> {
    ctx.check_cancel()?;
    let meta = match fs::symlink_metadata(source) {
        Ok(m) => m,
        Err(e) => {
            ctx.error(source, e);
            return Ok(());
        }
    };

    if meta.is_dir() {
        let target_abs = crate::panel::absolute(target);
        let source_abs = crate::panel::absolute(source);
        if target_abs.starts_with(&source_abs) {
            ctx.error(source, "cannot copy or move a directory into itself");
            return Ok(());
        }
        transfer_dir(ctx, source, target)
    } else {
        transfer_file(ctx, source, target, meta.len())
    }
}

fn transfer_dir(ctx: &mut Ctx, source: &Path, target: &Path) -> Result<(), OpError> {
    if fs::symlink_metadata(target).is_ok_and(|m| !m.is_dir()) {
        ctx.error(target, "a file with this name already exists");
        return Ok(());
    }

    // Fast path: rename the whole tree when the target does not exist yet.
    if ctx.is_move && !target.exists() && fs::rename(source, target).is_ok() {
        let (files, bytes) = measure(&[target.to_path_buf()], ctx.cancel);
        ctx.progress.add_bytes(bytes);
        for _ in 0..files {
            ctx.progress.complete_file();
        }
        ctx.result.files_processed += files;
        return Ok(());
    }

    if let Err(e) = fs::create_dir_all(target) {
        ctx.error(target, e);
        return Ok(());
    }

    let mut children: Vec<PathBuf> = match fs::read_dir(source) {
        Ok(read) => read.flatten().map(|e| e.path()).collect(),
        Err(e) => {
            ctx.error(source, e);
            return Ok(());
        }
    };
    children.sort();
    for child in children {
        let name = child.file_name().unwrap_or_default().to_owned();
        transfer_one(ctx, &child, &target.join(name))?;
    }

    if ctx.is_move {
        // Only directories that became empty go; skipped files stay where they were.
        let _ = fs::remove_dir(source);
    }
    Ok(())
}

fn transfer_file(ctx: &mut Ctx, source: &Path, target: &Path, size: u64) -> Result<(), OpError> {
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    ctx.progress.start_file(&name, size);

    if crate::panel::absolute(source) == crate::panel::absolute(target) {
        ctx.error(source, "cannot copy a file onto itself");
        ctx.progress.skip_file(size);
        return Ok(());
    }

    if let Ok(existing) = fs::symlink_metadata(target) {
        if existing.is_dir() {
            ctx.error(target, "a directory with this name already exists");
            ctx.progress.skip_file(size);
            return Ok(());
        }
        let conflict = Conflict {
            target: target.to_path_buf(),
            source_size: size,
            source_time: fs::metadata(source).and_then(|m| m.modified()).ok(),
            target_size: existing.len(),
            target_time: existing.modified().ok(),
            is_move: ctx.is_move,
        };
        match ctx.resolver.should_overwrite(conflict, ctx.progress) {
            Ok(true) => {}
            Ok(false) => {
                ctx.result.skipped += 1;
                ctx.progress.skip_file(size);
                return Ok(());
            }
            Err(OpError::Io(message)) => {
                ctx.result.errors.push(message);
                ctx.progress.skip_file(size);
                return Ok(());
            }
            Err(OpError::Aborted) => return Err(OpError::Aborted),
        }
    }

    if ctx.is_move && crate::platform::same_volume(source, target) {
        crate::platform::make_writable(target);
        if fs::rename(source, target).is_ok() {
            ctx.progress.add_bytes(size);
            ctx.progress.complete_file();
            ctx.result.files_processed += 1;
            return Ok(());
        }
    }

    match copy_file_with_progress(source, target, ctx.progress, ctx.cancel) {
        Ok(()) => {
            if ctx.is_move {
                crate::platform::make_writable(source);
                if let Err(e) = fs::remove_file(source) {
                    ctx.error(source, format!("copied, but cannot remove the source: {e}"));
                }
            }
            ctx.progress.complete_file();
            ctx.result.files_processed += 1;
            Ok(())
        }
        Err(OpError::Aborted) => Err(OpError::Aborted),
        Err(OpError::Io(message)) => {
            ctx.error(source, message);
            ctx.progress.skip_file(size);
            Ok(())
        }
    }
}

/// Copies into a temporary file next to the target and swaps it in only when complete,
/// so cancelling or failing never destroys an existing target.
fn copy_file_with_progress(
    source: &Path,
    target: &Path,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<(), OpError> {
    let dir = target.parent().unwrap_or(Path::new("."));
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let unique = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let temp = dir.join(format!(".{name}.{unique:x}.dctmp"));

    let result = (|| -> Result<(), OpError> {
        let mut input = File::open(source)?;
        let meta = input.metadata()?;
        let mut output = File::create(&temp)?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(OpError::Aborted);
            }
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            output.write_all(&buf[..n])?;
            progress.add_bytes(n as u64);
        }
        output.flush()?;
        if let Ok(modified) = meta.modified() {
            let _ = output.set_modified(modified);
        }
        drop(output);
        let _ = fs::set_permissions(&temp, meta.permissions());
        crate::platform::make_writable(target);
        fs::rename(&temp, target)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Deletes files and whole trees (read-only files too).
pub fn delete(paths: &[PathBuf], progress: &Progress, cancel: &AtomicBool) -> OpResult {
    let (files, _) = measure(paths, cancel);
    progress.set_totals(files, 0);
    let mut result = OpResult { files_total: files, ..OpResult::default() };

    for path in paths {
        if delete_tree(path, progress, cancel, &mut result).is_err() {
            result.cancelled = true;
            break;
        }
    }
    result
}

fn delete_tree(path: &Path, progress: &Progress, cancel: &AtomicBool, result: &mut OpResult) -> Result<(), ()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(());
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.is_dir() {
        if let Ok(read) = fs::read_dir(path) {
            let children: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
            for child in children {
                delete_tree(&child, progress, cancel, result)?;
            }
        }
        crate::platform::make_writable(path);
        if let Err(e) = fs::remove_dir(path) {
            result.errors.push(format!("{}: {e}", path.display()));
        }
    } else {
        progress.start_file(&path.file_name().unwrap_or_default().to_string_lossy(), 0);
        crate::platform::make_writable(path);
        match fs::remove_file(path) {
            Ok(()) => result.files_processed += 1,
            Err(e) => result.errors.push(format!("{}: {e}", path.display())),
        }
        progress.complete_file();
    }
    Ok(())
}

/// A running background operation: the worker thread plus what the UI needs to follow it.
pub struct Job {
    pub title: String,
    pub progress: Arc<Progress>,
    pub cancel: Arc<AtomicBool>,
    pub conflicts: Option<Receiver<ConflictRequest>>,
    pub done: Receiver<JobOutcome>,
}

/// What a finished job hands back.
#[derive(Debug)]
pub enum JobOutcome {
    Transfer(OpResult),
    Delete(OpResult),
    DirSizes(Vec<(String, u64)>),
}

impl Job {
    /// Starts `work` on a new thread.
    pub fn spawn<F>(title: &str, conflicts: Option<Receiver<ConflictRequest>>, work: F) -> Job
    where
        F: FnOnce(&Progress, &AtomicBool) -> JobOutcome + Send + 'static,
    {
        let progress = Arc::new(Progress::default());
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (p, c) = (progress.clone(), cancel.clone());
        std::thread::spawn(move || {
            let outcome = work(&p, &c);
            let _ = tx.send(outcome);
        });
        Job { title: title.to_string(), progress, cancel, conflicts, done: rx }
    }
}
