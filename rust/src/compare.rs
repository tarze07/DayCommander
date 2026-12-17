//! Compare directories (mc's Command > Compare directories): selects files that differ.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use crate::entry::FileEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareMode {
    /// Missing on the other side, or newer here.
    Quick,
    /// Missing, or a different size.
    Size,
    /// Missing, or different content (byte by byte).
    Thorough,
}

/// Names to select in the left and in the right panel. Directories are ignored.
pub fn compare(left: &[FileEntry], right: &[FileEntry], mode: CompareMode) -> (Vec<String>, Vec<String>) {
    let files = |list: &[FileEntry]| -> Vec<FileEntry> { list.iter().filter(|e| !e.is_dir).cloned().collect() };
    let (l, r) = (files(left), files(right));
    let find = |list: &[FileEntry], name: &str| list.iter().find(|e| same_name(&e.name, name)).cloned();

    let mut sel_left = Vec::new();
    let mut sel_right = Vec::new();
    for a in &l {
        match find(&r, &a.name) {
            None => sel_left.push(a.name.clone()),
            Some(b) => match mode {
                CompareMode::Quick => {
                    if a.modified > b.modified {
                        sel_left.push(a.name.clone());
                    } else if b.modified > a.modified {
                        sel_right.push(b.name.clone());
                    }
                }
                CompareMode::Size => {
                    if a.size != b.size {
                        sel_left.push(a.name.clone());
                        sel_right.push(b.name.clone());
                    }
                }
                CompareMode::Thorough => {
                    if a.size != b.size || !same_content(&a.path, &b.path) {
                        sel_left.push(a.name.clone());
                        sel_right.push(b.name.clone());
                    }
                }
            },
        }
    }
    for b in &r {
        if find(&l, &b.name).is_none() {
            sel_right.push(b.name.clone());
        }
    }
    (sel_left, sel_right)
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else {
        return false;
    };
    if fs::metadata(a).map(|m| m.len()).ok() != fs::metadata(b).map(|m| m.len()).ok() {
        return false;
    }
    let mut ba = vec![0u8; 64 * 1024];
    let mut bb = vec![0u8; 64 * 1024];
    loop {
        let (Ok(na), Ok(nb)) = (read_full(&mut fa, &mut ba), read_full(&mut fb, &mut bb)) else {
            return false;
        };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

fn read_full(file: &mut File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        let n = file.read(&mut buf[total..])?;
        if n == 0 {
            break;
        }
        total += n;
    }
    Ok(total)
}
