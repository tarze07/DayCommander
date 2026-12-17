//! A one-line text field for dialogs and the command line.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::format::width;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    chars: Vec<char>,
    cursor: usize,
    /// Fresh prefilled text: the first typed character replaces it (like a selected field).
    fresh: bool,
}

impl TextInput {
    pub fn new(text: &str) -> TextInput {
        let chars: Vec<char> = text.chars().collect();
        TextInput { cursor: chars.len(), chars, fresh: false }
    }

    /// Prefilled text that typing replaces; arrows keep it for editing.
    pub fn prefilled(text: &str) -> TextInput {
        TextInput { fresh: !text.is_empty(), ..TextInput::new(text) }
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn is_fresh(&self) -> bool {
        self.fresh
    }

    pub fn set(&mut self, text: &str) {
        *self = TextInput::new(text);
    }

    pub fn clear(&mut self) {
        self.set("");
    }

    pub fn insert_str(&mut self, text: &str) {
        for c in text.chars() {
            self.insert(c);
        }
    }

    pub fn insert(&mut self, c: char) {
        if self.fresh {
            self.chars.clear();
            self.cursor = 0;
            self.fresh = false;
        }
        self.chars.insert(self.cursor, c);
        self.cursor += 1;
    }

    /// Deletes the character before the cursor. Returns false when there was nothing to delete.
    pub fn backspace(&mut self) -> bool {
        self.fresh = false;
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        true
    }

    /// Handles editing keys; returns true if the key was used.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => self.insert(c),
            KeyCode::Char('a') if ctrl => self.home(),
            KeyCode::Char('e') if ctrl => self.end(),
            KeyCode::Char('k') if ctrl => {
                self.fresh = false;
                self.chars.truncate(self.cursor);
            }
            KeyCode::Char('u') if ctrl => {
                self.fresh = false;
                self.chars.drain(..self.cursor);
                self.cursor = 0;
            }
            KeyCode::Backspace => {
                self.backspace();
            }
            KeyCode::Delete => {
                self.fresh = false;
                if self.cursor < self.chars.len() {
                    self.chars.remove(self.cursor);
                }
            }
            KeyCode::Left => {
                self.fresh = false;
                self.cursor = self.cursor.saturating_sub(1);
            }
            KeyCode::Right => {
                self.fresh = false;
                self.cursor = (self.cursor + 1).min(self.chars.len());
            }
            KeyCode::Home => self.home(),
            KeyCode::End => self.end(),
            _ => return false,
        }
        true
    }

    fn home(&mut self) {
        self.fresh = false;
        self.cursor = 0;
    }

    fn end(&mut self) {
        self.fresh = false;
        self.cursor = self.chars.len();
    }

    /// The visible part for a field `cols` wide and the cursor column inside it.
    pub fn view(&self, cols: usize) -> (String, usize) {
        if cols == 0 {
            return (String::new(), 0);
        }
        let before: String = self.chars[..self.cursor].iter().collect();
        let mut start = 0;
        // Scroll so the cursor stays inside the field.
        while width(&self.chars[start..self.cursor].iter().collect::<String>()) >= cols && start < self.cursor {
            start += 1;
        }
        let visible: String = self.chars[start..].iter().collect();
        let shown = crate::format::take_cols(&visible, cols);
        let cursor_col = width(&before) - width(&self.chars[..start].iter().collect::<String>());
        (shown, cursor_col)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn prefilled_text_is_replaced_by_typing_but_kept_by_arrows() {
        let mut t = TextInput::prefilled("/tmp/x");
        t.handle_key(key(KeyCode::Char('a')));
        assert_eq!(t.text(), "a");

        let mut t = TextInput::prefilled("/tmp/x");
        t.handle_key(key(KeyCode::End));
        t.handle_key(key(KeyCode::Char('y')));
        assert_eq!(t.text(), "/tmp/xy");
    }

    #[test]
    fn editing_keys() {
        let mut t = TextInput::new("hello");
        t.handle_key(key(KeyCode::Left));
        t.handle_key(key(KeyCode::Backspace));
        assert_eq!(t.text(), "helo");
        t.handle_key(key(KeyCode::Home));
        t.handle_key(key(KeyCode::Delete));
        assert_eq!(t.text(), "elo");
    }

    #[test]
    fn view_scrolls_to_the_cursor() {
        let t = TextInput::new("abcdefghij");
        let (shown, col) = t.view(5);
        assert_eq!(col, 4);
        assert!(shown.starts_with("ghij"));
    }
}
