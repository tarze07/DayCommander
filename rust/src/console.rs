//! The Ctrl+O console: the panels are gone, the real console with the output of earlier
//! commands is back, and a prompt runs commands until Ctrl+O (or `exit`) shows the panels again.
//! This is the key handling only; `main.rs` does the terminal work.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::history::History;
use crate::text_input::TextInput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsoleAction {
    /// Nothing to do but redraw the prompt.
    Keep,
    /// Enter on an empty line: a fresh prompt below, like a shell.
    NewLine,
    /// Run this command in the current directory.
    Run(String),
    /// Built-in `cd`: the new directory, or why not.
    ChangeDir(Result<PathBuf, String>),
    /// Back to the panels.
    Back,
}

pub struct Console {
    pub cwd: PathBuf,
    pub input: TextInput,
}

impl Console {
    pub fn new(cwd: &Path) -> Console {
        Console { cwd: cwd.to_path_buf(), input: TextInput::default() }
    }

    pub fn prompt(&self) -> String {
        format!("{}> ", self.cwd.display())
    }

    pub fn handle_key(&mut self, key: KeyEvent, history: &mut History) -> ConsoleAction {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('o') if ctrl => ConsoleAction::Back,
            KeyCode::Char('c') if ctrl => {
                self.input.clear();
                history.reset();
                ConsoleAction::NewLine
            }
            KeyCode::Esc => {
                self.input.clear();
                history.reset();
                ConsoleAction::Keep
            }
            KeyCode::Up => {
                if let Some(cmd) = history.older(&self.input.text()) {
                    self.input.set(&cmd);
                }
                ConsoleAction::Keep
            }
            KeyCode::Down => {
                if let Some(cmd) = history.newer() {
                    self.input.set(&cmd);
                }
                ConsoleAction::Keep
            }
            KeyCode::Enter => {
                let command = self.input.text().trim().to_string();
                self.input.clear();
                if command.is_empty() {
                    history.reset();
                    return ConsoleAction::NewLine;
                }
                history.push(&command);
                if command == "exit" {
                    return ConsoleAction::Back;
                }
                if let Some(target) = cd_target(&command, &self.cwd) {
                    let result = match target {
                        Ok(dir) if dir.is_dir() => {
                            self.cwd = dir.clone();
                            Ok(dir)
                        }
                        Ok(dir) => Err(format!("cd: no such directory: {}", dir.display())),
                        Err(e) => Err(e),
                    };
                    return ConsoleAction::ChangeDir(result);
                }
                ConsoleAction::Run(command)
            }
            _ => {
                self.input.handle_key(key);
                ConsoleAction::Keep
            }
        }
    }
}

/// For `cd`, `cd dir`, `cd ~` and `cd /d D:\dir` (cmd.exe): the target directory, normalised.
/// `None` when the command is not a `cd`.
pub fn cd_target(command: &str, cwd: &Path) -> Option<Result<PathBuf, String>> {
    // "D:" alone switches drives in cmd.exe; do the same on Windows.
    let bytes = command.as_bytes();
    if cfg!(windows) && bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(Ok(PathBuf::from(format!("{}\\", command.to_uppercase()))));
    }
    let lower = command.to_lowercase();
    if lower != "cd" && !lower.starts_with("cd ") && !lower.starts_with("cd\\") && !lower.starts_with("cd..") {
        return None;
    }
    let mut arg = command[2..].trim();
    if arg.to_lowercase().starts_with("/d ") {
        arg = arg[3..].trim();
    }
    let arg = arg.trim_matches('"');
    let home = crate::platform::home_dir();
    let target = if arg.is_empty() || arg == "~" {
        match home {
            Some(h) => h,
            None => return Some(Err("cd: no home directory".into())),
        }
    } else if let Some(rest) = arg.strip_prefix("~/").or_else(|| arg.strip_prefix("~\\")) {
        match home {
            Some(h) => h.join(rest),
            None => return Some(Err("cd: no home directory".into())),
        }
    } else {
        cwd.join(arg)
    };
    Some(Ok(crate::panel::absolute(&target)))
}

/// Draws the prompt line with the cursor at column `col` of `shown`. The new text goes over the
/// old one and only the rest of the line is cleared, all in one flush: clearing the line first
/// made it flicker with every key.
pub fn draw_line(out: &mut impl std::io::Write, prompt: &str, shown: &str, col: usize) -> std::io::Result<()> {
    use ratatui::crossterm::cursor::{Hide, MoveToColumn, Show};
    use ratatui::crossterm::queue;
    use ratatui::crossterm::terminal::{Clear, ClearType};

    queue!(out, Hide, MoveToColumn(0))?;
    write!(out, "{prompt}{shown}")?;
    let cursor = (crate::format::width(prompt) + col) as u16;
    queue!(out, Clear(ClearType::UntilNewLine), MoveToColumn(cursor), Show)?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn typed(c: &mut Console, h: &mut History, text: &str) {
        for ch in text.chars() {
            c.handle_key(key(KeyCode::Char(ch)), h);
        }
    }

    #[test]
    fn commands_cd_exit_and_ctrl_o() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("sub")).unwrap();
        let mut h = History::default();
        let mut c = Console::new(d.path());
        assert_eq!(c.handle_key(key(KeyCode::Enter), &mut h), ConsoleAction::NewLine);

        typed(&mut c, &mut h, "echo hi");
        assert_eq!(c.handle_key(key(KeyCode::Enter), &mut h), ConsoleAction::Run("echo hi".into()));

        typed(&mut c, &mut h, "cd sub");
        assert_eq!(c.handle_key(key(KeyCode::Enter), &mut h), ConsoleAction::ChangeDir(Ok(d.path().join("sub"))));
        assert_eq!(c.cwd, d.path().join("sub"));
        assert!(c.prompt().ends_with("sub> "));

        typed(&mut c, &mut h, "cd nowhere");
        assert!(matches!(c.handle_key(key(KeyCode::Enter), &mut h), ConsoleAction::ChangeDir(Err(_))));
        assert_eq!(c.cwd, d.path().join("sub"), "a failed cd keeps the directory");

        typed(&mut c, &mut h, "cd ..");
        c.handle_key(key(KeyCode::Enter), &mut h);
        assert_eq!(c.cwd, d.path());

        assert_eq!(h.items(), ["echo hi", "cd sub", "cd nowhere", "cd .."]);
        assert_eq!(c.handle_key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL), &mut h), ConsoleAction::Back);
        typed(&mut c, &mut h, "exit");
        assert_eq!(c.handle_key(key(KeyCode::Enter), &mut h), ConsoleAction::Back);
    }

    #[test]
    fn up_and_down_browse_the_history() {
        let mut h = History::new(vec!["first".into(), "second".into()]);
        let mut c = Console::new(Path::new("."));
        typed(&mut c, &mut h, "dra");
        c.handle_key(key(KeyCode::Up), &mut h);
        assert_eq!(c.input.text(), "second");
        c.handle_key(key(KeyCode::Up), &mut h);
        assert_eq!(c.input.text(), "first");
        c.handle_key(key(KeyCode::Down), &mut h);
        c.handle_key(key(KeyCode::Down), &mut h);
        assert_eq!(c.input.text(), "dra");
    }

    #[test]
    fn cd_forms() {
        let base = std::env::temp_dir().join("base");
        let cwd = base.join("dir");
        assert_eq!(cd_target("ls", &cwd), None);
        assert_eq!(cd_target("cdrom", &cwd), None);
        assert_eq!(cd_target("cd ..", &cwd), Some(Ok(base.clone())));
        assert_eq!(cd_target("cd..", &cwd), Some(Ok(base.clone())));
        assert_eq!(cd_target("cd \"a b\"", &cwd), Some(Ok(cwd.join("a b"))));
        assert_eq!(cd_target("cd /d sub", &cwd), Some(Ok(cwd.join("sub"))));
        if cfg!(windows) {
            assert_eq!(cd_target("d:", &cwd), Some(Ok(PathBuf::from("D:\\"))));
        } else {
            assert_eq!(cd_target("d:", &cwd), None);
        }
    }

    // On Windows crossterm may use console calls instead of escape sequences here.
    #[cfg(unix)]
    #[test]
    fn the_prompt_line_is_drawn_over_the_old_one_without_clearing_it_first() {
        let mut out = Vec::new();
        draw_line(&mut out, "/tmp> ", "ls", 1).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "\x1b[?25l\x1b[1G/tmp> ls\x1b[K\x1b[8G\x1b[?25h");
    }
}
