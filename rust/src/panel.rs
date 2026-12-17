//! State of one file panel: directory, listing, sorting, cursor and selection. No drawing here.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entry::FileEntry;
use crate::format::wildcard;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SortMode {
    #[default]
    Name,
    Extension,
    Size,
    Time,
    Unsorted,
}

impl SortMode {
    pub const ALL: [SortMode; 5] =
        [SortMode::Name, SortMode::Extension, SortMode::Size, SortMode::Time, SortMode::Unsorted];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::Name => "Name",
            SortMode::Extension => "Extension",
            SortMode::Size => "Size",
            SortMode::Time => "Modify time",
            SortMode::Unsorted => "Unsorted",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PanelState {
    path: PathBuf,
    entries: Vec<FileEntry>,
    cursor: usize,
    /// First visible row; kept by the view.
    pub top: usize,
    pub sort: SortMode,
    pub descending: bool,
    pub show_hidden: bool,
    /// Wildcard filter for files ("*.txt"); directories are always shown.
    pub filter: Option<String>,
    selected: HashSet<String>,
    dir_sizes: HashMap<String, u64>,
    pub last_error: Option<String>,
}

impl PanelState {
    /// A panel on `path`; falls back to the nearest existing parent.
    pub fn new(path: &Path) -> PanelState {
        let start = absolute(path);
        let start = start.ancestors().find(|p| p.is_dir()).map(Path::to_path_buf).unwrap_or(start);
        let mut panel = PanelState {
            path: start,
            entries: Vec::new(),
            cursor: 0,
            top: 0,
            sort: SortMode::Name,
            descending: false,
            show_hidden: true,
            filter: None,
            selected: HashSet::new(),
            dir_sizes: HashMap::new(),
            last_error: None,
        };
        panel.refresh(None);
        panel
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn current(&self) -> Option<&FileEntry> {
        self.entries.get(self.cursor)
    }

    pub fn is_selected(&self, entry: &FileEntry) -> bool {
        !entry.is_parent && self.selected.contains(&entry.name)
    }

    pub fn dir_size(&self, entry: &FileEntry) -> Option<u64> {
        self.dir_sizes.get(&entry.name).copied()
    }

    pub fn set_dir_size(&mut self, name: &str, size: u64) {
        self.dir_sizes.insert(name.to_string(), size);
    }

    /// Re-reads the directory, keeping the cursor on `keep` (or the current name) and the selection.
    pub fn refresh(&mut self, keep: Option<&str>) {
        let keep = keep.map(str::to_string).or_else(|| self.current().map(|e| e.name.clone()));
        let old_cursor = self.cursor;

        let mut entries = Vec::new();
        match fs::read_dir(&self.path) {
            Ok(read) => {
                self.last_error = None;
                for item in read.flatten() {
                    if let Ok(entry) = FileEntry::from_path(&item.path()) {
                        entries.push(entry);
                    }
                }
            }
            Err(e) => self.last_error = Some(format!("{}: {e}", self.path.display())),
        }

        let mask = self.filter.as_deref().map(wildcard);
        entries.retain(|e| {
            (self.show_hidden || !e.hidden) && (e.is_dir || mask.as_ref().is_none_or(|m| m.is_match(&e.name)))
        });
        self.sort_entries(&mut entries);

        if let Some(parent) = self.path.parent() {
            entries.insert(0, FileEntry::parent_link(parent));
        }

        let names: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        self.selected.retain(|n| names.contains(n.as_str()));
        self.dir_sizes.retain(|n, _| names.contains(n.as_str()));
        self.entries = entries;

        self.cursor = keep
            .and_then(|name| self.entries.iter().position(|e| e.name == name))
            .unwrap_or_else(|| old_cursor.min(self.entries.len().saturating_sub(1)));
    }

    fn sort_entries(&self, entries: &mut [FileEntry]) {
        if self.sort == SortMode::Unsorted {
            entries.sort_by_key(|e| !e.is_dir);
            return;
        }

        let by_name = |a: &FileEntry, b: &FileEntry| {
            a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name))
        };
        let sizes = &self.dir_sizes;
        let size_of = |e: &FileEntry| if e.is_dir { sizes.get(&e.name).copied().unwrap_or(0) } else { e.size };
        let mode = self.sort;
        let descending = self.descending;
        entries.sort_by(|a, b| {
            // Directories always come first, in either direction.
            if a.is_dir != b.is_dir {
                return if a.is_dir { Ordering::Less } else { Ordering::Greater };
            }
            let order = match mode {
                SortMode::Name | SortMode::Unsorted => by_name(a, b),
                SortMode::Extension => a.extension().cmp(&b.extension()).then_with(|| by_name(a, b)),
                SortMode::Size => size_of(b).cmp(&size_of(a)).then_with(|| by_name(a, b)),
                SortMode::Time => b.modified.cmp(&a.modified).then_with(|| by_name(a, b)),
            };
            if descending { order.reverse() } else { order }
        });
    }

    /// Goes to `path`. On going up, the cursor lands on the directory we came from.
    pub fn change_dir(&mut self, path: &Path) -> Result<(), String> {
        let target = absolute(path);
        if let Err(e) = fs::read_dir(&target) {
            let message = format!("Cannot open {}: {e}", target.display());
            self.last_error = Some(message.clone());
            return Err(message);
        }

        let came_from = self
            .path
            .strip_prefix(&target)
            .ok()
            .and_then(|rest| rest.components().next())
            .map(|c| c.as_os_str().to_string_lossy().into_owned());

        self.path = target;
        self.selected.clear();
        self.dir_sizes.clear();
        self.filter = None;
        self.cursor = 0;
        self.top = 0;
        self.refresh(came_from.as_deref());
        if came_from.is_none() {
            self.cursor = 0;
        }
        Ok(())
    }

    /// Enter on the cursor: changes into a directory, or returns the file to open.
    pub fn enter_current(&mut self) -> Result<Option<FileEntry>, String> {
        let Some(entry) = self.current().cloned() else {
            return Ok(None);
        };
        if entry.is_dir {
            self.change_dir(&entry.path)?;
            Ok(None)
        } else {
            Ok(Some(entry))
        }
    }

    pub fn go_parent(&mut self) {
        if let Some(parent) = self.path.parent().map(Path::to_path_buf) {
            let _ = self.change_dir(&parent);
        }
    }

    pub fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            return;
        }
        let max = self.entries.len() as isize - 1;
        self.cursor = (self.cursor as isize + delta).clamp(0, max) as usize;
    }

    pub fn set_cursor(&mut self, index: usize) {
        self.cursor = index.min(self.entries.len().saturating_sub(1));
    }

    /// Puts the cursor on `name` if it is listed.
    pub fn focus(&mut self, name: &str) -> bool {
        match self.entries.iter().position(|e| e.name == name) {
            Some(i) => {
                self.cursor = i;
                true
            }
            None => false,
        }
    }

    /// Insert: toggles the entry under the cursor and moves down.
    pub fn toggle_current(&mut self) {
        if let Some(entry) = self.current().filter(|e| !e.is_parent) {
            let name = entry.name.clone();
            if !self.selected.remove(&name) {
                self.selected.insert(name);
            }
        }
        self.move_cursor(1);
    }

    /// Selects (or unselects) files matching a wildcard. Returns how many matched.
    pub fn select_pattern(&mut self, pattern: &str, select: bool) -> usize {
        let re = wildcard(pattern.trim());
        let mut count = 0;
        for e in self.entries.iter().filter(|e| !e.is_parent && !e.is_dir && re.is_match(&e.name)) {
            count += 1;
            if select {
                self.selected.insert(e.name.clone());
            } else {
                self.selected.remove(&e.name);
            }
        }
        count
    }

    /// Inverts the selection of files (not directories), like mc's "*".
    pub fn invert_selection(&mut self) {
        for e in self.entries.iter().filter(|e| !e.is_parent && !e.is_dir) {
            if !self.selected.remove(&e.name) {
                self.selected.insert(e.name.clone());
            }
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    /// Selects exactly these names (used by Compare directories).
    pub fn select_names<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        self.selected = names.into_iter().map(str::to_string).collect();
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    pub fn selected_bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter(|e| self.is_selected(e))
            .map(|e| if e.is_dir { self.dir_size(e).unwrap_or(0) } else { e.size })
            .sum()
    }

    /// What an operation works on: the selection, or the entry under the cursor (never "..").
    pub fn targets(&self) -> Vec<FileEntry> {
        if !self.selected.is_empty() {
            return self.entries.iter().filter(|e| self.is_selected(e)).cloned().collect();
        }
        self.current().filter(|e| !e.is_parent).cloned().into_iter().collect()
    }
}

/// Makes a path absolute without resolving links (and without "\\?\" prefixes on Windows).
pub fn absolute(path: &Path) -> PathBuf {
    let joined =
        if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            std::path::Component::ParentDir => {
                if out.parent().is_some() {
                    out.pop();
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}
