//! A small harness: the whole program on a fake terminal, driven by key presses.
#![allow(dead_code)]

use std::path::Path;
use std::time::{Duration, Instant};

use daycommander::app::App;
use daycommander::settings::{AppSettings, SettingsStore};
use daycommander::ui::buffer_text;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers};
use tempfile::TempDir;

pub struct Ui {
    pub app: App,
    pub term: Terminal<TestBackend>,
    pub config: TempDir,
}

impl Ui {
    pub fn new(left: &Path, right: &Path) -> Ui {
        Ui::with_settings(left, right, AppSettings::default())
    }

    pub fn with_settings(left: &Path, right: &Path, settings: AppSettings) -> Ui {
        let config = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(config.path().join("settings-rs.json"));
        let app = App::new(store, settings, left, right);
        let term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut ui = Ui { app, term, config };
        ui.draw();
        ui
    }

    pub fn draw(&mut self) {
        let app = &mut self.app;
        self.term.draw(|f| app.draw(f)).unwrap();
    }

    pub fn screen(&mut self) -> String {
        self.draw();
        buffer_text(self.term.backend().buffer())
    }

    pub fn key_with(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.app.handle_event(Event::Key(KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }));
        self.app.tick();
        self.draw();
    }

    pub fn key(&mut self, code: KeyCode) {
        self.key_with(code, KeyModifiers::NONE);
    }

    pub fn ctrl(&mut self, c: char) {
        self.key_with(KeyCode::Char(c), KeyModifiers::CONTROL);
    }

    pub fn alt(&mut self, c: char) {
        self.key_with(KeyCode::Char(c), KeyModifiers::ALT);
    }

    pub fn f(&mut self, n: u8) {
        self.key(KeyCode::F(n));
    }

    pub fn shift_f(&mut self, n: u8) {
        self.key_with(KeyCode::F(n), KeyModifiers::SHIFT);
    }

    pub fn alt_f(&mut self, n: u8) {
        self.key_with(KeyCode::F(n), KeyModifiers::ALT);
    }

    pub fn enter(&mut self) {
        self.key(KeyCode::Enter);
    }

    pub fn esc(&mut self) {
        self.key(KeyCode::Esc);
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(KeyCode::Char(c));
        }
    }

    /// Ticks until `done` holds (background jobs, searches) or fails after 10 s.
    pub fn wait_until(&mut self, what: &str, mut done: impl FnMut(&mut Ui) -> bool) {
        let start = Instant::now();
        loop {
            self.app.tick();
            self.draw();
            if done(self) {
                return;
            }
            if start.elapsed() > Duration::from_secs(10) {
                panic!("timed out waiting for {what}; screen:\n{}", self.screen());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn wait_for_text(&mut self, text: &str) {
        let t = text.to_string();
        self.wait_until(text, |ui| ui.screen().contains(&t));
    }

    pub fn wait_idle(&mut self) {
        self.wait_until("the job to finish", |ui| !ui.app.busy());
    }

    pub fn focus(&mut self, name: &str) {
        let p = self.app.active;
        assert!(self.app.panels[p].focus(name), "{name} not in the panel");
        self.draw();
    }

    pub fn current_name(&self) -> String {
        self.app.active_panel().current().map(|e| e.name.clone()).unwrap_or_default()
    }
}
