//! One line in a file panel.

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
    pub executable: bool,
    pub is_link: bool,
    /// The ".." line.
    pub is_parent: bool,
}

impl FileEntry {
    pub fn parent_link(parent: &Path) -> FileEntry {
        FileEntry {
            name: "..".into(),
            path: parent.to_path_buf(),
            is_dir: true,
            size: 0,
            modified: None,
            hidden: false,
            executable: false,
            is_link: false,
            is_parent: true,
        }
    }

    /// Reads an entry; symbolic links show their target's type and size.
    pub fn from_path(path: &Path) -> std::io::Result<FileEntry> {
        let link_meta = fs::symlink_metadata(path)?;
        let is_link = link_meta.file_type().is_symlink();
        let meta = if is_link { fs::metadata(path).unwrap_or(link_meta.clone()) } else { link_meta.clone() };
        let name =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        Ok(FileEntry::from_meta(name, path.to_path_buf(), &meta, &link_meta, is_link))
    }

    fn from_meta(name: String, path: PathBuf, meta: &Metadata, link_meta: &Metadata, is_link: bool) -> FileEntry {
        let is_dir = meta.is_dir();
        FileEntry {
            hidden: name.starts_with('.') || crate::platform::is_hidden(link_meta),
            executable: !is_dir && crate::platform::is_executable(&name, meta),
            size: if is_dir { 0 } else { meta.len() },
            modified: meta.modified().ok(),
            name,
            path,
            is_dir,
            is_link,
            is_parent: false,
        }
    }

    /// The extension without the dot, lower case ("" for none or for dot files).
    pub fn extension(&self) -> String {
        if self.is_dir {
            return String::new();
        }
        match self.name.rfind('.') {
            Some(i) if i > 0 => self.name[i + 1..].to_lowercase(),
            _ => String::new(),
        }
    }
}
