//! Command history, like mc's: the panel command line (Alt+P / Alt+N / Alt+H) and the
//! Ctrl+O console (Up / Down) share it, and it is kept in a file between sessions.

use std::fs;
use std::path::{Path, PathBuf};

/// How many commands are kept.
pub const LIMIT: usize = 200;

#[derive(Debug, Clone, Default)]
pub struct History {
    items: Vec<String>,
    /// While browsing: the index shown now (`items.len()` = the line being typed).
    pos: Option<usize>,
    /// What was typed before browsing started, given back after the newest entry.
    draft: String,
    file: Option<PathBuf>,
}

impl History {
    pub fn new(items: Vec<String>) -> History {
        let mut h = History { items, ..History::default() };
        h.trim();
        h
    }

    /// Loads the history from `file` (one command per line); a missing file is an empty history.
    pub fn load(file: &Path) -> History {
        let items = fs::read_to_string(file)
            .map(|t| t.lines().map(str::trim_end).filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        History { file: Some(file.to_path_buf()), ..History::new(items) }
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// Adds a command that was run. A repeat moves to the end instead of being stored twice.
    /// Saves the file at once, so a crash does not lose it. Returns a save error, if any.
    pub fn push(&mut self, command: &str) -> Option<String> {
        self.reset();
        let command = command.trim();
        if command.is_empty() {
            return None;
        }
        self.items.retain(|c| c != command);
        self.items.push(command.to_string());
        self.trim();
        self.save().err().map(|e| e.to_string())
    }

    /// Stops browsing (after a command ran or the line was cleared).
    pub fn reset(&mut self) {
        self.pos = None;
        self.draft.clear();
    }

    /// The older entry, starting from the line being typed (`current`).
    pub fn older(&mut self, current: &str) -> Option<String> {
        let pos = match self.pos {
            None => {
                self.draft = current.to_string();
                self.items.len()
            }
            Some(p) => p,
        };
        if pos == 0 {
            return None;
        }
        self.pos = Some(pos - 1);
        Some(self.items[pos - 1].clone())
    }

    /// The newer entry; after the newest one, the line typed before browsing.
    pub fn newer(&mut self) -> Option<String> {
        let pos = self.pos?;
        if pos + 1 < self.items.len() {
            self.pos = Some(pos + 1);
            Some(self.items[pos + 1].clone())
        } else {
            self.pos = None;
            Some(std::mem::take(&mut self.draft))
        }
    }

    fn trim(&mut self) {
        if self.items.len() > LIMIT {
            self.items.drain(..self.items.len() - LIMIT);
        }
    }

    fn save(&self) -> std::io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = self.items.join("\n");
        text.push('\n');
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsing_goes_back_and_returns_to_the_draft() {
        let mut h = History::new(vec!["one".into(), "two".into()]);
        assert_eq!(h.older("typed").as_deref(), Some("two"));
        assert_eq!(h.older("two").as_deref(), Some("one"));
        assert_eq!(h.older("one"), None, "nothing older");
        assert_eq!(h.newer().as_deref(), Some("two"));
        assert_eq!(h.newer().as_deref(), Some("typed"), "back to what was typed");
        assert_eq!(h.newer(), None, "not browsing any more");
    }

    #[test]
    fn repeats_move_to_the_end_and_the_size_is_limited() {
        let mut h = History::new(vec![]);
        h.push("a");
        h.push("b");
        h.push("a");
        h.push("   ");
        assert_eq!(h.items(), ["b", "a"]);
        for i in 0..LIMIT + 10 {
            h.push(&format!("c{i}"));
        }
        assert_eq!(h.items().len(), LIMIT);
        assert_eq!(h.items().last().unwrap(), &format!("c{}", LIMIT + 9));
    }

    #[test]
    fn saved_and_loaded() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("sub").join("history-rs.txt");
        let mut h = History::load(&file);
        assert!(h.items().is_empty());
        h.push("dir");
        h.push("echo hi");
        assert_eq!(History::load(&file).items(), ["dir", "echo hi"]);
    }
}
