//! Running programs: the command line, F4 editor, opening files with their default program.

use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

/// Something the app wants done outside the TUI; the main loop runs it with the screen suspended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum External {
    /// A command from the command line, run in the real console (interactive programs work).
    Run { command: String, cwd: std::path::PathBuf },
    /// F4 on a file.
    Edit { path: std::path::PathBuf, cwd: std::path::PathBuf },
    /// Ctrl+O: hide the panels and give the console back until Ctrl+O again.
    Shell { cwd: std::path::PathBuf },
    /// Enter on a file: open with its associated program, without waiting.
    Open { path: std::path::PathBuf, cwd: std::path::PathBuf },
}

/// The system shell with the command: cmd.exe /d /c or /bin/sh -c.
pub fn shell_command(command: &str, cwd: &Path) -> Command {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into()));
        // raw_arg keeps the command exactly as typed (cmd.exe has its own quoting rules).
        c.arg("/d").arg("/c").raw_arg(command);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(command);
        c
    };
    cmd.current_dir(cwd);
    cmd
}

/// Runs a command in the foreground with the console's own input and output.
pub fn run_in_console(command: &str, cwd: &Path) -> std::io::Result<ExitStatus> {
    shell_command(command, cwd).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status()
}

/// The editor for F4: the configured one, DAYCOMMANDER_EDITOR, EDITOR, or Notepad / vi.
pub fn editor_command(configured: Option<&str>) -> String {
    configured
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("DAYCOMMANDER_EDITOR").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| std::env::var("EDITOR").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| if cfg!(windows) { "notepad.exe".into() } else { "vi".into() })
}

/// Quotes a path for the shell when it has spaces.
pub fn quote(text: &str) -> String {
    if text.contains([' ', '&', '(', ')', ';', '\'']) {
        if cfg!(windows) { format!("\"{text}\"") } else { format!("'{}'", text.replace('\'', "'\\''")) }
    } else {
        text.to_string()
    }
}

/// Runs the editor on `path` and waits for it.
pub fn edit(path: &Path, cwd: &Path, configured: Option<&str>) -> std::io::Result<ExitStatus> {
    let editor = editor_command(configured);
    let line = format!("{} {}", quote_program(&editor), quote(&path.display().to_string()));
    run_in_console(&line, cwd)
}

fn quote_program(editor: &str) -> String {
    // A configured full path with spaces ("C:\Program Files\...\notepad++.exe") needs quotes;
    // "code --wait" style commands with arguments are left alone.
    if Path::new(editor).is_file() { quote(editor) } else { editor.to_string() }
}

/// Opens a file with its default program and does not wait.
pub fn open(path: &Path, cwd: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd.exe");
        c.arg("/d").arg("/c").raw_arg(format!("start \"\" \"{}\"", path.display()));
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(path);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    cmd.current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}
