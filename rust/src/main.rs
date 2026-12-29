use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
};
use ratatui::crossterm::execute;

use daycommander::app::{App, VERSION};
use daycommander::console::{Console, ConsoleAction, draw_line};
use daycommander::format::{take_cols, width};
use daycommander::panel::absolute;
use daycommander::settings::SettingsStore;
use daycommander::shell::{self, External};

const USAGE: &str = "Usage: daycommander-rs [--printwd FILE] [LEFT_DIR] [RIGHT_DIR]\n       daycommander-rs --version\n\n\
--printwd FILE  on exit, write the active panel's directory to FILE (UTF-8, no newline),\n\
                so a wrapper script can cd there: dc.cmd (cmd.exe) or dc.ps1 (PowerShell).";

fn main() {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut printwd: Option<PathBuf> = None;
    // Undocumented, for testing the wrapper scripts: quit at once in this directory.
    let mut exit_in: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--printwd" | "-P") => match args.next() {
                Some(file) => printwd = Some(PathBuf::from(file)),
                None => {
                    eprintln!("daycommander-rs: --printwd needs a file name\n\n{USAGE}");
                    std::process::exit(2);
                }
            },
            Some("--exit-in") => exit_in = args.next().map(PathBuf::from),
            Some("--version" | "-v" | "-V") => {
                println!("DayCommander (Rust) {VERSION}");
                return;
            }
            Some("--help" | "-h" | "/?") => {
                println!("{USAGE}");
                return;
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }

    let mut store = SettingsStore::default_location();
    let settings = store.load();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let remembered =
        |p: &Option<String>| p.as_ref().map(PathBuf::from).filter(|p| settings.remember_directories && p.is_dir());
    let left = match paths.first() {
        Some(p) => absolute(p),
        None => remembered(&settings.left.path).unwrap_or_else(|| cwd.clone()),
    };
    let right = match paths.get(1) {
        Some(p) => absolute(p),
        None => remembered(&settings.right.path).unwrap_or_else(|| left.clone()),
    };

    if let Some(dir) = exit_in {
        let dir = absolute(&dir);
        write_wd(printwd.as_deref(), &dir);
        if printwd.is_none() && settings.shell_follows_panel {
            follow(&dir, &cwd);
        }
        return;
    }

    let mut app = App::new(store, settings, &left, &right);
    app.system_clipboard = true;
    let mut terminal = start();
    let result = run(&mut terminal, &mut app);
    stop();
    if let Err(e) = result {
        eprintln!("daycommander-rs: {e}");
        std::process::exit(1);
    }
    // F10: the shell goes to where the user was: through the wrapper script, or by typing cd.
    let dir = app.active_panel().path().to_path_buf();
    write_wd(printwd.as_deref(), &dir);
    if printwd.is_none() && app.settings.shell_follows_panel {
        follow(&dir, &cwd);
    }
}

/// Types `cd dir` for the shell DayCommander was started from (when it is somewhere else).
fn follow(dir: &std::path::Path, cwd: &std::path::Path) {
    if dir == cwd {
        return;
    }
    if let Err(e) = daycommander::shell_cd::change_parent_dir(dir) {
        let script = if cfg!(windows) { "dc.cmd or dc.ps1" } else { "dc.sh" };
        eprintln!("daycommander-rs: {e}\nTo stay in {} after F10, start DayCommander with {script}.", dir.display());
    }
}

/// `--printwd`: the directory to go to after the program, for the wrapper script.
fn write_wd(file: Option<&std::path::Path>, dir: &std::path::Path) {
    if let Some(file) = file
        && let Err(e) = std::fs::write(file, dir.display().to_string())
    {
        eprintln!("daycommander-rs: cannot write {}: {e}", file.display());
    }
}

fn start() -> DefaultTerminal {
    let terminal = ratatui::init();
    // Pastes arrive whole (Event::Paste), so the editor does not indent every pasted line again.
    let _ = execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    terminal
}

fn stop() {
    let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| app.draw(f))?;
        if event::poll(Duration::from_millis(100))? {
            // Handle everything that is waiting before drawing again (fast typing, pastes).
            loop {
                app.handle_event(event::read()?);
                if app.quit || app.external.is_some() || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        app.tick();
        if let Some(external) = app.external.take() {
            let problem = run_external(terminal, app, external);
            app.after_external(problem);
        }
    }
    Ok(())
}

/// Runs a program in the real console, with the panels out of the way, like mc does.
fn run_external(terminal: &mut DefaultTerminal, app: &mut App, external: External) -> Option<String> {
    if let External::Open { path, cwd } = &external {
        return shell::open(path, cwd).err().map(|e| format!("Cannot open {}:\n{e}", path.display()));
    }
    stop();
    let problem = match &external {
        External::Run { command, cwd } => {
            // Like mc: the command runs in the console and the panels come straight back;
            // Ctrl+O shows its output.
            println!("{}> {command}", cwd.display());
            let result = shell::run_in_console(command, cwd);
            let _ = io::stdout().flush();
            result.err().map(|e| format!("Cannot run the command:\n{e}"))
        }
        External::Edit { path, cwd } => match shell::edit(path, cwd, app.settings.editor.as_deref()) {
            Ok(status) if status.success() => None,
            Ok(status) => Some(format!("The editor ended with {status}.")),
            Err(e) => Some(format!(
                "Cannot start the editor \"{}\":\n{e}",
                shell::editor_command(app.settings.editor.as_deref())
            )),
        },
        External::Shell { cwd } => {
            let cwd = console(app, cwd).unwrap_or_else(|_| cwd.clone());
            *terminal = start();
            let _ = terminal.clear();
            app.after_shell(&cwd);
            return None;
        }
        External::Open { .. } => None,
    };
    *terminal = start();
    let _ = terminal.clear();
    problem
}

/// Ctrl+O: the console with the output of earlier commands and a prompt, until Ctrl+O or
/// `exit`. Returns the directory the user ended in (the panel follows it).
fn console(app: &mut App, start_dir: &std::path::Path) -> io::Result<std::path::PathBuf> {
    use ratatui::crossterm::cursor::{MoveToColumn, position};
    use ratatui::crossterm::event::{Event, KeyEventKind};
    use ratatui::crossterm::terminal::{Clear, ClearType, disable_raw_mode, enable_raw_mode, size};

    static HINT_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let mut out = io::stdout();
    if !HINT_SHOWN.swap(true, std::sync::atomic::Ordering::Relaxed) {
        print!("\r\n[DayCommander] Panels hidden. Ctrl+O (or exit) brings them back; Up/Down: history.\r\n");
    }
    let mut con = Console::new(start_dir);
    enable_raw_mode()?;
    let result = (|| -> io::Result<()> {
        // What the prompt line shows now; None when it has to be drawn again.
        let mut drawn: Option<(String, String, usize)> = None;
        loop {
            // The prompt line: "dir> command", scrolled sideways when it does not fit.
            let cols = size().map(|(c, _)| c as usize).unwrap_or(80).max(20);
            let mut prompt = con.prompt();
            if width(&prompt) > cols / 2 {
                let tail: String = prompt.chars().rev().collect();
                prompt = format!("...{}", take_cols(&tail, cols / 2 - 3).chars().rev().collect::<String>());
            }
            let (shown, col) = con.input.view(cols - width(&prompt) - 1);
            // Key releases (Windows) and mouse events change nothing, so they draw nothing.
            let line = (prompt, shown, col);
            if drawn.as_ref() != Some(&line) {
                draw_line(&mut out, &line.0, &line.1, line.2)?;
                drawn = Some(line);
            }

            let key = match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => key,
                Event::Resize(..) => {
                    drawn = None;
                    continue;
                }
                _ => continue,
            };
            let action = con.handle_key(key, &mut app.history);
            if !matches!(action, ConsoleAction::Keep) {
                drawn = None;
            }
            match action {
                ConsoleAction::Keep => {}
                ConsoleAction::NewLine => print!("\r\n"),
                ConsoleAction::ChangeDir(Ok(_)) => print!("\r\n"),
                ConsoleAction::ChangeDir(Err(e)) => print!("\r\n{e}\r\n"),
                ConsoleAction::Run(command) => {
                    print!("\r\n");
                    out.flush()?;
                    disable_raw_mode()?;
                    if let Err(e) = shell::run_in_console(&command, &con.cwd) {
                        println!("Cannot run the command: {e}");
                    }
                    out.flush()?;
                    enable_raw_mode()?;
                    // Start the next prompt on a line of its own.
                    if position().map(|(x, _)| x > 0).unwrap_or(false) {
                        print!("\r\n");
                    }
                }
                ConsoleAction::Back => {
                    // Leave no stale prompt behind; the next Ctrl+O draws it again here.
                    execute!(out, MoveToColumn(0), Clear(ClearType::CurrentLine))?;
                    return Ok(());
                }
            }
        }
    })();
    disable_raw_mode()?;
    result.map(|()| con.cwd)
}
