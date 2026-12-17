//! Find file (Alt+F7): names by wildcard, optionally containing text or a regular expression.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use regex::{Regex, RegexBuilder};

use crate::format::{parse_masks, wildcard};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    pub start: PathBuf,
    /// "*.txt;*.cs" – several masks separated by ";" or ",".
    pub masks: String,
    /// Empty: names only.
    pub content: String,
    pub case_sensitive: bool,
    pub regex: bool,
    pub recursive: bool,
    pub skip_hidden: bool,
}

impl SearchOptions {
    pub fn new(start: &Path) -> SearchOptions {
        SearchOptions {
            start: start.to_path_buf(),
            masks: "*".into(),
            content: String::new(),
            case_sensitive: false,
            regex: false,
            recursive: true,
            skip_hidden: false,
        }
    }

    pub fn searches_content(&self) -> bool {
        !self.content.is_empty()
    }

    /// The content pattern; plain text is escaped. Errors explain a bad regular expression.
    pub fn content_regex(&self) -> Result<Regex, String> {
        let pattern = if self.regex { self.content.clone() } else { regex::escape(&self.content) };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .size_limit(1 << 22)
            .build()
            .map_err(|e| e.to_string())
    }

    /// Problems that stop the search from starting.
    pub fn validate(&self) -> Result<(), String> {
        if !self.start.is_dir() {
            return Err(format!("Directory not found:\n{}", self.start.display()));
        }
        if self.searches_content() {
            self.content_regex().map_err(|e| format!("Invalid regular expression:\n{e}"))?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub path: PathBuf,
    pub is_dir: bool,
    /// 1-based line of the first match when searching content.
    pub line: Option<usize>,
    pub line_text: Option<String>,
}

const BLOCK: usize = 64 * 1024;
const OVERLAP: usize = 1024;

/// Walks the tree in alphabetical order and reports hits as they are found.
pub fn search(
    options: &SearchOptions,
    cancel: &AtomicBool,
    mut on_hit: impl FnMut(SearchHit),
    mut on_dir: impl FnMut(&Path),
) {
    let masks: Vec<Regex> = parse_masks(&options.masks).iter().map(|m| wildcard(m)).collect();
    let content = if options.searches_content() { options.content_regex().ok() } else { None };
    if options.searches_content() && content.is_none() {
        return;
    }

    let mut stack = vec![options.start.clone()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        on_dir(&dir);
        let Ok(read) = fs::read_dir(&dir) else { continue };
        let mut entries: Vec<(String, PathBuf, fs::Metadata)> = read
            .flatten()
            .filter_map(|e| {
                let meta = fs::symlink_metadata(e.path()).ok()?;
                Some((e.file_name().to_string_lossy().into_owned(), e.path(), meta))
            })
            .collect();
        entries.sort_by_key(|a| a.0.to_lowercase());

        let mut subdirs = Vec::new();
        for (name, path, meta) in entries {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let hidden = name.starts_with('.') || crate::platform::is_hidden(&meta);
            if options.skip_hidden && hidden {
                continue;
            }
            let is_dir = meta.is_dir();
            let name_matches = masks.iter().any(|m| m.is_match(&name));

            if is_dir {
                if name_matches && content.is_none() {
                    on_hit(SearchHit { path: path.clone(), is_dir: true, line: None, line_text: None });
                }
                // Links to directories are not followed (no loops), nor are Linux pseudo file systems.
                if options.recursive && !meta.file_type().is_symlink() && !is_pseudo_fs(&path, &options.start) {
                    subdirs.push(path);
                }
                continue;
            }

            if !name_matches {
                continue;
            }
            match &content {
                None => on_hit(SearchHit { path, is_dir: false, line: None, line_text: None }),
                Some(re) => {
                    if meta.len() == 0 || !meta.is_file() {
                        continue;
                    }
                    if let Some((line, text)) = find_in_file(&path, re, cancel) {
                        on_hit(SearchHit { path, is_dir: false, line: Some(line), line_text: Some(text) });
                    }
                }
            }
        }
        // Stack: push in reverse so the alphabetically first directory is searched first.
        stack.extend(subdirs.into_iter().rev());
    }
}

fn is_pseudo_fs(path: &Path, start: &Path) -> bool {
    if cfg!(windows) {
        return false;
    }
    ["/proc", "/sys", "/dev"].iter().any(|p| path == Path::new(p) && !start.starts_with(p))
}

/// The first matching line (1-based) and its text. Reads in blocks, so huge files and files
/// without line breaks are fine; very long lines are checked in overlapping pieces.
pub fn find_in_file(path: &Path, re: &Regex, cancel: &AtomicBool) -> Option<(usize, String)> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; BLOCK];
    let mut line: Vec<u8> = Vec::new();
    let mut line_no = 1usize;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\n' {
                if let Some(found) = check(&line, re) {
                    return Some((line_no, found));
                }
                line.clear();
                line_no += 1;
            } else {
                line.push(b);
            }
        }
        if line.len() > BLOCK {
            if let Some(found) = check(&line, re) {
                return Some((line_no, found));
            }
            let keep = line.split_off(line.len() - OVERLAP);
            line = keep;
        }
    }
    check(&line, re).map(|found| (line_no, found))
}

fn check(line: &[u8], re: &Regex) -> Option<String> {
    let text = String::from_utf8_lossy(line);
    let text = text.trim_end_matches('\r');
    re.is_match(text).then(|| crate::format::take_cols(text.trim(), 200))
}
