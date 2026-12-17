use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture};
use ratatui::crossterm::execute;

use daycommander::app::{App, VERSION};
use daycommander::panel::absolute;
use daycommander::settings::SettingsStore;
use daycommander::shell::{self, External};

const USAGE: &str = "Usage: daycommander-rs [LEFT_DIR] [RIGHT_DIR]\n       daycommander-rs --version";

fn main() {
    let mut paths: Vec<PathBuf> = Vec::new();
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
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

    let mut app = App::new(store, settings, &left, &right);
    let mut terminal = start();
    let result = run(&mut terminal, &mut app);
    stop();
    if let Err(e) = result {
        eprintln!("daycommander-rs: {e}");
        std::process::exit(1);
    }
}

fn start() -> DefaultTerminal {
    let terminal = ratatui::init();
    let _ = execute!(io::stdout(), EnableMouseCapture);
    terminal
}

fn stop() {
    let _ = execute!(io::stdout(), DisableMouseCapture);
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
fn run_external(terminal: &mut DefaultTerminal, app: &App, external: External) -> Option<String> {
    if let External::Open { path, cwd } = &external {
        return shell::open(path, cwd).err().map(|e| format!("Cannot open {}:\n{e}", path.display()));
    }
    stop();
    let problem = match &external {
        External::Run { command, cwd } => {
            println!("{}> {command}", cwd.display());
            let result = shell::run_in_console(command, cwd);
            print!("\nPress Enter to return to DayCommander...");
            let _ = io::stdout().flush();
            let mut line = String::new();
            let _ = io::stdin().read_line(&mut line);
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
        External::Open { .. } => None,
    };
    *terminal = start();
    let _ = terminal.clear();
    problem
}
