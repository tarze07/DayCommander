//! F3: text and hex viewer.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::highlight::{self, Lang, Span, State};
use crate::text_input::TextInput;

/// Larger files are shown without colours.
const MAX_HIGHLIGHT_BYTES: usize = 16 * 1024 * 1024;

/// Files larger than this are shown only up to this size.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewer {
    pub title: String,
    bytes: Vec<u8>,
    lines: Vec<String>,
    pub hex: bool,
    pub top: usize,
    pub left: usize,
    pub truncated: bool,
    /// Rows on screen, set while drawing (for PgUp/PgDn).
    pub page: usize,
    /// Columns on screen, set while drawing (to scroll a match into view).
    pub cols: usize,
    /// F7: the search text being typed.
    pub prompt: Option<TextInput>,
    /// The last search, for `n` / Shift+F7 and `N`.
    pub last_search: Option<String>,
    /// The match shown now: in text mode (line, first char, chars); in hex mode (byte offset, 0, bytes).
    pub found: Option<(usize, usize, usize)>,
    /// A note for the status line ("Not found", "Search wrapped").
    pub note: Option<String>,
    /// The language for syntax colours, from the file name.
    pub lang: Option<&'static Lang>,
    /// Markdown: the source lines, kept while `lines` holds the formatted view.
    raw: Option<Vec<String>>,
    /// Markdown shown formatted (F8 switches to the source and back).
    pub formatted: bool,
    /// Colours of the formatted Markdown lines.
    spans: Vec<Vec<Span>>,
    /// The state each line starts in, worked out as far as the screen has been.
    states: Vec<State>,
}

pub enum ViewerAction {
    Keep,
    Close,
}

impl Viewer {
    pub fn from_file(path: &Path, line: usize) -> std::io::Result<Viewer> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        let mut bytes = Vec::with_capacity(len.min(MAX_BYTES) as usize);
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        let mut v = Viewer::from_bytes(&path.display().to_string(), bytes).with_lang(highlight::detect(path));
        v.truncated = len > MAX_BYTES;
        // A search hit names a line of the source, so show Markdown as it is then.
        if line > 1 && v.is_markdown() {
            v.set_formatted(false);
        }
        v.top = line.saturating_sub(1).min(v.lines.len().saturating_sub(1));
        Ok(v)
    }

    pub fn from_text(title: &str, text: &str) -> Viewer {
        Viewer::from_bytes(title, text.as_bytes().to_vec())
    }

    fn from_bytes(title: &str, bytes: Vec<u8>) -> Viewer {
        let binary = bytes.iter().take(8192).filter(|&&b| b == 0).count() > 0;
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<String> = text.split('\n').map(|l| l.trim_end_matches('\r').replace('\t', "    ")).collect();
        Viewer {
            title: title.to_string(),
            bytes,
            lines,
            hex: binary,
            top: 0,
            left: 0,
            truncated: false,
            page: 20,
            cols: 80,
            prompt: None,
            last_search: None,
            found: None,
            note: None,
            lang: None,
            raw: None,
            formatted: false,
            spans: Vec::new(),
            states: vec![State::Normal],
        }
    }

    /// Colours by language; Markdown starts formatted (tables framed, code blocks marked).
    pub fn with_lang(mut self, lang: Option<&'static Lang>) -> Viewer {
        self.lang = lang.filter(|_| self.bytes.len() <= MAX_HIGHLIGHT_BYTES);
        if self.lang.is_some_and(|l| l.mode == highlight::Mode::Markdown) && !self.hex {
            self.raw = Some(self.lines.clone());
            self.set_formatted(true);
        }
        self
    }

    pub fn is_markdown(&self) -> bool {
        self.raw.is_some()
    }

    fn set_formatted(&mut self, on: bool) {
        let Some(raw) = &self.raw else { return };
        self.formatted = on;
        if on {
            let r = crate::markdown::render(raw);
            self.lines = r.lines;
            self.spans = r.spans;
        } else {
            self.lines = raw.clone();
            self.spans.clear();
        }
        self.states = vec![State::Normal];
        self.top = 0;
        self.left = 0;
        self.found = None;
    }

    /// The colours of text line `row` (none in hex mode or for plain text).
    pub fn line_spans(&mut self, row: usize) -> Vec<Span> {
        if self.hex || row >= self.lines.len() {
            return Vec::new();
        }
        if self.formatted {
            return self.spans.get(row).cloned().unwrap_or_default();
        }
        let Some(lang) = self.lang else { return Vec::new() };
        // Carry the state down from the last line worked out.
        while self.states.len() <= row {
            let k = self.states.len() - 1;
            let (_, next) = highlight::line(lang, &self.lines[k], self.states[k]);
            self.states.push(next);
        }
        highlight::line(lang, &self.lines[row], self.states[row]).0
    }

    pub fn line_count(&self) -> usize {
        if self.hex { self.bytes.len().div_ceil(16).max(1) } else { self.lines.len() }
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// One hex row: offset, 16 bytes, text.
    pub fn hex_row(&self, row: usize) -> String {
        let start = row * 16;
        let chunk = &self.bytes[start.min(self.bytes.len())..(start + 16).min(self.bytes.len())];
        let mut hex = String::new();
        for (i, b) in chunk.iter().enumerate() {
            if i == 8 {
                hex.push(' ');
            }
            hex.push_str(&format!("{b:02X} "));
        }
        let text: String = chunk.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
        format!("{start:08X}  {hex:<49} {text}")
    }

    /// Mouse wheel: three lines at a time.
    pub fn scroll(&mut self, delta: isize) {
        let max_top = self.line_count().saturating_sub(self.page.max(1));
        self.top = self.top.saturating_add_signed(delta).min(max_top);
    }

    /// Searches for `text` (ignoring case) from the match shown now, or from the top of the
    /// screen, forwards or backwards; wraps around the end. Returns false when it is nowhere.
    pub fn search(&mut self, text: &str, forward: bool) -> bool {
        self.last_search = Some(text.to_string());
        self.note = None;
        if text.is_empty() {
            return false;
        }
        let hit = if self.hex { self.search_bytes(text, forward) } else { self.search_lines(text, forward) };
        match hit {
            Some((found, wrapped)) => {
                self.found = Some(found);
                if wrapped {
                    self.note = Some(
                        if forward { "Search continued from the top" } else { "Search continued from the end" }.into(),
                    );
                }
                self.show_found();
                true
            }
            None => {
                self.found = None;
                self.note = Some(format!("Not found: {text}"));
                false
            }
        }
    }

    fn search_lines(&self, text: &str, forward: bool) -> Option<((usize, usize, usize), bool)> {
        let needle: Vec<char> = text.to_lowercase().chars().collect();
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        // Start just after (or before) the match shown, else at the top line of the screen.
        let (start_line, start_char) = match self.found {
            Some((line, first, _)) => (line.min(n - 1), if forward { first + 1 } else { first }),
            None => (self.top.min(n - 1), if forward { 0 } else { usize::MAX }),
        };
        // Match starts in `line` within [from, to).
        let starts = |line: usize, from: usize, to: usize| -> Vec<usize> {
            let hay: Vec<char> = self.lines[line].to_lowercase().chars().collect();
            if hay.len() < needle.len() {
                return Vec::new();
            }
            (from..(hay.len() - needle.len() + 1).min(to)).filter(|&i| hay[i..i + needle.len()] == needle[..]).collect()
        };
        let pick = |v: Vec<usize>| if forward { v.first().copied() } else { v.last().copied() };
        for step in 0..=n {
            let wrapped = if forward { start_line + step >= n } else { step > start_line };
            let line = if forward { (start_line + step) % n } else { (start_line + n - step % n) % n };
            let (from, to) = if step == 0 {
                if forward { (start_char, usize::MAX) } else { (0, start_char) }
            } else if step == n {
                // Back on the starting line after going all the way round.
                if forward { (0, start_char) } else { (start_char, usize::MAX) }
            } else {
                (0, usize::MAX)
            };
            if let Some(i) = pick(starts(line, from, to)) {
                return Some(((line, i, needle.len()), wrapped || step == n));
            }
        }
        None
    }

    fn search_bytes(&self, text: &str, forward: bool) -> Option<((usize, usize, usize), bool)> {
        let needle: Vec<u8> = text.bytes().map(|b| b.to_ascii_lowercase()).collect();
        let hay: Vec<u8> = self.bytes.iter().map(|b| b.to_ascii_lowercase()).collect();
        if hay.len() < needle.len() {
            return None;
        }
        let starts: Vec<usize> =
            (0..=hay.len() - needle.len()).filter(|&i| hay[i..i + needle.len()] == needle[..]).collect();
        let from = match self.found {
            Some((offset, _, _)) => offset,
            None => self.top * 16,
        };
        let hit = if forward {
            let after = |i: &&usize| if self.found.is_some() { **i > from } else { **i >= from };
            starts.iter().find(after).map(|&i| (i, false)).or_else(|| starts.first().map(|&i| (i, true)))
        } else {
            starts.iter().rev().find(|&&i| i < from).map(|&i| (i, false)).or_else(|| starts.last().map(|&i| (i, true)))
        };
        hit.map(|(i, wrapped)| ((i, 0, needle.len()), wrapped))
    }

    /// Scrolls so the match is on screen, a few lines from the top.
    fn show_found(&mut self) {
        let Some((at, first, len)) = self.found else { return };
        let row = if self.hex { at / 16 } else { at };
        let page = self.page.max(1);
        if row < self.top || row >= self.top + page {
            self.top = row.saturating_sub(page / 3);
        }
        let max_top = self.line_count().saturating_sub(page);
        self.top = self.top.min(max_top);
        if !self.hex {
            let cols = self.cols.max(10);
            if first < self.left || first + len > self.left + cols {
                self.left = first.saturating_sub(cols / 4);
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> ViewerAction {
        if let Some(mut input) = self.prompt.take() {
            match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    let text = input.text();
                    self.found = None;
                    self.search(&text, true);
                }
                _ => {
                    input.handle_key(key);
                    self.prompt = Some(input);
                }
            }
            return ViewerAction::Keep;
        }
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        self.note = None;
        let max_top = self.line_count().saturating_sub(self.page.max(1));
        match key.code {
            KeyCode::F(7) if shift => self.search_again(true),
            KeyCode::F(17) | KeyCode::Char('n') => self.search_again(true),
            KeyCode::Char('N') => self.search_again(false),
            KeyCode::F(7) | KeyCode::Char('/') => {
                self.prompt = Some(TextInput::prefilled(self.last_search.as_deref().unwrap_or("")));
            }
            KeyCode::Esc | KeyCode::F(3) | KeyCode::F(10) | KeyCode::Char('q') => return ViewerAction::Close,
            KeyCode::F(4) => {
                self.hex = !self.hex;
                self.top = 0;
                self.left = 0;
                self.found = None;
            }
            // Markdown: formatted view or the source.
            KeyCode::F(8) if self.is_markdown() && !self.hex => self.set_formatted(!self.formatted),
            KeyCode::Down | KeyCode::Enter => self.top = (self.top + 1).min(max_top),
            KeyCode::Up => self.top = self.top.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char(' ') => self.top = (self.top + self.page).min(max_top),
            KeyCode::PageUp | KeyCode::Backspace | KeyCode::Char('b') => self.top = self.top.saturating_sub(self.page),
            KeyCode::Home => {
                self.top = 0;
                self.left = 0;
            }
            KeyCode::End => self.top = max_top,
            KeyCode::Right => self.left += 8,
            KeyCode::Left => self.left = self.left.saturating_sub(8),
            _ => {}
        }
        ViewerAction::Keep
    }

    fn search_again(&mut self, forward: bool) {
        match self.last_search.clone() {
            Some(text) => {
                self.search(&text, forward);
            }
            None => self.prompt = Some(TextInput::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewer(text: &str) -> Viewer {
        let mut v = Viewer::from_text("t", text);
        v.page = 3;
        v.cols = 20;
        v
    }

    #[test]
    fn search_goes_forward_backward_and_wraps() {
        let mut v = viewer("alpha\nbeta Alpha alpha\ngamma\nlast alpha");
        assert!(v.search("ALPHA", true));
        assert_eq!(v.found, Some((0, 0, 5)));
        assert!(v.search("alpha", true));
        assert_eq!(v.found, Some((1, 5, 5)), "ignores case");
        assert!(v.search("alpha", true));
        assert_eq!(v.found, Some((1, 11, 5)), "the next one on the same line");
        assert!(v.search("alpha", true));
        assert_eq!(v.found, Some((3, 5, 5)));
        assert_eq!(v.top, 1, "scrolled so the match shows");
        assert!(v.search("alpha", true));
        assert_eq!(v.found, Some((0, 0, 5)));
        assert!(v.note.as_deref().unwrap().contains("from the top"));
        assert!(v.search("alpha", false));
        assert_eq!(v.found, Some((3, 5, 5)), "backwards wraps to the end");
        assert!(v.search("alpha", false));
        assert_eq!(v.found, Some((1, 11, 5)));
    }

    #[test]
    fn a_missing_text_says_so_and_a_long_line_scrolls_sideways() {
        let mut v = viewer(&format!("{}needle", "x".repeat(100)));
        assert!(!v.search("nothing", true));
        assert_eq!(v.note.as_deref(), Some("Not found: nothing"));
        assert!(v.search("needle", true));
        assert!(v.left > 0 && v.left <= 100 && 100 + 6 <= v.left + v.cols);
    }

    #[test]
    fn the_prompt_and_n_repeat_the_search() {
        let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
        let mut v = viewer("one\ntwo\none");
        v.handle_key(key(KeyCode::F(7)));
        for c in "one".chars() {
            v.handle_key(key(KeyCode::Char(c)));
        }
        assert!(v.found.is_none());
        v.handle_key(key(KeyCode::Enter));
        assert_eq!(v.found, Some((0, 0, 3)));
        v.handle_key(key(KeyCode::Char('n')));
        assert_eq!(v.found, Some((2, 0, 3)));
        v.handle_key(KeyEvent::new(KeyCode::F(7), KeyModifiers::SHIFT));
        assert_eq!(v.found, Some((0, 0, 3)));
        v.handle_key(key(KeyCode::Char('N')));
        assert_eq!(v.found, Some((2, 0, 3)));
        assert!(matches!(v.handle_key(key(KeyCode::Esc)), ViewerAction::Close));
    }

    #[test]
    fn hex_mode_searches_the_bytes() {
        let mut v = Viewer::from_text("t", &format!("{}\0MARK{}MARK", "a".repeat(40), "b".repeat(30)));
        v.page = 2;
        assert!(v.hex);
        assert!(v.search("mark", true));
        assert_eq!(v.found, Some((41, 0, 4)));
        assert!(v.search("mark", true));
        assert_eq!(v.found, Some((75, 0, 4)));
        assert_eq!(v.top, 3, "the last screenful");
    }
}
