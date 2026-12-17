//! F3: text and hex viewer.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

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
        let mut v = Viewer::from_bytes(&path.display().to_string(), bytes);
        v.truncated = len > MAX_BYTES;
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
        Viewer { title: title.to_string(), bytes, lines, hex: binary, top: 0, left: 0, truncated: false, page: 20 }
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

    pub fn handle_key(&mut self, key: KeyEvent) -> ViewerAction {
        let max_top = self.line_count().saturating_sub(self.page.max(1));
        match key.code {
            KeyCode::Esc | KeyCode::F(3) | KeyCode::F(10) | KeyCode::Char('q') => return ViewerAction::Close,
            KeyCode::F(4) => {
                self.hex = !self.hex;
                self.top = 0;
                self.left = 0;
            }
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
}
