//! Settings saved in settings-rs.json next to the C# version's settings.json (skins are shared).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::panel::{PanelState, SortMode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PanelSettings {
    pub path: Option<String>,
    pub sort_mode: SortMode,
    pub sort_descending: bool,
    pub show_hidden: bool,
}

impl Default for PanelSettings {
    fn default() -> Self {
        PanelSettings { path: None, sort_mode: SortMode::Name, sort_descending: false, show_hidden: true }
    }
}

impl PanelSettings {
    pub fn capture(&mut self, panel: &PanelState) {
        self.path = Some(panel.path().display().to_string());
        self.sort_mode = panel.sort;
        self.sort_descending = panel.descending;
        self.show_hidden = panel.show_hidden;
    }

    pub fn apply(&self, panel: &mut PanelState) {
        panel.sort = self.sort_mode;
        panel.descending = self.sort_descending;
        panel.show_hidden = self.show_hidden;
        panel.refresh(None);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub auto_save_setup: bool,
    pub remember_directories: bool,
    pub confirm_delete: bool,
    pub confirm_overwrite: bool,
    pub confirm_quit: bool,
    /// F4 opens the built-in editor; off: the external program below.
    pub internal_editor: bool,
    /// F10: the shell DayCommander was started from goes to the active panel's directory.
    pub shell_follows_panel: bool,
    /// External program for F4; empty means $EDITOR or Notepad.
    pub editor: Option<String>,
    pub skin: String,
    pub left: PanelSettings,
    pub right: PanelSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            auto_save_setup: true,
            remember_directories: true,
            confirm_delete: true,
            confirm_overwrite: true,
            confirm_quit: true,
            internal_editor: true,
            shell_follows_panel: true,
            editor: None,
            skin: "classic".into(),
            left: PanelSettings::default(),
            right: PanelSettings::default(),
        }
    }
}

/// Loads and saves [`AppSettings`]. A missing or broken file never stops the program.
#[derive(Debug, Clone)]
pub struct SettingsStore {
    pub file: PathBuf,
    /// Why the last load fell back to defaults (shown once at start).
    pub load_error: Option<String>,
}

impl SettingsStore {
    pub fn new(file: impl Into<PathBuf>) -> SettingsStore {
        SettingsStore { file: file.into(), load_error: None }
    }

    pub fn default_location() -> SettingsStore {
        SettingsStore::new(crate::platform::config_dir().join("settings-rs.json"))
    }

    /// The command history (one command per line), next to the settings file.
    pub fn history_file(&self) -> PathBuf {
        self.file.parent().unwrap_or(Path::new(".")).join("history-rs.txt")
    }

    /// The user's own skins (*.json); the same directory as the C# version uses.
    pub fn skins_dir(&self) -> PathBuf {
        self.file.parent().unwrap_or(Path::new(".")).join("skins")
    }

    pub fn load(&mut self) -> AppSettings {
        self.load_error = None;
        let text = match fs::read_to_string(&self.file) {
            Ok(t) => t,
            Err(_) => return AppSettings::default(),
        };
        match serde_json::from_str::<AppSettings>(&crate::skin::strip_json_comments(&text)) {
            Ok(s) => s,
            Err(e) => {
                let backup = self.file.with_extension("json.bak");
                let _ = fs::copy(&self.file, &backup);
                self.load_error = Some(format!(
                    "{} is damaged ({e}).\nA copy was kept as {}.",
                    self.file.display(),
                    backup.display()
                ));
                AppSettings::default()
            }
        }
    }

    /// Writes atomically through a temporary file.
    pub fn save(&self, settings: &AppSettings) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
        let temp = self.file.with_extension("json.tmp");
        fs::write(&temp, json)?;
        fs::rename(&temp, &self.file)
    }
}
