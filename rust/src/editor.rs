//! F4: the built-in text editor, in the spirit of mc's mcedit.
//!
//! Plain UTF-8 text; line endings (LF or CRLF), a byte-order mark and the final newline are
//! kept as they were. Shift+arrows select, Ctrl+C / Ctrl+X / Ctrl+V copy, cut and paste,
//! Ctrl+Z / Ctrl+Y undo and redo, F7 searches, F4 replaces, F2 saves, F10 or Esc leaves.

use std::fs;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::format::width;
use crate::text_input::TextInput;

/// Files larger than this are not opened (use an external editor).
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Tab stops every this many columns.
pub const TAB: usize = 4;
const UNDO_LEVELS: usize = 200;

/// A place in the text: line and character (not byte) index.
pub type Pos = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptKind {
    Search,
    ReplaceFind,
    ReplaceWith(String),
    GotoLine,
}

#[derive(Debug, Clone)]
pub struct Prompt {
    pub kind: PromptKind,
    pub input: TextInput,
}

impl Prompt {
    pub fn label(&self) -> &'static str {
        match self.kind {
            PromptKind::Search => "Search for: ",
            PromptKind::ReplaceFind => "Replace: ",
            PromptKind::ReplaceWith(_) => "Replace with: ",
            PromptKind::GotoLine => "Go to line: ",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EditorAction {
    Keep,
    Close,
}

/// The buttons of the "save changes?" question when leaving with unsaved changes.
pub const QUIT_BUTTONS: [&str; 3] = ["&Save", "&Don't save", "&Cancel"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditKind {
    Typing,
    Other,
}

#[derive(Debug, Clone)]
struct Snapshot {
    lines: Vec<String>,
    cursor: Pos,
    modified: bool,
}

#[derive(Debug, Clone)]
pub struct Editor {
    pub path: PathBuf,
    lines: Vec<String>,
    crlf: bool,
    bom: bool,
    /// Cursor line and character.
    pub row: usize,
    pub col: usize,
    /// The display column Up/Down try to keep.
    want_x: usize,
    /// Selection start; the selection runs from here to the cursor.
    anchor: Option<Pos>,
    pub top: usize,
    /// First display column on screen.
    pub left: usize,
    /// Text rows and columns on screen, set while drawing.
    pub page: usize,
    pub cols: usize,
    pub modified: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: Option<(EditKind, usize)>,
    pub clipboard: String,
    pub prompt: Option<Prompt>,
    pub note: Option<String>,
    last_search: Option<String>,
    /// Leaving with unsaved changes: the focused button of the question.
    pub ask_quit: Option<usize>,
    /// Indent with tabs (the file already does) or with spaces.
    tabs: bool,
    /// The language for syntax colours, from the file name.
    pub lang: Option<&'static crate::highlight::Lang>,
}

impl Editor {
    /// An empty editor for a file that does not exist yet (Shift+F4); saving creates it.
    pub fn new_file(path: &Path) -> Editor {
        Editor::from_text(path, "")
    }

    pub fn open(path: &Path) -> Result<Editor, String> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > MAX_BYTES {
            return Err(format!(
                "The file is larger than {} MB.\nSet an external editor in Options > Editor.",
                MAX_BYTES / 1024 / 1024
            ));
        }
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        if bytes.iter().take(8192).any(|&b| b == 0) {
            return Err("This looks like a binary file.\nView it with F3 (F4 there shows hex).".into());
        }
        let (bom, body) = match bytes.strip_prefix(b"\xEF\xBB\xBF") {
            Some(rest) => (true, rest),
            None => (false, &bytes[..]),
        };
        let text = std::str::from_utf8(body).map_err(|_| {
            "The file is not UTF-8 text (perhaps Windows-1250).\nSet an external editor in Options > Editor\nand turn off the built-in one in Options > Configuration.".to_string()
        })?;
        let mut editor = Editor::from_text(path, text);
        editor.bom = bom;
        Ok(editor)
    }

    fn from_text(path: &Path, text: &str) -> Editor {
        let crlf = text.contains("\r\n");
        let lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
        let tabs = lines.iter().any(|l| l.starts_with('\t'));
        Editor {
            path: path.to_path_buf(),
            lines,
            crlf,
            bom: false,
            row: 0,
            col: 0,
            want_x: 0,
            anchor: None,
            top: 0,
            left: 0,
            page: 20,
            cols: 80,
            modified: false,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            clipboard: String::new(),
            prompt: None,
            note: None,
            last_search: None,
            ask_quit: None,
            tabs,
            lang: crate::highlight::detect(path),
        }
    }

    // ---- reading ------------------------------------------------------------------------------

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn line_len(&self, row: usize) -> usize {
        self.lines[row].chars().count()
    }

    pub fn cursor(&self) -> Pos {
        (self.row, self.col)
    }

    /// The selection, start before end; None when nothing is selected.
    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        let c = self.cursor();
        match a.cmp(&c) {
            std::cmp::Ordering::Less => Some((a, c)),
            std::cmp::Ordering::Greater => Some((c, a)),
            std::cmp::Ordering::Equal => None,
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection()?;
        Some(self.range_text(a, b))
    }

    fn range_text(&self, a: Pos, b: Pos) -> String {
        if a.0 == b.0 {
            return chars(&self.lines[a.0], a.1, b.1);
        }
        let mut out = chars(&self.lines[a.0], a.1, usize::MAX);
        for line in &self.lines[a.0 + 1..b.0] {
            out.push('\n');
            out.push_str(line);
        }
        out.push('\n');
        out.push_str(&chars(&self.lines[b.0], 0, b.1));
        out
    }

    /// The display column of character `col` in line `row` (tabs expanded, wide characters).
    pub fn x_of(&self, row: usize, col: usize) -> usize {
        let mut x = 0;
        for c in self.lines[row].chars().take(col) {
            x += char_cols(c, x);
        }
        x
    }

    /// The character at (or just before) display column `x`.
    fn col_at(&self, row: usize, target: usize) -> usize {
        let mut x = 0;
        for (i, c) in self.lines[row].chars().enumerate() {
            let w = char_cols(c, x);
            if x + w > target {
                return i;
            }
            x += w;
        }
        self.line_len(row)
    }

    /// The colours of the lines from `from` on, `count` of them. The state is carried from the
    /// top of the file, so a block comment opened above the screen still shows; very long
    /// files start fresh at the screen's first line.
    pub fn spans(&self, from: usize, count: usize) -> Vec<Vec<crate::highlight::Span>> {
        use crate::highlight::{State, line};
        let Some(lang) = self.lang else { return vec![Vec::new(); count] };
        let mut state = State::Normal;
        if self.lines.len() <= 50_000 {
            for text in &self.lines[..from.min(self.lines.len())] {
                state = line(lang, text, state).1;
            }
        }
        self.lines
            .iter()
            .skip(from)
            .take(count)
            .map(|text| {
                let (spans, next) = line(lang, text, state);
                state = next;
                spans
            })
            .collect()
    }

    // ---- editing primitives -------------------------------------------------------------------

    fn snapshot(&mut self, kind: EditKind) {
        // Typing on one line is undone as one step.
        if kind == EditKind::Typing && self.last_edit == Some((EditKind::Typing, self.row)) {
            return;
        }
        self.last_edit = Some((kind, self.row));
        self.undo.push(Snapshot { lines: self.lines.clone(), cursor: self.cursor(), modified: self.modified });
        if self.undo.len() > UNDO_LEVELS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn set_cursor(&mut self, (row, col): Pos) {
        self.row = row.min(self.lines.len() - 1);
        self.col = col.min(self.line_len(self.row));
        self.want_x = self.x_of(self.row, self.col);
    }

    /// Removes the text between `a` and `b` (a before b) and puts the cursor at `a`.
    fn delete_range(&mut self, a: Pos, b: Pos) {
        let tail = chars(&self.lines[b.0], b.1, usize::MAX);
        let head = chars(&self.lines[a.0], 0, a.1);
        self.lines.splice(a.0..=b.0, [head + &tail]);
        self.anchor = None;
        self.modified = true;
        self.set_cursor(a);
    }

    /// Inserts text (it may hold newlines) at the cursor, replacing the selection.
    fn insert_text(&mut self, text: &str) {
        if let Some((a, b)) = self.selection() {
            self.delete_range(a, b);
        }
        self.anchor = None;
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let line = &self.lines[self.row];
        let head = chars(line, 0, self.col);
        let tail = chars(line, self.col, usize::MAX);
        let mut parts: Vec<String> = text.split('\n').map(str::to_string).collect();
        let last = parts.len() - 1;
        let end_col = parts[last].chars().count() + if last == 0 { self.col } else { 0 };
        parts[0] = head + &parts[0];
        parts[last].push_str(&tail);
        let end_row = self.row + last;
        self.lines.splice(self.row..=self.row, parts);
        self.modified = true;
        self.set_cursor((end_row, end_col));
    }

    fn delete_selection(&mut self) -> bool {
        match self.selection() {
            Some((a, b)) => {
                self.snapshot(EditKind::Other);
                self.delete_range(a, b);
                true
            }
            None => false,
        }
    }

    // ---- commands -----------------------------------------------------------------------------

    pub fn type_char(&mut self, c: char) {
        self.snapshot(if self.selection().is_some() { EditKind::Other } else { EditKind::Typing });
        self.insert_text(&c.to_string());
    }

    /// Bracketed paste from the terminal, or Ctrl+V.
    pub fn paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.snapshot(EditKind::Other);
        self.insert_text(text);
    }

    fn new_line(&mut self) {
        self.snapshot(EditKind::Other);
        // Keep the indentation of the line (up to the cursor).
        let indent: String =
            self.lines[self.row].chars().take(self.col).take_while(|c| *c == ' ' || *c == '\t').collect();
        self.insert_text(&format!("\n{indent}"));
    }

    fn tab(&mut self) {
        if self.tabs {
            self.type_char('\t');
        } else {
            let x = self.x_of(self.row, self.col);
            self.snapshot(EditKind::Typing);
            self.insert_text(&" ".repeat(TAB - x % TAB));
        }
    }

    fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.col > 0 {
            self.snapshot(EditKind::Other);
            self.delete_range((self.row, self.col - 1), self.cursor());
        } else if self.row > 0 {
            self.snapshot(EditKind::Other);
            let prev = (self.row - 1, self.line_len(self.row - 1));
            self.delete_range(prev, self.cursor());
        }
    }

    fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.col < self.line_len(self.row) {
            self.snapshot(EditKind::Other);
            self.delete_range(self.cursor(), (self.row, self.col + 1));
        } else if self.row + 1 < self.lines.len() {
            self.snapshot(EditKind::Other);
            self.delete_range(self.cursor(), (self.row + 1, 0));
        }
    }

    /// F8 / Ctrl+K: the selection, or the whole line.
    fn delete_line(&mut self) {
        if self.delete_selection() {
            return;
        }
        self.snapshot(EditKind::Other);
        if self.lines.len() == 1 {
            self.lines[0].clear();
        } else {
            self.lines.remove(self.row);
        }
        self.modified = true;
        let row = self.row.min(self.lines.len() - 1);
        let col = self.col_at(row, self.want_x);
        let x = self.want_x;
        self.set_cursor((row, col));
        self.want_x = x;
    }

    fn copy(&mut self) {
        if let Some(text) = self.selected_text() {
            self.clipboard = text;
        }
    }

    fn cut(&mut self) {
        if let Some(text) = self.selected_text() {
            self.clipboard = text;
            self.delete_selection();
        }
    }

    pub fn undo(&mut self) {
        let Some(s) = self.undo.pop() else {
            self.note = Some("Nothing to undo".into());
            return;
        };
        self.redo.push(Snapshot {
            lines: std::mem::replace(&mut self.lines, s.lines),
            cursor: self.cursor(),
            modified: self.modified,
        });
        self.modified = s.modified;
        self.anchor = None;
        self.last_edit = None;
        self.set_cursor(s.cursor);
    }

    pub fn redo(&mut self) {
        let Some(s) = self.redo.pop() else {
            self.note = Some("Nothing to redo".into());
            return;
        };
        self.undo.push(Snapshot {
            lines: std::mem::replace(&mut self.lines, s.lines),
            cursor: self.cursor(),
            modified: self.modified,
        });
        self.modified = true;
        self.anchor = None;
        self.last_edit = None;
        self.set_cursor(s.cursor);
    }

    pub fn save(&mut self) -> bool {
        let mut text = self.lines.join(if self.crlf { "\r\n" } else { "\n" });
        if self.bom {
            text.insert(0, '\u{feff}');
        }
        match fs::write(&self.path, text) {
            Ok(()) => {
                self.modified = false;
                self.note = Some(format!("Saved {}", self.path.display()));
                true
            }
            Err(e) => {
                self.note = Some(format!("Cannot save: {e}"));
                false
            }
        }
    }

    /// Finds `text` (ignoring case) after the cursor, or before the selection when going back;
    /// wraps around. The match is selected.
    pub fn search(&mut self, text: &str, forward: bool) -> bool {
        self.last_search = Some(text.to_string());
        if text.is_empty() {
            return false;
        }
        let needle: Vec<char> = text.to_lowercase().chars().collect();
        let n = self.lines.len();
        let start = if forward { self.cursor() } else { self.selection().map(|(a, _)| a).unwrap_or(self.cursor()) };
        let starts = |row: usize| -> Vec<usize> {
            let hay: Vec<char> = self.lines[row].to_lowercase().chars().collect();
            if hay.len() < needle.len() {
                return Vec::new();
            }
            (0..=hay.len() - needle.len()).filter(|&i| hay[i..i + needle.len()] == needle[..]).collect()
        };
        for step in 0..=n {
            let row = if forward { (start.0 + step) % n } else { (start.0 + n - step % n) % n };
            let all = starts(row);
            let hit = match (step, forward) {
                (0, true) => all.into_iter().find(|&i| i >= start.1),
                (0, false) => all.into_iter().rev().find(|&i| i < start.1),
                (s, true) if s == n => all.into_iter().find(|&i| i < start.1),
                (s, false) if s == n => all.into_iter().rev().find(|&i| i >= start.1),
                (_, true) => all.into_iter().next(),
                (_, false) => all.into_iter().next_back(),
            };
            if let Some(i) = hit {
                let wrapped = if forward { start.0 + step >= n } else { step > start.0 } || step == n;
                self.note = wrapped.then(|| "Search continued from the other end".to_string());
                self.set_cursor((row, i));
                self.anchor = Some((row, i));
                self.set_cursor((row, i + needle.len()));
                return true;
            }
        }
        self.note = Some(format!("Not found: {text}"));
        false
    }

    /// Replaces every `find` (case-sensitive) with `with`; one undo step. Returns the count.
    pub fn replace_all(&mut self, find: &str, with: &str) -> usize {
        if find.is_empty() {
            return 0;
        }
        let text = self.text();
        let count = text.matches(find).count();
        if count > 0 {
            self.snapshot(EditKind::Other);
            self.lines = text.replace(find, with).split('\n').map(str::to_string).collect();
            self.modified = true;
            self.anchor = None;
            let cursor = self.cursor();
            self.set_cursor(cursor);
        }
        self.note = Some(match count {
            0 => format!("Not found: {find}"),
            1 => "Replaced 1 time".into(),
            n => format!("Replaced {n} times"),
        });
        count
    }

    pub fn goto_line(&mut self, line: usize) {
        self.anchor = None;
        self.set_cursor((line.max(1) - 1, 0));
        // Show it a few lines from the top.
        self.top = self.row.saturating_sub(self.page / 3);
    }

    // ---- moving -------------------------------------------------------------------------------

    fn move_to(&mut self, pos: Pos, select: bool, keep_x: bool) {
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor());
            }
        } else {
            self.anchor = None;
        }
        let x = self.want_x;
        self.set_cursor(pos);
        if keep_x {
            self.want_x = x;
        }
        self.last_edit = None;
    }

    fn vertical(&mut self, rows: isize, select: bool) {
        let row = self.row.saturating_add_signed(rows).min(self.lines.len() - 1);
        let col = self.col_at(row, self.want_x);
        self.move_to((row, col), select, true);
    }

    fn word_left(&self) -> Pos {
        if self.col == 0 {
            return if self.row > 0 { (self.row - 1, self.line_len(self.row - 1)) } else { (0, 0) };
        }
        let cs: Vec<char> = self.lines[self.row].chars().collect();
        let mut i = self.col;
        while i > 0 && !cs[i - 1].is_alphanumeric() {
            i -= 1;
        }
        while i > 0 && cs[i - 1].is_alphanumeric() {
            i -= 1;
        }
        (self.row, i)
    }

    fn word_right(&self) -> Pos {
        let cs: Vec<char> = self.lines[self.row].chars().collect();
        if self.col >= cs.len() {
            return if self.row + 1 < self.lines.len() { (self.row + 1, 0) } else { self.cursor() };
        }
        let mut i = self.col;
        while i < cs.len() && cs[i].is_alphanumeric() {
            i += 1;
        }
        while i < cs.len() && !cs[i].is_alphanumeric() {
            i += 1;
        }
        (self.row, i)
    }

    /// Scrolls so the cursor is on screen.
    pub fn scroll_to_cursor(&mut self) {
        let page = self.page.max(1);
        if self.row < self.top {
            self.top = self.row;
        } else if self.row >= self.top + page {
            self.top = self.row + 1 - page;
        }
        let x = self.x_of(self.row, self.col);
        let cols = self.cols.max(2);
        if x < self.left {
            self.left = x.saturating_sub(cols / 4);
        } else if x >= self.left + cols {
            self.left = x + 1 - cols + cols / 4;
        }
    }

    /// The mouse wheel.
    pub fn scroll(&mut self, delta: isize) {
        let max_top = self.lines.len().saturating_sub(1);
        self.top = self.top.saturating_add_signed(delta).min(max_top);
    }

    /// A click on the text at screen row `y` (0 = first text row) and column `x`.
    pub fn click(&mut self, x: usize, y: usize) {
        let row = (self.top + y).min(self.lines.len() - 1);
        let col = self.col_at(row, self.left + x);
        self.move_to((row, col), false, false);
    }

    // ---- keys ---------------------------------------------------------------------------------

    pub fn handle_key(&mut self, key: KeyEvent) -> EditorAction {
        if let Some(focus) = self.ask_quit {
            return self.quit_key(focus, key);
        }
        if let Some(prompt) = self.prompt.take() {
            self.prompt_key(prompt, key);
            return EditorAction::Keep;
        }
        self.note = None;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let page = self.page.max(1) as isize;
        match key.code {
            KeyCode::F(10) | KeyCode::Esc if self.selection().is_none() || key.code == KeyCode::F(10) => {
                return self.leave();
            }
            KeyCode::Esc => self.anchor = None,
            KeyCode::F(2) => {
                self.save();
            }
            KeyCode::Char('s') if ctrl => {
                self.save();
            }
            KeyCode::F(7) if shift => self.search_again(true),
            KeyCode::F(17) => self.search_again(true),
            KeyCode::F(7) => self.ask(PromptKind::Search),
            KeyCode::Char('f') if ctrl => self.ask(PromptKind::Search),
            KeyCode::Char('n') if alt => self.search_again(true),
            KeyCode::Char('p') if alt => self.search_again(false),
            KeyCode::F(4) => self.ask(PromptKind::ReplaceFind),
            KeyCode::Char('h') if ctrl => self.ask(PromptKind::ReplaceFind),
            KeyCode::Char('g') if ctrl => self.ask(PromptKind::GotoLine),
            KeyCode::Char('l') if alt => self.ask(PromptKind::GotoLine),
            KeyCode::Char('z') if ctrl => self.undo(),
            KeyCode::Char('y') if ctrl => self.redo(),
            KeyCode::Char('a') if ctrl => {
                self.anchor = Some((0, 0));
                let last = self.lines.len() - 1;
                self.set_cursor((last, self.line_len(last)));
            }
            KeyCode::Char('c') if ctrl => self.copy(),
            KeyCode::Insert if ctrl => self.copy(),
            KeyCode::Char('x') if ctrl => self.cut(),
            KeyCode::Delete if shift => self.cut(),
            KeyCode::Char('v') if ctrl => {
                let text = self.clipboard.clone();
                self.paste(&text);
            }
            KeyCode::Insert if shift => {
                let text = self.clipboard.clone();
                self.paste(&text);
            }
            KeyCode::Char('k') if ctrl => self.delete_line(),
            KeyCode::F(8) => self.delete_line(),
            KeyCode::Char(c) if !ctrl && !alt => self.type_char(c),
            KeyCode::Enter => self.new_line(),
            KeyCode::Tab => self.tab(),
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => self.delete(),
            KeyCode::Left if ctrl => {
                let p = self.word_left();
                self.move_to(p, shift, false);
            }
            KeyCode::Right if ctrl => {
                let p = self.word_right();
                self.move_to(p, shift, false);
            }
            KeyCode::Left => {
                let p = match self.selection() {
                    Some((a, _)) if !shift => a,
                    _ if self.col > 0 => (self.row, self.col - 1),
                    _ if self.row > 0 => (self.row - 1, self.line_len(self.row - 1)),
                    _ => self.cursor(),
                };
                self.move_to(p, shift, false);
            }
            KeyCode::Right => {
                let p = match self.selection() {
                    Some((_, b)) if !shift => b,
                    _ if self.col < self.line_len(self.row) => (self.row, self.col + 1),
                    _ if self.row + 1 < self.lines.len() => (self.row + 1, 0),
                    _ => self.cursor(),
                };
                self.move_to(p, shift, false);
            }
            KeyCode::Up => self.vertical(-1, shift),
            KeyCode::Down => self.vertical(1, shift),
            KeyCode::PageUp => {
                self.top = self.top.saturating_sub(page as usize);
                self.vertical(-page, shift);
            }
            KeyCode::PageDown => {
                self.top = (self.top + page as usize).min(self.lines.len().saturating_sub(1));
                self.vertical(page, shift);
            }
            KeyCode::Home if ctrl => self.move_to((0, 0), shift, false),
            KeyCode::End if ctrl => {
                let last = self.lines.len() - 1;
                self.move_to((last, self.line_len(last)), shift, false);
            }
            KeyCode::Home => {
                // First to the start of the text, then to column 0 (like most editors).
                let indent = self.lines[self.row].chars().take_while(|c| c.is_whitespace()).count();
                let col = if self.col == indent { 0 } else { indent };
                self.move_to((self.row, col), shift, false);
            }
            KeyCode::End => self.move_to((self.row, self.line_len(self.row)), shift, false),
            _ => {}
        }
        EditorAction::Keep
    }

    fn leave(&mut self) -> EditorAction {
        if self.modified {
            self.ask_quit = Some(0);
            EditorAction::Keep
        } else {
            EditorAction::Close
        }
    }

    fn quit_key(&mut self, focus: usize, key: KeyEvent) -> EditorAction {
        let choice = match key.code {
            KeyCode::Left | KeyCode::BackTab => {
                self.ask_quit = Some((focus + QUIT_BUTTONS.len() - 1) % QUIT_BUTTONS.len());
                return EditorAction::Keep;
            }
            KeyCode::Right | KeyCode::Tab => {
                self.ask_quit = Some((focus + 1) % QUIT_BUTTONS.len());
                return EditorAction::Keep;
            }
            KeyCode::Enter => focus,
            KeyCode::Char('s' | 'S' | 'y' | 'Y') => 0,
            KeyCode::Char('d' | 'D' | 'n' | 'N') => 1,
            KeyCode::Esc | KeyCode::Char('c' | 'C') => 2,
            _ => return EditorAction::Keep,
        };
        self.ask_quit = None;
        match choice {
            0 if self.save() => EditorAction::Close,
            1 => EditorAction::Close,
            _ => EditorAction::Keep,
        }
    }

    fn ask(&mut self, kind: PromptKind) {
        let initial = match kind {
            PromptKind::Search | PromptKind::ReplaceFind => {
                // A selection on one line is what the user wants to find.
                self.selected_text().filter(|t| !t.contains('\n')).or_else(|| self.last_search.clone())
            }
            PromptKind::GotoLine => Some((self.row + 1).to_string()),
            PromptKind::ReplaceWith(_) => None,
        };
        self.prompt = Some(Prompt { kind, input: TextInput::prefilled(initial.as_deref().unwrap_or("")) });
    }

    fn prompt_key(&mut self, mut prompt: Prompt, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                let text = prompt.input.text();
                match prompt.kind {
                    PromptKind::Search => {
                        self.search(&text, true);
                    }
                    PromptKind::ReplaceFind if !text.is_empty() => {
                        self.last_search = Some(text.clone());
                        self.prompt = Some(Prompt { kind: PromptKind::ReplaceWith(text), input: TextInput::default() });
                    }
                    PromptKind::ReplaceFind => {}
                    PromptKind::ReplaceWith(find) => {
                        self.replace_all(&find, &text);
                    }
                    PromptKind::GotoLine => match text.trim().parse::<usize>() {
                        Ok(n) => self.goto_line(n),
                        Err(_) => self.note = Some(format!("Not a line number: {text}")),
                    },
                }
            }
            _ => {
                prompt.input.handle_key(key);
                self.prompt = Some(prompt);
            }
        }
    }

    fn search_again(&mut self, forward: bool) {
        match self.last_search.clone() {
            Some(text) => {
                self.search(&text, forward);
            }
            None => self.ask(PromptKind::Search),
        }
    }
}

/// Characters `from..to` of a line (indexes in characters, clamped).
fn chars(line: &str, from: usize, to: usize) -> String {
    line.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// Columns a character takes at display column `x`.
pub fn char_cols(c: char, x: usize) -> usize {
    if c == '\t' { TAB - x % TAB } else { width(c.encode_utf8(&mut [0; 4])).max(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn with(code: KeyCode, m: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, m)
    }

    fn typed(e: &mut Editor, text: &str) {
        for c in text.chars() {
            e.handle_key(if c == '\n' { key(KeyCode::Enter) } else { key(KeyCode::Char(c)) });
        }
    }

    fn editor(text: &str) -> Editor {
        Editor::from_text(Path::new("/nonexistent/t.txt"), text)
    }

    #[test]
    fn typing_enter_backspace_and_delete() {
        let mut e = editor("");
        typed(&mut e, "  hello\nworld");
        assert_eq!(e.text(), "  hello\n  world", "Enter keeps the indentation");
        e.handle_key(key(KeyCode::Home));
        e.handle_key(key(KeyCode::Home));
        assert_eq!(e.cursor(), (1, 0));
        e.handle_key(key(KeyCode::Backspace));
        assert_eq!(e.text(), "  hello  world", "Backspace at the start joins lines");
        e.handle_key(key(KeyCode::Delete));
        e.handle_key(key(KeyCode::Delete));
        assert_eq!(e.text(), "  helloworld");
        assert!(e.modified);
    }

    #[test]
    fn undo_and_redo_typing_as_one_step() {
        let mut e = editor("a");
        e.handle_key(key(KeyCode::End));
        typed(&mut e, "bcd");
        e.handle_key(key(KeyCode::Enter));
        typed(&mut e, "x");
        e.handle_key(with(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "abcd\n");
        e.handle_key(with(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "abcd");
        e.handle_key(with(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "a");
        assert!(!e.modified, "back to the saved text");
        e.handle_key(with(KeyCode::Char('y'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "abcd");
    }

    #[test]
    fn select_copy_cut_and_paste() {
        let mut e = editor("one two\nthree");
        for _ in 0..3 {
            e.handle_key(with(KeyCode::Right, KeyModifiers::SHIFT));
        }
        assert_eq!(e.selected_text().as_deref(), Some("one"));
        e.handle_key(with(KeyCode::Char('c'), KeyModifiers::CONTROL));
        e.handle_key(with(KeyCode::End, KeyModifiers::CONTROL));
        e.handle_key(with(KeyCode::Char('v'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "one two\nthreeone");
        e.handle_key(with(KeyCode::Down, KeyModifiers::SHIFT)); // nothing below: selects nothing new
        e.handle_key(with(KeyCode::Home, KeyModifiers::CONTROL | KeyModifiers::SHIFT));
        e.handle_key(with(KeyCode::Char('x'), KeyModifiers::CONTROL));
        assert_eq!(e.text(), "");
        assert_eq!(e.clipboard, "one two\nthreeone");
        e.paste("a\r\nb");
        assert_eq!(e.text(), "a\nb", "pasted CRLF becomes lines");
        e.handle_key(with(KeyCode::Char('a'), KeyModifiers::CONTROL));
        typed(&mut e, "z");
        assert_eq!(e.text(), "z", "typing replaces the selection");
    }

    #[test]
    fn up_and_down_keep_the_column_and_tabs_count_as_stops() {
        let mut e = editor("abcdef\nab\n\tx");
        e.handle_key(key(KeyCode::End));
        e.handle_key(key(KeyCode::Down));
        assert_eq!(e.cursor(), (1, 2));
        e.handle_key(key(KeyCode::Down));
        assert_eq!(e.cursor(), (2, 2), "x is at column 4, the end at 5");
        assert_eq!(e.x_of(2, 1), TAB);
        e.handle_key(key(KeyCode::Up));
        e.handle_key(key(KeyCode::Up));
        assert_eq!(e.cursor(), (0, 6));
    }

    #[test]
    fn search_selects_the_match_and_wraps() {
        let mut e = editor("Foo bar\nfoo\nbar FOO");
        assert!(e.search("foo", true));
        assert_eq!(e.selection(), Some(((0, 0), (0, 3))));
        assert!(e.search("foo", true));
        assert_eq!(e.cursor(), (1, 3));
        assert!(e.search("foo", true));
        assert_eq!(e.selection(), Some(((2, 4), (2, 7))));
        assert!(e.search("foo", true));
        assert_eq!(e.selection(), Some(((0, 0), (0, 3))));
        assert!(e.note.is_some(), "says it wrapped");
        assert!(e.search("foo", false));
        assert_eq!(e.selection(), Some(((2, 4), (2, 7))));
        assert!(!e.search("nothing", true));
    }

    #[test]
    fn replace_all_is_one_undo_step() {
        let mut e = editor("a-b-c\n-");
        e.handle_key(key(KeyCode::F(4)));
        typed(&mut e, "-");
        e.handle_key(key(KeyCode::Enter));
        typed(&mut e, "+");
        e.handle_key(key(KeyCode::Enter));
        assert_eq!(e.text(), "a+b+c\n+");
        assert_eq!(e.note.as_deref(), Some("Replaced 3 times"));
        e.undo();
        assert_eq!(e.text(), "a-b-c\n-");
    }

    #[test]
    fn go_to_line() {
        let mut e = editor("1\n2\n3\n4");
        e.handle_key(with(KeyCode::Char('g'), KeyModifiers::CONTROL));
        e.handle_key(key(KeyCode::Char('3')));
        e.handle_key(key(KeyCode::Enter));
        assert_eq!(e.cursor(), (2, 0));
    }

    #[test]
    fn saving_keeps_crlf_bom_and_the_final_newline() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("w.txt");
        fs::write(&p, b"\xEF\xBB\xBFone\r\ntwo\r\n").unwrap();
        let mut e = Editor::open(&p).unwrap();
        assert_eq!(e.lines(), ["one", "two", ""]);
        e.handle_key(key(KeyCode::End));
        typed(&mut e, "!");
        e.handle_key(key(KeyCode::F(2)));
        assert!(!e.modified);
        assert_eq!(fs::read(&p).unwrap(), b"\xEF\xBB\xBFone!\r\ntwo\r\n");
    }

    #[test]
    fn binary_large_and_non_utf8_files_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("b");
        fs::write(&bin, b"MZ\0\0").unwrap();
        assert!(Editor::open(&bin).unwrap_err().contains("binary"));
        let cp = d.path().join("c");
        fs::write(&cp, b"za\xbf\xf3\xb3\xe6").unwrap();
        assert!(Editor::open(&cp).unwrap_err().contains("UTF-8"));
    }

    #[test]
    fn leaving_with_changes_asks_first() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("new.txt");
        let mut e = Editor::new_file(&p);
        assert_eq!(e.handle_key(key(KeyCode::Esc)), EditorAction::Close, "nothing changed");
        typed(&mut e, "hi");
        assert_eq!(e.handle_key(key(KeyCode::F(10))), EditorAction::Keep);
        assert_eq!(e.ask_quit, Some(0));
        assert_eq!(e.handle_key(key(KeyCode::Esc)), EditorAction::Keep, "cancel");
        assert!(e.ask_quit.is_none());
        e.handle_key(key(KeyCode::F(10)));
        assert_eq!(e.handle_key(key(KeyCode::Char('d'))), EditorAction::Close, "don't save");
        assert!(!p.exists());
        e.handle_key(key(KeyCode::F(10)));
        assert_eq!(e.handle_key(key(KeyCode::Enter)), EditorAction::Close, "Save is the default");
        assert_eq!(fs::read_to_string(&p).unwrap(), "hi");
    }
}
