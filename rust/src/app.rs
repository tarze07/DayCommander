//! Application state and input handling. Drawing is in `ui.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::layout::Rect;

use crate::compare::{CompareMode, compare};
use crate::entry::FileEntry;
use crate::ops::{self, ConflictChoice, ConflictRequest, ConflictResolver, Job, JobOutcome, TransferItem};
use crate::panel::{PanelState, SortMode, absolute};
use crate::search::{self, SearchHit, SearchOptions};
use crate::settings::{AppSettings, SettingsStore};
use crate::shell::{External, quote};
use crate::skin::Skin;
use crate::text_input::TextInput;
use crate::viewer::{Viewer, ViewerAction};

pub const VERSION: &str = match option_env!("DAYCOMMANDER_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// F1 in the built-in editor.
pub const EDITOR_HELP: &str = "Built-in editor - keyboard\n\n\
    F2 / Ctrl+S        save\n\
    F10 / Esc          leave (asks about unsaved changes)\n\
    Shift+arrows       select;  Ctrl+A  select all\n\
    Ctrl+C / Ctrl+X    copy / cut the selection\n\
    Ctrl+V             paste (also Shift+Insert, or the terminal's paste)\n\
    Ctrl+Z / Ctrl+Y    undo / redo\n\
    F7 / Ctrl+F        search;  Shift+F7 / Alt+N  next,  Alt+P  previous\n\
    F4 / Ctrl+H        replace all\n\
    F8 / Ctrl+K        delete the line (or the selection)\n\
    Ctrl+G / Alt+L     go to line\n\
    Ctrl+Left/Right    word left / right;  Ctrl+Home/End  start / end\n\n\
    UTF-8 text; line endings (LF / CRLF) are kept as they were.";

// ---------------------------------------------------------------------------------------------
// Dialogs

#[derive(Debug)]
pub enum ConfirmAction {
    Delete(Vec<PathBuf>),
    Quit,
}

#[derive(Debug)]
pub enum InputAction {
    Transfer {
        sources: Vec<FileEntry>,
        is_move: bool,
    },
    Mkdir,
    Filter(usize),
    Select(bool),
    Editor,
    /// Shift+F4: the name of a file to edit (new or existing).
    NewFile,
}

#[derive(Debug)]
pub enum ChooseAction {
    Sort(usize),
    /// Alt+H: the chosen command goes to the command line.
    History(Vec<String>),
    Drive(usize, Vec<PathBuf>),
    Compare,
}

#[derive(Debug)]
pub enum ChecksAction {
    Configuration,
    Confirmation,
}

/// Conflict dialog buttons; the index is what Enter presses.
pub const CONFLICT_BUTTONS: [(&str, ConflictChoice); 6] = [
    ("&Yes", ConflictChoice::Overwrite),
    ("&All", ConflictChoice::OverwriteAll),
    ("&Older", ConflictChoice::OverwriteOlder),
    ("Non&e", ConflictChoice::SkipAll),
    ("A&bort", ConflictChoice::Abort),
    ("&No", ConflictChoice::Skip),
];

pub const FIND_CHECKS: [&str; 4] = ["&Subdirectories", "Skip &hidden", "Case sens&itive", "&Regular expression"];

#[derive(Debug)]
pub struct FindForm {
    pub start: TextInput,
    pub masks: TextInput,
    pub content: TextInput,
    pub checks: [bool; 4],
    /// 0 start, 1 masks, 2 content, 3..=6 check boxes.
    pub focus: usize,
}

impl FindForm {
    fn new(o: &SearchOptions) -> FindForm {
        FindForm {
            start: TextInput::new(&o.start.display().to_string()),
            masks: TextInput::prefilled(&o.masks),
            content: TextInput::new(&o.content),
            checks: [o.recursive, o.skip_hidden, o.case_sensitive, o.regex],
            focus: 1,
        }
    }

    fn options(&self) -> SearchOptions {
        let masks = self.masks.text();
        SearchOptions {
            start: PathBuf::from(self.start.text().trim()),
            masks: if masks.trim().is_empty() { "*".into() } else { masks.trim().into() },
            content: self.content.text(),
            recursive: self.checks[0],
            skip_hidden: self.checks[1],
            case_sensitive: self.checks[2],
            regex: self.checks[3],
        }
    }
}

pub enum SearchMsg {
    Hit(SearchHit),
    Dir(String),
    Done,
}

pub struct FindResults {
    pub options: SearchOptions,
    pub hits: Vec<SearchHit>,
    pub selected: usize,
    pub top: usize,
    pub current_dir: String,
    pub finished: bool,
    pub stopped: bool,
    rx: Receiver<SearchMsg>,
    cancel: Arc<AtomicBool>,
}

impl FindResults {
    fn start(options: SearchOptions) -> FindResults {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let (o, c) = (options.clone(), cancel.clone());
        std::thread::spawn(move || {
            let hits = tx.clone();
            let dirs = tx.clone();
            let mut last_dir = Instant::now() - Duration::from_secs(1);
            search::search(
                &o,
                &c,
                |hit| {
                    let _ = hits.send(SearchMsg::Hit(hit));
                },
                |dir| {
                    if last_dir.elapsed() > Duration::from_millis(100) {
                        last_dir = Instant::now();
                        let _ = dirs.send(SearchMsg::Dir(dir.display().to_string()));
                    }
                },
            );
            let _ = tx.send(SearchMsg::Done);
        });
        FindResults {
            options,
            hits: Vec::new(),
            selected: 0,
            top: 0,
            current_dir: String::new(),
            finished: false,
            stopped: false,
            rx,
            cancel,
        }
    }

    fn drain(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(SearchMsg::Hit(h)) => self.hits.push(h),
                Ok(SearchMsg::Dir(d)) => self.current_dir = d,
                Ok(SearchMsg::Done) | Err(TryRecvError::Disconnected) => {
                    self.finished = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }

    fn stop(&mut self) {
        if !self.finished {
            self.stopped = true;
        }
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn status(&self) -> String {
        let state = if self.stopped {
            "Stopped"
        } else if self.finished {
            "Finished"
        } else {
            "Searching"
        };
        format!("{} found. {state}", self.hits.len())
    }
}

impl Drop for FindResults {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[allow(clippy::large_enum_variant)]
pub enum Modal {
    Message { title: String, text: String, error: bool },
    Confirm { title: String, text: String, yes: bool, action: ConfirmAction },
    Input { title: String, prompt: String, input: TextInput, action: InputAction },
    Choose { title: String, items: Vec<String>, selected: usize, action: ChooseAction },
    Checks { title: String, items: Vec<(String, bool)>, selected: usize, action: ChecksAction },
    Progress,
    Conflict { conflict: ops::Conflict, focus: usize, reply: Sender<ConflictChoice> },
    Find(FindForm),
    Results(FindResults),
    Skins { skins: Vec<Skin>, selected: usize, original: Skin, errors: Vec<String> },
    Viewer(Viewer),
    Editor(crate::editor::Editor),
}

/// What the dialog stack does with a dialog after a key.
enum Step {
    Keep,
    Close,
}

// ---------------------------------------------------------------------------------------------
// Menu

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    View,
    Edit,
    Copy,
    Move,
    Mkdir,
    Delete,
    SelectGroup,
    UnselectGroup,
    InvertSelection,
    Quit,
    Find,
    Swap,
    Compare,
    DirSizes,
    Help,
    Sort(usize),
    Filter(usize),
    ToggleHidden(usize),
    Drive(usize),
    Rescan(usize),
    Configuration,
    Confirmation,
    Editor,
    Skin,
    SaveSetup,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    /// "&" marks the hot key.
    pub label: &'static str,
    pub hint: &'static str,
    pub action: Option<MenuAction>,
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub title: &'static str,
    pub items: Vec<MenuItem>,
}

fn item(label: &'static str, hint: &'static str, action: MenuAction) -> MenuItem {
    MenuItem { label, hint, action: Some(action) }
}

fn separator() -> MenuItem {
    MenuItem { label: "", hint: "", action: None }
}

fn panel_menu(title: &'static str, p: usize) -> Menu {
    Menu {
        title,
        items: vec![
            item("&Sort order...", "", MenuAction::Sort(p)),
            item("&Filter...", "", MenuAction::Filter(p)),
            item("Show/hide &hidden files", "", MenuAction::ToggleHidden(p)),
            separator(),
            item("&Drive...", if p == 0 { "Alt+F1" } else { "Alt+F2" }, MenuAction::Drive(p)),
            item("&Rescan", "Ctrl+R", MenuAction::Rescan(p)),
        ],
    }
}

pub fn menus() -> Vec<Menu> {
    vec![
        panel_menu("&Left", 0),
        Menu {
            title: "&File",
            items: vec![
                item("&View", "F3", MenuAction::View),
                item("&Edit", "F4", MenuAction::Edit),
                item("&Copy", "F5", MenuAction::Copy),
                item("&Rename/Move", "F6", MenuAction::Move),
                item("&Mkdir", "F7", MenuAction::Mkdir),
                item("&Delete", "F8", MenuAction::Delete),
                separator(),
                item("&Select group", "+", MenuAction::SelectGroup),
                item("&Unselect group", "\\", MenuAction::UnselectGroup),
                item("&Invert selection", "*", MenuAction::InvertSelection),
                separator(),
                item("E&xit", "F10", MenuAction::Quit),
            ],
        },
        Menu {
            title: "&Command",
            items: vec![
                item("&Find file...", "Alt+F7", MenuAction::Find),
                item("&Swap panels", "Ctrl+U", MenuAction::Swap),
                item("&Compare directories...", "", MenuAction::Compare),
                item("Show directory si&zes", "", MenuAction::DirSizes),
                separator(),
                item("&Help", "F1", MenuAction::Help),
            ],
        },
        Menu {
            title: "&Options",
            items: vec![
                item("&Configuration...", "", MenuAction::Configuration),
                item("C&onfirmation...", "", MenuAction::Confirmation),
                item("&Editor...", "", MenuAction::Editor),
                item("S&kin...", "", MenuAction::Skin),
                separator(),
                item("&Save setup", "", MenuAction::SaveSetup),
            ],
        },
        panel_menu("&Right", 1),
    ]
}

/// The hot key letter of a label ("&File" -> 'f').
pub fn hot_key(label: &str) -> Option<char> {
    label.find('&').and_then(|i| label[i + 1..].chars().next()).map(|c| c.to_ascii_lowercase())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuState {
    pub menu: usize,
    pub item: usize,
}

// ---------------------------------------------------------------------------------------------
// The application

pub enum JobKind {
    Transfer { is_move: bool },
    Delete,
    DirSizes { panel: usize },
}

pub struct RunningJob {
    pub job: Job,
    pub kind: JobKind,
}

pub struct App {
    pub panels: [PanelState; 2],
    pub active: usize,
    pub command: TextInput,
    pub menu: Option<MenuState>,
    pub modals: Vec<Modal>,
    pub job: Option<RunningJob>,
    pub settings: AppSettings,
    pub store: SettingsStore,
    pub skin: Skin,
    pub quit: bool,
    /// Work for the main loop to do outside the TUI.
    pub external: Option<External>,
    last_search: Option<SearchOptions>,
    // Layout from the last draw, for the mouse and page keys.
    pub(crate) panel_rects: [Rect; 2],
    pub(crate) key_bar: Rect,
    pub(crate) menu_titles: Vec<(u16, u16)>,
    last_click: Option<(Instant, u16, u16)>,
    /// Commands run from the command line and the Ctrl+O console.
    pub history: crate::history::History,
    /// The clipboard of the viewer and the built-in editor, while the program runs.
    pub clipboard: String,
    /// Also use the system clipboard (off in tests, which have no terminal).
    pub system_clipboard: bool,
}

/// "Copied 3 lines" for the viewer's status line.
fn copied_note(text: &str) -> String {
    let lines = text.lines().count().max(1);
    let chars = text.chars().count();
    if lines == 1 {
        format!("Copied {chars} characters to the clipboard")
    } else {
        format!("Copied {lines} lines ({chars} characters) to the clipboard")
    }
}

impl App {
    /// Copies to the program's clipboard and, outside tests, the system's.
    pub fn set_clipboard(&mut self, text: String) {
        if self.system_clipboard {
            crate::clipboard::set(&text);
        }
        self.clipboard = text;
    }

    pub fn new(store: SettingsStore, settings: AppSettings, left: &Path, right: &Path) -> App {
        let mut panels = [PanelState::new(left), PanelState::new(right)];
        settings.left.apply(&mut panels[0]);
        settings.right.apply(&mut panels[1]);
        let skin = Skin::find(&settings.skin, &store.skins_dir());
        let mut app = App {
            panels,
            active: 0,
            command: TextInput::default(),
            menu: None,
            modals: Vec::new(),
            job: None,
            settings,
            skin,
            quit: false,
            external: None,
            last_search: None,
            panel_rects: [Rect::default(); 2],
            key_bar: Rect::default(),
            menu_titles: Vec::new(),
            last_click: None,
            history: crate::history::History::load(&store.history_file()),
            clipboard: String::new(),
            system_clipboard: false,
            store,
        };
        if let Some(problem) = app.store.load_error.clone() {
            app.error("Settings", &format!("{problem}\nDefault settings are used."));
        }
        app
    }

    pub fn active_panel(&self) -> &PanelState {
        &self.panels[self.active]
    }

    fn active_mut(&mut self) -> &mut PanelState {
        &mut self.panels[self.active]
    }

    fn passive(&self) -> usize {
        1 - self.active
    }

    pub fn message(&mut self, title: &str, text: &str) {
        self.modals.push(Modal::Message { title: title.into(), text: text.into(), error: false });
    }

    pub fn error(&mut self, title: &str, text: &str) {
        self.modals.push(Modal::Message { title: title.into(), text: text.into(), error: true });
    }

    fn reload_all(&mut self) {
        for p in &mut self.panels {
            p.refresh(None);
        }
    }

    /// Rows of entries visible in a panel (for PgUp/PgDn).
    pub fn page(&self, panel: usize) -> usize {
        (self.panel_rects[panel].height as usize).saturating_sub(5).max(1)
    }

    // ---- events -----------------------------------------------------------------------------

    pub fn handle_event(&mut self, event: Event) {
        match event {
            // Windows reports key releases too; act on presses (and auto-repeat) only.
            Event::Key(key) if key.kind != KeyEventKind::Release => self.handle_key(key),
            Event::Mouse(mouse) => self.handle_mouse(mouse.kind, mouse.column, mouse.row),
            Event::Paste(text) if matches!(self.modals.last(), Some(Modal::Editor(_))) => {
                if let Some(Modal::Editor(e)) = self.modals.last_mut() {
                    e.paste(&text);
                    e.scroll_to_cursor();
                }
            }
            Event::Paste(text) if self.modals.is_empty() => self.command.insert_str(&text.replace(['\r', '\n'], " ")),
            _ => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if let Some(mut modal) = self.modals.pop() {
            let index = self.modals.len();
            match self.modal_key(&mut modal, key) {
                // Keep the dialog where it was, under any dialog its key opened.
                Step::Keep => self.modals.insert(index, modal),
                Step::Close => {}
            }
            return;
        }
        if self.menu.is_some() {
            self.menu_key(key);
            return;
        }
        self.main_key(key);
    }

    fn main_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let page = self.page(self.active) as isize;

        match key.code {
            KeyCode::F(4) if shift => self.ask_new_file(),
            KeyCode::F(14) => self.ask_new_file(),
            KeyCode::F(7) if alt => self.find_file(),
            KeyCode::F(1) if alt => self.choose_drive(0),
            KeyCode::F(2) if alt => self.choose_drive(1),
            KeyCode::F(n) if !alt && !ctrl => self.function_key(n),
            KeyCode::Tab | KeyCode::BackTab => self.active = self.passive(),
            KeyCode::Esc => {
                self.command.clear();
                self.history.reset();
            }
            KeyCode::Enter if ctrl || alt => {
                if let Some(e) = self.active_panel().current().filter(|e| !e.is_parent) {
                    let text = format!("{} ", quote(&e.name));
                    self.command.insert_str(&text);
                }
            }
            KeyCode::Enter => {
                if self.command.is_empty() {
                    self.activate_current();
                } else {
                    self.execute_command_line();
                }
            }
            KeyCode::Backspace => {
                if !self.command.backspace() && self.command.is_empty() {
                    self.active_mut().go_parent();
                }
            }
            KeyCode::Up => self.active_mut().move_cursor(-1),
            KeyCode::Down => self.active_mut().move_cursor(1),
            KeyCode::PageUp if ctrl => self.active_mut().go_parent(),
            KeyCode::PageDown if ctrl => self.activate_current(),
            KeyCode::PageUp => self.active_mut().move_cursor(-page),
            KeyCode::PageDown => self.active_mut().move_cursor(page),
            // Left/Right page through the panel; while a command is typed they move in it.
            KeyCode::Left if self.command.is_empty() => self.active_mut().move_cursor(-page),
            KeyCode::Right if self.command.is_empty() => self.active_mut().move_cursor(page),
            KeyCode::Home if self.command.is_empty() => self.active_mut().set_cursor(0),
            KeyCode::End if self.command.is_empty() => {
                let last = self.active_panel().entries().len();
                self.active_mut().set_cursor(last);
            }
            KeyCode::Insert => self.active_mut().toggle_current(),
            KeyCode::Char('o') if ctrl => {
                let cwd = self.active_panel().path().to_path_buf();
                self.external = Some(External::Shell { cwd });
            }
            // Command history, as in mc: Alt+P older, Alt+N newer, Alt+H the list.
            KeyCode::Char('p') if alt => {
                if let Some(cmd) = self.history.older(&self.command.text()) {
                    self.command.set(&cmd);
                }
            }
            KeyCode::Char('n') if alt => {
                if let Some(cmd) = self.history.newer() {
                    self.command.set(&cmd);
                }
            }
            KeyCode::Char('h') if alt => self.show_history(),
            KeyCode::Char('r') if ctrl => self.reload_all(),
            KeyCode::Char('u') if ctrl => self.swap_panels(),
            KeyCode::Char('h') if ctrl => self.toggle_hidden(self.active),
            KeyCode::Char(c) if !ctrl && !alt => {
                if self.command.is_empty() && self.selection_key(c) {
                    return;
                }
                self.command.insert(c);
            }
            _ => {
                self.command.handle_key(key);
            }
        }
    }

    fn function_key(&mut self, n: u8) {
        match n {
            1 => self.show_help(),
            2 => self.message("Menu", "The user menu is not implemented yet."),
            3 => self.view_current(),
            4 => self.edit_current(),
            5 => self.start_transfer(false),
            6 => self.start_transfer(true),
            7 => self.modals.push(Modal::Input {
                title: "Make directory".into(),
                prompt: "Enter directory name:".into(),
                input: TextInput::default(),
                action: InputAction::Mkdir,
            }),
            8 => self.delete_targets(),
            9 => self.open_menu(),
            10 => self.request_quit(),
            _ => {}
        }
    }

    fn selection_key(&mut self, c: char) -> bool {
        match c {
            '+' => self.modals.push(Modal::Input {
                title: "Select".into(),
                prompt: "Select files matching:".into(),
                input: TextInput::prefilled("*"),
                action: InputAction::Select(true),
            }),
            '\\' => self.modals.push(Modal::Input {
                title: "Unselect".into(),
                prompt: "Unselect files matching:".into(),
                input: TextInput::prefilled("*"),
                action: InputAction::Select(false),
            }),
            '*' => self.active_mut().invert_selection(),
            _ => return false,
        }
        true
    }

    fn handle_mouse(&mut self, kind: MouseEventKind, x: u16, y: u16) {
        if let Some(Modal::Viewer(v)) = self.modals.last_mut() {
            // Row 0 is the status line; the text starts on row 1.
            let row = y as isize - 1;
            let mut copy = false;
            match kind {
                MouseEventKind::ScrollDown => v.scroll(3),
                MouseEventKind::ScrollUp => v.scroll(-3),
                MouseEventKind::Down(MouseButton::Left) if row >= 0 => v.mouse_down(x as usize, row),
                MouseEventKind::Drag(MouseButton::Left) => v.mouse_drag(x as usize, row),
                MouseEventKind::Up(MouseButton::Left) => v.mouse_up(),
                // Right click copies, as in Windows Terminal.
                MouseEventKind::Down(MouseButton::Right) => copy = v.selection.is_some(),
                _ => {}
            }
            if copy {
                self.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
            }
            return;
        }
        if let Some(Modal::Editor(e)) = self.modals.last_mut() {
            let mut function_key = None;
            if e.prompt.is_none() && e.ask_quit.is_none() {
                match kind {
                    MouseEventKind::ScrollDown => e.scroll(3),
                    MouseEventKind::ScrollUp => e.scroll(-3),
                    // The key bar below the text.
                    MouseEventKind::Down(MouseButton::Left) if y as usize > e.page => {
                        function_key = Some((x as usize / (e.cols / 10).max(1) + 1).min(10) as u8);
                    }
                    // Row 0 is the status line.
                    MouseEventKind::Down(MouseButton::Left) if y >= 1 => e.click(x as usize, y as usize - 1),
                    _ => {}
                }
            }
            if let Some(n) = function_key {
                self.handle_key(KeyEvent::new(KeyCode::F(n), KeyModifiers::NONE));
            }
            return;
        }
        if !self.modals.is_empty() {
            return;
        }
        let inside = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if y == 0 {
                    if let Some(i) = self.menu_titles.iter().position(|&(s, w)| x >= s && x < s + w) {
                        self.menu = Some(MenuState { menu: i, item: 0 });
                    }
                    return;
                }
                self.menu = None;
                if inside(self.key_bar) && self.key_bar.width >= 10 {
                    let n = ((x - self.key_bar.x) as usize * 10 / self.key_bar.width as usize) as u8 + 1;
                    self.function_key(n);
                    return;
                }
                for p in 0..2 {
                    let r = self.panel_rects[p];
                    if inside(r) {
                        self.active = p;
                        let first_row = r.y + 2;
                        if y >= first_row && y < r.y + r.height.saturating_sub(3) {
                            let index = self.panels[p].top + (y - first_row) as usize;
                            if index < self.panels[p].entries().len() {
                                self.panels[p].set_cursor(index);
                                let double = self.last_click.is_some_and(|(t, cx, cy)| {
                                    t.elapsed() < Duration::from_millis(400) && cx == x && cy == y
                                });
                                self.last_click = Some((Instant::now(), x, y));
                                if double {
                                    self.last_click = None;
                                    self.activate_current();
                                }
                            }
                        }
                    }
                }
            }
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                let delta = if kind == MouseEventKind::ScrollDown { 3 } else { -3 };
                for p in 0..2 {
                    if inside(self.panel_rects[p]) {
                        self.panels[p].move_cursor(delta);
                    }
                }
            }
            _ => {}
        }
    }

    // ---- background work ----------------------------------------------------------------------

    /// Called regularly by the main loop: follows the running job and searches.
    pub fn tick(&mut self) {
        for modal in &mut self.modals {
            if let Modal::Results(r) = modal {
                r.drain();
            }
        }

        let Some(running) = &self.job else { return };
        let asking = self.modals.iter().any(|m| matches!(m, Modal::Conflict { .. }));
        if !asking
            && let Some(rx) = &running.job.conflicts
            && let Ok(ConflictRequest { conflict, reply }) = rx.try_recv()
        {
            // "No" has the focus, so Enter never overwrites by accident.
            self.modals.push(Modal::Conflict { conflict, focus: 5, reply });
            return;
        }

        match running.job.done.try_recv() {
            Ok(outcome) => self.finish_job(outcome),
            Err(TryRecvError::Disconnected) => self.finish_job(JobOutcome::Transfer(ops::OpResult {
                errors: vec!["The operation stopped unexpectedly.".into()],
                ..Default::default()
            })),
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Whether something is still running in the background.
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.modals.iter().any(|m| matches!(m, Modal::Results(r) if !r.finished))
    }

    fn finish_job(&mut self, outcome: JobOutcome) {
        let Some(running) = self.job.take() else { return };
        self.modals.retain(|m| !matches!(m, Modal::Progress | Modal::Conflict { .. }));
        match (outcome, running.kind) {
            (JobOutcome::DirSizes(sizes), JobKind::DirSizes { panel }) => {
                for (name, size) in sizes {
                    self.panels[panel].set_dir_size(&name, size);
                }
                self.panels[panel].refresh(None);
            }
            (JobOutcome::Transfer(result), JobKind::Transfer { is_move }) => {
                self.reload_all();
                if !is_move && result.succeeded() {
                    self.active_mut().clear_selection();
                }
                if let Some(text) = result.message(if is_move { "Move" } else { "Copy" }) {
                    if result.errors.is_empty() {
                        self.message(&running.job.title, &text)
                    } else {
                        self.error(&running.job.title, &text)
                    }
                }
            }
            (JobOutcome::Delete(result) | JobOutcome::Transfer(result), _) => {
                self.reload_all();
                if let Some(text) = result.message("Delete") {
                    if result.errors.is_empty() {
                        self.message(&running.job.title, &text)
                    } else {
                        self.error(&running.job.title, &text)
                    }
                }
            }
            (JobOutcome::DirSizes(_), _) => self.reload_all(),
        }
    }

    // ---- commands -----------------------------------------------------------------------------

    fn activate_current(&mut self) {
        let cwd = self.active_panel().path().to_path_buf();
        match self.active_mut().enter_current() {
            Ok(Some(file)) => self.external = Some(External::Open { path: file.path, cwd }),
            Ok(None) => {}
            Err(e) => self.error("Error", &e),
        }
    }

    fn execute_command_line(&mut self) {
        let command = self.command.text().trim().to_string();
        self.command.clear();
        if command.is_empty() {
            return;
        }
        let cwd = self.active_panel().path().to_path_buf();
        if let Some(problem) = self.history.push(&command) {
            self.error("History", &format!("Cannot save the command history:\n{problem}"));
        }
        if let Some(target) = crate::console::cd_target(&command, &cwd) {
            let result = target.and_then(|dir| self.active_mut().change_dir(&dir));
            if let Err(e) = result {
                self.error("cd", &e);
            }
            return;
        }
        self.external = Some(External::Run { command, cwd });
    }

    /// After the Ctrl+O console: the panel follows a `cd` made there.
    pub fn after_shell(&mut self, cwd: &Path) {
        if cwd != self.active_panel().path()
            && let Err(e) = self.active_mut().change_dir(cwd)
        {
            self.error("cd", &e);
        }
        self.reload_all();
    }

    fn show_history(&mut self) {
        let items: Vec<String> = self.history.items().to_vec();
        if items.is_empty() {
            self.message("History", "No commands yet.");
            return;
        }
        // The newest is at the bottom and chosen, as in mc.
        let selected = items.len() - 1;
        self.modals.push(Modal::Choose {
            title: "Command history".into(),
            items: items.clone(),
            selected,
            action: ChooseAction::History(items),
        });
    }

    /// The main loop calls this after it ran an [`External`].
    pub fn after_external(&mut self, problem: Option<String>) {
        self.reload_all();
        if let Some(p) = problem {
            self.error("Error", &p);
        }
    }

    fn view_current(&mut self) {
        let Some(entry) = self.active_panel().current().filter(|e| !e.is_dir).cloned() else { return };
        match Viewer::from_file(&entry.path, 1) {
            Ok(v) => self.modals.push(Modal::Viewer(v)),
            Err(e) => self.error("View", &format!("Cannot open {}:\n{e}", entry.name)),
        }
    }

    fn edit_current(&mut self) {
        let Some(entry) = self.active_panel().current().filter(|e| !e.is_dir).cloned() else { return };
        if self.settings.internal_editor {
            self.open_editor(&entry.path);
        } else {
            let cwd = self.active_panel().path().to_path_buf();
            self.external = Some(External::Edit { path: entry.path, cwd });
        }
    }

    /// The built-in editor on `path`; a file that does not exist yet is created on save.
    pub fn open_editor(&mut self, path: &Path) {
        let opened =
            if path.exists() { crate::editor::Editor::open(path) } else { Ok(crate::editor::Editor::new_file(path)) };
        match opened {
            Ok(mut e) => {
                e.clipboard = self.clipboard.clone();
                self.modals.push(Modal::Editor(e));
            }
            Err(e) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.error("Edit", &format!("Cannot edit {name}:\n{e}"));
            }
        }
    }

    fn ask_new_file(&mut self) {
        self.modals.push(Modal::Input {
            title: "Edit".into(),
            prompt: "File to edit (a new name creates the file):".into(),
            input: TextInput::default(),
            action: InputAction::NewFile,
        });
    }

    fn start_transfer(&mut self, is_move: bool) {
        let sources = self.active_panel().targets();
        if sources.is_empty() {
            return;
        }
        let verb = if is_move { "Move/rename" } else { "Copy" };
        let what = if sources.len() == 1 {
            format!("\"{}\"", sources[0].name)
        } else {
            format!("{} files/directories", sources.len())
        };
        let initial = self.panels[self.passive()].path().display().to_string();
        self.modals.push(Modal::Input {
            title: verb.into(),
            prompt: format!("{verb} {what} to:"),
            input: TextInput::prefilled(&initial),
            action: InputAction::Transfer { sources, is_move },
        });
    }

    fn do_transfer(&mut self, sources: Vec<FileEntry>, is_move: bool, destination: &str) {
        let dest = absolute(&self.active_panel().path().join(destination.trim()));
        let paths: Vec<PathBuf> = sources.iter().map(|s| s.path.clone()).collect();

        let items: Vec<TransferItem> = if dest.is_dir() {
            ops::items_into(&paths, &dest)
        } else if paths.len() == 1 {
            if !dest.parent().is_some_and(Path::is_dir) {
                self.error("Error", &format!("Directory not found:\n{}", dest.parent().unwrap_or(&dest).display()));
                return;
            }
            vec![TransferItem { source: paths[0].clone(), target: dest.clone() }]
        } else {
            self.error("Error", &format!("Not a directory:\n{}", dest.display()));
            return;
        };

        // A plain rename in place: instant, no dialog.
        if is_move
            && items.len() == 1
            && !items[0].target.exists()
            && items[0].source.parent() == items[0].target.parent()
        {
            let new_name = items[0].target.file_name().map(|n| n.to_string_lossy().into_owned());
            match fs::rename(&items[0].source, &items[0].target) {
                Ok(()) => {
                    self.reload_all();
                    if let Some(name) = new_name {
                        self.active_mut().focus(&name);
                    }
                }
                Err(e) => self.error("Rename", &e.to_string()),
            }
            return;
        }

        let (tx, rx) = mpsc::channel();
        let mut resolver =
            if self.settings.confirm_overwrite { ConflictResolver::ask(tx) } else { ConflictResolver::overwrite_all() };
        let title = if is_move { "Move" } else { "Copy" };
        let job = Job::spawn(title, Some(rx), move |progress, cancel| {
            JobOutcome::Transfer(ops::transfer(&items, is_move, &mut resolver, progress, cancel))
        });
        self.job = Some(RunningJob { job, kind: JobKind::Transfer { is_move } });
        self.modals.push(Modal::Progress);
    }

    fn delete_targets(&mut self) {
        let targets = self.active_panel().targets();
        if targets.is_empty() {
            return;
        }
        let paths: Vec<PathBuf> = targets.iter().map(|t| t.path.clone()).collect();
        if self.settings.confirm_delete {
            let what = if targets.len() == 1 {
                format!("\"{}\"", targets[0].name)
            } else {
                format!("{} files/directories", targets.len())
            };
            self.modals.push(Modal::Confirm {
                title: "Delete".into(),
                text: format!("Delete {what}?"),
                yes: true,
                action: ConfirmAction::Delete(paths),
            });
        } else {
            self.do_delete(paths);
        }
    }

    fn do_delete(&mut self, paths: Vec<PathBuf>) {
        let job = Job::spawn("Delete", None, move |progress, cancel| {
            JobOutcome::Delete(ops::delete(&paths, progress, cancel))
        });
        self.job = Some(RunningJob { job, kind: JobKind::Delete });
        self.modals.push(Modal::Progress);
    }

    fn make_directory(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let path = self.active_panel().path().join(name);
        match fs::create_dir_all(&path) {
            Ok(()) => {
                let first = Path::new(name).components().next().map(|c| c.as_os_str().to_string_lossy().into_owned());
                self.reload_all();
                if let Some(first) = first {
                    self.active_mut().focus(&first);
                }
            }
            Err(e) => self.error("Make directory", &format!("Cannot create {}:\n{e}", path.display())),
        }
    }

    fn request_quit(&mut self) {
        if self.settings.confirm_quit {
            self.modals.push(Modal::Confirm {
                title: "DayCommander".into(),
                text: "Do you really want to quit?".into(),
                yes: true,
                action: ConfirmAction::Quit,
            });
        } else {
            self.quit_now();
        }
    }

    fn quit_now(&mut self) {
        if self.settings.auto_save_setup {
            self.save_setup(false);
        }
        self.quit = true;
    }

    fn swap_panels(&mut self) {
        let (a, b) = (self.panels[0].path().to_path_buf(), self.panels[1].path().to_path_buf());
        let _ = self.panels[0].change_dir(&b);
        let _ = self.panels[1].change_dir(&a);
    }

    fn toggle_hidden(&mut self, p: usize) {
        self.panels[p].show_hidden = !self.panels[p].show_hidden;
        self.panels[p].refresh(None);
    }

    fn choose_drive(&mut self, p: usize) {
        let drives = crate::platform::drives();
        let width = drives.iter().map(|d| d.display().to_string().chars().count()).max().unwrap_or(0);
        let items = drives
            .iter()
            .map(|d| {
                let desc = crate::platform::drive_description(d);
                let path = d.display().to_string();
                if desc.is_empty() { path } else { format!("{path:<width$}  {desc}") }
            })
            .collect();
        let current = drives.iter().position(|d| self.panels[p].path().starts_with(d)).unwrap_or(0);
        self.modals.push(Modal::Choose {
            title: "Drive".into(),
            items,
            selected: current,
            action: ChooseAction::Drive(p, drives),
        });
    }

    fn choose_sort(&mut self, p: usize) {
        let panel = &self.panels[p];
        let items = SortMode::ALL
            .iter()
            .map(|m| {
                let mark =
                    if *m == panel.sort { if panel.descending { " (descending)" } else { " (ascending)" } } else { "" };
                format!("{}{mark}", m.label())
            })
            .collect();
        let selected = SortMode::ALL.iter().position(|m| *m == panel.sort).unwrap_or(0);
        self.modals.push(Modal::Choose { title: "Sort order".into(), items, selected, action: ChooseAction::Sort(p) });
    }

    fn compute_dir_sizes(&mut self) {
        let p = self.active;
        let panel = &self.panels[p];
        let selected: Vec<FileEntry> =
            panel.entries().iter().filter(|e| e.is_dir && !e.is_parent && panel.is_selected(e)).cloned().collect();
        let dirs: Vec<FileEntry> = if selected.is_empty() {
            panel.entries().iter().filter(|e| e.is_dir && !e.is_parent).cloned().collect()
        } else {
            selected
        };
        let job = Job::spawn("Directory sizes", None, move |progress, cancel| {
            progress.set_totals(dirs.len() as u64, 0);
            let mut sizes = Vec::new();
            for d in &dirs {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                progress.start_file(&d.name, 0);
                sizes.push((d.name.clone(), ops::measure(std::slice::from_ref(&d.path), cancel).1));
                progress.complete_file();
            }
            JobOutcome::DirSizes(sizes)
        });
        self.job = Some(RunningJob { job, kind: JobKind::DirSizes { panel: p } });
        self.modals.push(Modal::Progress);
    }

    fn find_file(&mut self) {
        let options = self.last_search.clone().unwrap_or_else(|| SearchOptions::new(self.active_panel().path()));
        self.modals.push(Modal::Find(FindForm::new(&options)));
    }

    fn show_help(&mut self) {
        let text = format!(
            "DayCommander {VERSION} (Rust + ratatui) - keyboard\n\n\
             Tab            switch panel\n\
             Enter          open directory / file (or run command line)\n\
             Backspace      parent directory\n\
             Left / Right   page up / page down (when nothing is typed)\n\
             Insert         select / unselect file\n\
             +  \\  *        select by mask / unselect / invert\n\
             F3 / F4        view / edit (Shift+F4: new file)\n\
             F5 / F6        copy / move or rename\n\
             F7 / F8        make directory / delete\n\
             F9             menu        F10  quit\n\
             Alt+F7         find file\n\
             Alt+F1/F2      drive for the left / right panel\n\
             Ctrl+R         rescan      Ctrl+U  swap panels\n\
             Ctrl+H         show / hide hidden files\n\
             Ctrl+Enter     put the file name on the command line\n\
             Ctrl+O         hide the panels: the console with command output\n\
             Alt+P / Alt+N  previous / next command,  Alt+H  history\n\n\
             Viewer (F3):   F7 or / search,  n / Shift+F7 next,  N previous,  F4 hex\n\
                            F8 Markdown: formatted (tables, code blocks) or source\n\
                            select: mouse drag, Shift+Down / Up, Ctrl+A;  Ctrl+C copy\n\
             Editor (F4):   F2 / Ctrl+S save,  F10 / Esc leave,  Shift+arrows select,\n\
                            Ctrl+C / X / V copy, cut, paste,  Ctrl+Z / Ctrl+Y undo, redo,\n\
                            F7 search,  Shift+F7 next,  F4 replace,  F8 / Ctrl+K delete line,\n\
                            Ctrl+G go to line,  Ctrl+A select all\n\n\
             Commands typed below the panels run in the console; Ctrl+O shows their output.\n\
             Settings: {}",
            self.store.file.display()
        );
        self.message("Help", &text);
    }

    // ---- settings -------------------------------------------------------------------------------

    fn save_setup(&mut self, confirm: bool) {
        self.settings.left.capture(&self.panels[0]);
        self.settings.right.capture(&self.panels[1]);
        if self.try_save() && confirm {
            let text = format!("Setup saved to\n{}", self.store.file.display());
            self.message("Save setup", &text);
        }
    }

    /// Saves a changed option right away, without touching the remembered panels.
    fn save_settings_only(&mut self) {
        let mut store = self.store.clone();
        let on_disk = store.load();
        self.settings.left = on_disk.left;
        self.settings.right = on_disk.right;
        self.try_save();
    }

    fn try_save(&mut self) -> bool {
        match self.store.save(&self.settings) {
            Ok(()) => true,
            Err(e) => {
                let text = format!("Cannot save {}:\n{e}", self.store.file.display());
                self.error("Settings", &text);
                false
            }
        }
    }

    // ---- menu -------------------------------------------------------------------------------------

    fn open_menu(&mut self) {
        self.menu = Some(MenuState { menu: if self.active == 1 { 4 } else { 0 }, item: 0 });
    }

    fn menu_key(&mut self, key: KeyEvent) {
        let all = menus();
        let Some(mut state) = self.menu else { return };
        let count = all.len();
        let items = &all[state.menu].items;
        let step = |from: usize, delta: isize| -> usize {
            let n = items.len() as isize;
            let mut i = from as isize;
            for _ in 0..n {
                i = (i + delta).rem_euclid(n);
                if items[i as usize].action.is_some() {
                    break;
                }
            }
            i as usize
        };

        match key.code {
            KeyCode::Esc | KeyCode::F(9) | KeyCode::F(10) => self.menu = None,
            KeyCode::Left => {
                state = MenuState { menu: (state.menu + count - 1) % count, item: 0 };
                self.menu = Some(state);
            }
            KeyCode::Right => {
                state = MenuState { menu: (state.menu + 1) % count, item: 0 };
                self.menu = Some(state);
            }
            KeyCode::Up => self.menu = Some(MenuState { item: step(state.item, -1), ..state }),
            KeyCode::Down => self.menu = Some(MenuState { item: step(state.item, 1), ..state }),
            KeyCode::Home => self.menu = Some(MenuState { item: 0, ..state }),
            KeyCode::End => self.menu = Some(MenuState { item: step(0, -1), ..state }),
            KeyCode::Enter => {
                let action = items[state.item].action;
                self.menu = None;
                if let Some(a) = action {
                    self.menu_action(a);
                }
            }
            KeyCode::Char(c) => {
                let c = c.to_ascii_lowercase();
                if let Some(found) = items.iter().find(|i| i.action.is_some() && hot_key(i.label) == Some(c)) {
                    let action = found.action;
                    self.menu = None;
                    if let Some(a) = action {
                        self.menu_action(a);
                    }
                } else if let Some(m) = all.iter().position(|m| hot_key(m.title) == Some(c)) {
                    self.menu = Some(MenuState { menu: m, item: 0 });
                }
            }
            _ => {}
        }
    }

    pub fn menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::View => self.view_current(),
            MenuAction::Edit => self.edit_current(),
            MenuAction::Copy => self.start_transfer(false),
            MenuAction::Move => self.start_transfer(true),
            MenuAction::Mkdir => self.function_key(7),
            MenuAction::Delete => self.delete_targets(),
            MenuAction::SelectGroup => {
                self.selection_key('+');
            }
            MenuAction::UnselectGroup => {
                self.selection_key('\\');
            }
            MenuAction::InvertSelection => {
                self.selection_key('*');
            }
            MenuAction::Quit => self.request_quit(),
            MenuAction::Find => self.find_file(),
            MenuAction::Swap => self.swap_panels(),
            MenuAction::Compare => self.modals.push(Modal::Choose {
                title: "Compare directories".into(),
                items: vec!["Quick (newer)".into(), "Size only".into(), "Thorough (content)".into()],
                selected: 0,
                action: ChooseAction::Compare,
            }),
            MenuAction::DirSizes => self.compute_dir_sizes(),
            MenuAction::Help => self.show_help(),
            MenuAction::Sort(p) => self.choose_sort(p),
            MenuAction::Filter(p) => {
                let current = self.panels[p].filter.clone().unwrap_or_else(|| "*".into());
                self.modals.push(Modal::Input {
                    title: "Filter".into(),
                    prompt: "Show only files matching (empty = all):".into(),
                    input: TextInput::prefilled(&current),
                    action: InputAction::Filter(p),
                });
            }
            MenuAction::ToggleHidden(p) => self.toggle_hidden(p),
            MenuAction::Drive(p) => self.choose_drive(p),
            MenuAction::Rescan(p) => self.panels[p].refresh(None),
            MenuAction::Configuration => self.modals.push(Modal::Checks {
                title: "Configuration".into(),
                items: vec![
                    ("Auto save setup on exit".into(), self.settings.auto_save_setup),
                    ("Remember directories on exit".into(), self.settings.remember_directories),
                    ("Use the built-in editor (F4)".into(), self.settings.internal_editor),
                    ("Shell follows the panel on exit (F10)".into(), self.settings.shell_follows_panel),
                ],
                selected: 0,
                action: ChecksAction::Configuration,
            }),
            MenuAction::Confirmation => self.modals.push(Modal::Checks {
                title: "Confirmation".into(),
                items: vec![
                    ("Confirm delete".into(), self.settings.confirm_delete),
                    ("Confirm overwrite".into(), self.settings.confirm_overwrite),
                    ("Confirm quit".into(), self.settings.confirm_quit),
                ],
                selected: 0,
                action: ChecksAction::Confirmation,
            }),
            MenuAction::Editor => {
                let current = self.settings.editor.clone().unwrap_or_default();
                self.modals.push(Modal::Input {
                    title: "Editor".into(),
                    prompt: "Program for F4 (empty = $EDITOR or Notepad):".into(),
                    input: TextInput::new(&current),
                    action: InputAction::Editor,
                });
            }
            MenuAction::Skin => {
                let mut errors = Vec::new();
                let skins = Skin::all(&self.store.skins_dir(), &mut errors);
                let selected = skins.iter().position(|s| s.id.eq_ignore_ascii_case(&self.skin.id)).unwrap_or(0);
                self.modals.push(Modal::Skins { skins, selected, original: self.skin.clone(), errors });
            }
            MenuAction::SaveSetup => self.save_setup(true),
        }
    }

    // ---- dialogs ------------------------------------------------------------------------------------

    fn modal_key(&mut self, modal: &mut Modal, key: KeyEvent) -> Step {
        match modal {
            Modal::Message { .. } => match key.code {
                KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ') | KeyCode::F(10) => Step::Close,
                _ => Step::Keep,
            },

            Modal::Confirm { yes, .. } => {
                let answer = match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') => Some(true),
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => Some(false),
                    KeyCode::Enter => Some(*yes),
                    KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                        *yes = !*yes;
                        None
                    }
                    _ => None,
                };
                match answer {
                    None => Step::Keep,
                    Some(false) => Step::Close,
                    Some(true) => {
                        let Modal::Confirm { action, .. } = std::mem::replace(modal, Modal::Progress) else {
                            unreachable!()
                        };
                        match action {
                            ConfirmAction::Delete(paths) => self.do_delete(paths),
                            ConfirmAction::Quit => self.quit_now(),
                        }
                        Step::Close
                    }
                }
            }

            Modal::Input { input, .. } => match key.code {
                KeyCode::Esc => Step::Close,
                KeyCode::Enter => {
                    let text = input.text();
                    let Modal::Input { action, .. } = std::mem::replace(modal, Modal::Progress) else { unreachable!() };
                    self.input_done(action, text);
                    Step::Close
                }
                _ => {
                    input.handle_key(key);
                    Step::Keep
                }
            },

            Modal::Choose { items, selected, .. } => {
                let n = items.len();
                match key.code {
                    KeyCode::Esc => return Step::Close,
                    KeyCode::Up => *selected = selected.saturating_sub(1),
                    KeyCode::Down => *selected = (*selected + 1).min(n.saturating_sub(1)),
                    KeyCode::Home | KeyCode::PageUp => *selected = 0,
                    KeyCode::End | KeyCode::PageDown => *selected = n.saturating_sub(1),
                    KeyCode::Enter => {
                        let index = *selected;
                        let Modal::Choose { action, .. } = std::mem::replace(modal, Modal::Progress) else {
                            unreachable!()
                        };
                        self.choose_done(action, index);
                        return Step::Close;
                    }
                    _ => {}
                }
                Step::Keep
            }

            Modal::Checks { items, selected, .. } => {
                match key.code {
                    KeyCode::Esc => return Step::Close,
                    KeyCode::Up => *selected = selected.saturating_sub(1),
                    KeyCode::Down | KeyCode::Tab => *selected = (*selected + 1).min(items.len() - 1),
                    KeyCode::Char(' ') | KeyCode::Char('x') => items[*selected].1 = !items[*selected].1,
                    KeyCode::Enter => {
                        let values: Vec<bool> = items.iter().map(|i| i.1).collect();
                        let Modal::Checks { action, .. } = std::mem::replace(modal, Modal::Progress) else {
                            unreachable!()
                        };
                        self.checks_done(action, &values);
                        return Step::Close;
                    }
                    _ => {}
                }
                Step::Keep
            }

            Modal::Progress => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Char('c') | KeyCode::Char('C'))
                    && let Some(j) = &self.job
                {
                    j.job.cancel.store(true, Ordering::Relaxed);
                }
                Step::Keep
            }

            Modal::Conflict { focus, reply, .. } => {
                let pressed = match key.code {
                    KeyCode::Esc => Some(4),
                    KeyCode::Enter => Some(*focus),
                    KeyCode::Left | KeyCode::BackTab => {
                        *focus = (*focus + CONFLICT_BUTTONS.len() - 1) % CONFLICT_BUTTONS.len();
                        None
                    }
                    KeyCode::Right | KeyCode::Tab => {
                        *focus = (*focus + 1) % CONFLICT_BUTTONS.len();
                        None
                    }
                    KeyCode::Char(c) => {
                        CONFLICT_BUTTONS.iter().position(|(l, _)| hot_key(l) == Some(c.to_ascii_lowercase()))
                    }
                    _ => None,
                };
                match pressed {
                    Some(i) => {
                        let _ = reply.send(CONFLICT_BUTTONS[i].1);
                        Step::Close
                    }
                    None => Step::Keep,
                }
            }

            Modal::Find(form) => match key.code {
                KeyCode::Esc => Step::Close,
                KeyCode::Enter => {
                    let options = form.options();
                    self.last_search = Some(options.clone());
                    match options.validate() {
                        Ok(()) => {
                            self.modals.push(Modal::Results(FindResults::start(options)));
                            Step::Close
                        }
                        Err(e) => {
                            // The form stays open under the message, so the user can fix it.
                            self.error("Find file", &e);
                            Step::Keep
                        }
                    }
                }
                KeyCode::Tab | KeyCode::Down => {
                    form.focus = (form.focus + 1) % 7;
                    Step::Keep
                }
                KeyCode::BackTab | KeyCode::Up => {
                    form.focus = (form.focus + 6) % 7;
                    Step::Keep
                }
                KeyCode::Char(' ') if form.focus >= 3 => {
                    form.checks[form.focus - 3] = !form.checks[form.focus - 3];
                    Step::Keep
                }
                _ => {
                    match form.focus {
                        0 => form.start.handle_key(key),
                        1 => form.masks.handle_key(key),
                        2 => form.content.handle_key(key),
                        _ => false,
                    };
                    Step::Keep
                }
            },

            Modal::Results(results) => self.results_key(results, key),

            Modal::Skins { skins, selected, original, .. } => {
                match key.code {
                    KeyCode::Esc => {
                        self.skin = original.clone();
                        return Step::Close;
                    }
                    KeyCode::Enter => {
                        self.skin = skins[*selected].clone();
                        self.settings.skin = self.skin.id.clone();
                        self.save_settings_only();
                        return Step::Close;
                    }
                    KeyCode::Up => *selected = selected.saturating_sub(1),
                    KeyCode::Down => *selected = (*selected + 1).min(skins.len() - 1),
                    KeyCode::Home => *selected = 0,
                    KeyCode::End => *selected = skins.len() - 1,
                    _ => return Step::Keep,
                }
                // Moving through the list previews the skin on the whole screen.
                self.skin = skins[*selected].clone();
                Step::Keep
            }

            Modal::Viewer(viewer) => match viewer.handle_key(key) {
                ViewerAction::Keep => Step::Keep,
                ViewerAction::Close => Step::Close,
                ViewerAction::Copy(text) => {
                    viewer.note = Some(copied_note(&text));
                    self.set_clipboard(text);
                    Step::Keep
                }
            },

            Modal::Editor(editor) => {
                if key.code == KeyCode::F(1) && editor.prompt.is_none() && editor.ask_quit.is_none() {
                    self.message("Editor", EDITOR_HELP);
                    return Step::Keep;
                }
                // Paste what another program copied (where the system clipboard can be read).
                let paste = matches!(key.code, KeyCode::Char('v' | 'V'))
                    && key.modifiers.contains(KeyModifiers::CONTROL)
                    || key.code == KeyCode::Insert && key.modifiers.contains(KeyModifiers::SHIFT);
                if paste
                    && self.system_clipboard
                    && let Some(text) = crate::clipboard::get()
                {
                    editor.clipboard = text;
                }
                let action = editor.handle_key(key);
                editor.scroll_to_cursor();
                // One clipboard for the viewer and all editors; a copy also goes to the system.
                if editor.clipboard != self.clipboard {
                    let text = editor.clipboard.clone();
                    self.set_clipboard(text);
                }
                match action {
                    crate::editor::EditorAction::Keep => Step::Keep,
                    crate::editor::EditorAction::Close => {
                        let name = editor.path.file_name().map(|n| n.to_string_lossy().into_owned());
                        let dir = editor.path.parent().map(Path::to_path_buf);
                        self.reload_all();
                        // A new file shows up in the panel with the cursor on it.
                        if let (Some(name), Some(dir)) = (name, dir)
                            && self.active_panel().path() == dir
                        {
                            self.active_mut().focus(&name);
                        }
                        Step::Close
                    }
                }
            }
        }
    }

    fn results_key(&mut self, r: &mut FindResults, key: KeyEvent) -> Step {
        r.drain();
        let n = r.hits.len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                r.stop();
                return Step::Close;
            }
            KeyCode::Up => r.selected = r.selected.saturating_sub(1),
            KeyCode::Down => r.selected = (r.selected + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => r.selected = r.selected.saturating_sub(10),
            KeyCode::PageDown => r.selected = (r.selected + 10).min(n.saturating_sub(1)),
            KeyCode::Home => r.selected = 0,
            KeyCode::End => r.selected = n.saturating_sub(1),
            KeyCode::Char('s') => r.stop(),
            KeyCode::Char('a') => {
                r.stop();
                let options = r.options.clone();
                self.modals.push(Modal::Find(FindForm::new(&options)));
                return Step::Close;
            }
            KeyCode::F(3) | KeyCode::Char('v') => {
                if let Some(hit) = r.hits.get(r.selected).filter(|h| !h.is_dir) {
                    match Viewer::from_file(&hit.path, hit.line.unwrap_or(1)) {
                        Ok(v) => self.modals.push(Modal::Viewer(v)),
                        Err(e) => self.error("View", &e.to_string()),
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char('c') => {
                if let Some(hit) = r.hits.get(r.selected).cloned() {
                    r.stop();
                    let dir = hit.path.parent().map(Path::to_path_buf).unwrap_or_else(|| hit.path.clone());
                    let name = hit.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    match self.active_mut().change_dir(&dir) {
                        Ok(()) => {
                            self.active_mut().focus(&name);
                        }
                        Err(e) => self.error("Find file", &e),
                    }
                    return Step::Close;
                }
            }
            _ => {}
        }
        Step::Keep
    }

    fn input_done(&mut self, action: InputAction, text: String) {
        match action {
            InputAction::Transfer { sources, is_move } => {
                if !text.trim().is_empty() {
                    self.do_transfer(sources, is_move, &text);
                }
            }
            InputAction::Mkdir => self.make_directory(&text),
            InputAction::Filter(p) => {
                let t = text.trim();
                self.panels[p].filter = if t.is_empty() || t == "*" || t == "*.*" { None } else { Some(t.to_string()) };
                self.panels[p].refresh(None);
            }
            InputAction::Select(select) => {
                if !text.trim().is_empty() {
                    self.active_mut().select_pattern(&text, select);
                }
            }
            InputAction::NewFile => {
                let name = text.trim();
                if !name.is_empty() {
                    let path = absolute(&self.active_panel().path().join(name));
                    if path.is_dir() {
                        self.error("Edit", &format!("{} is a directory.", path.display()));
                    } else {
                        self.open_editor(&path);
                    }
                }
            }
            InputAction::Editor => {
                self.settings.editor = Some(text.trim().to_string()).filter(|t| !t.is_empty());
                self.save_settings_only();
            }
        }
    }

    fn choose_done(&mut self, action: ChooseAction, index: usize) {
        match action {
            ChooseAction::History(items) => {
                if let Some(cmd) = items.get(index) {
                    self.command.set(cmd);
                    self.history.reset();
                }
            }
            ChooseAction::Sort(p) => {
                let mode = SortMode::ALL[index];
                let panel = &mut self.panels[p];
                if panel.sort == mode {
                    panel.descending = !panel.descending;
                } else {
                    panel.sort = mode;
                    panel.descending = false;
                }
                panel.refresh(None);
            }
            ChooseAction::Drive(p, drives) => {
                if let Some(d) = drives.get(index)
                    && let Err(e) = self.panels[p].change_dir(d)
                {
                    self.error("Drive", &e);
                }
            }
            ChooseAction::Compare => {
                let mode = [CompareMode::Quick, CompareMode::Size, CompareMode::Thorough][index];
                let (l, r) = compare(self.panels[0].entries(), self.panels[1].entries(), mode);
                let (nl, nr) = (l.len(), r.len());
                self.panels[0].select_names(l.iter().map(String::as_str));
                self.panels[1].select_names(r.iter().map(String::as_str));
                if nl + nr == 0 {
                    self.message("Compare directories", "The directories are the same.");
                }
            }
        }
    }

    fn checks_done(&mut self, action: ChecksAction, values: &[bool]) {
        match action {
            ChecksAction::Configuration => {
                self.settings.auto_save_setup = values[0];
                self.settings.remember_directories = values[1];
                self.settings.internal_editor = values[2];
                self.settings.shell_follows_panel = values[3];
            }
            ChecksAction::Confirmation => {
                self.settings.confirm_delete = values[0];
                self.settings.confirm_overwrite = values[1];
                self.settings.confirm_quit = values[2];
            }
        }
        self.save_settings_only();
    }

    /// Text for the conflict dialog's size/time lines.
    pub fn describe(size: u64, time: Option<SystemTime>) -> String {
        format!("{:>14} B   {}", crate::format::group_digits(size), crate::format::full_time(time))
    }
}
