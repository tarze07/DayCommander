//! Small operating-system specific helpers.

use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Hidden attribute on Windows (names starting with "." are handled by the caller).
#[cfg(windows)]
pub fn is_hidden(meta: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(windows))]
pub fn is_hidden(_meta: &Metadata) -> bool {
    false
}

/// Programs: .exe/.bat/... on Windows, the x bit elsewhere.
#[cfg(windows)]
pub fn is_executable(name: &str, _meta: &Metadata) -> bool {
    let lower = name.to_lowercase();
    [".exe", ".com", ".bat", ".cmd", ".ps1", ".msi"].iter().any(|e| lower.ends_with(e))
}

#[cfg(unix)]
pub fn is_executable(_name: &str, meta: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(any(windows, unix)))]
pub fn is_executable(_name: &str, _meta: &Metadata) -> bool {
    false
}

/// Free bytes on the volume holding `path`.
#[cfg(windows)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free: u64 = 0;
    // SAFETY: `wide` is NUL-terminated and the out pointer is valid for the call.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(unix)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs fills the zeroed struct; `c` is a valid NUL-terminated path.
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut st) == 0 { Some(st.f_bavail as u64 * st.f_frsize as u64) } else { None }
    }
}

#[cfg(not(any(windows, unix)))]
pub fn free_space(_path: &Path) -> Option<u64> {
    None
}

/// Offset of local time from UTC at `time`, in seconds.
#[cfg(unix)]
pub fn utc_offset_seconds(time: SystemTime) -> i64 {
    let secs = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_secs() as libc::time_t,
        Err(_) => 0,
    };
    // SAFETY: localtime_r writes into the zeroed struct we own.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() { 0 } else { tm.tm_gmtoff as i64 }
    }
}

#[cfg(windows)]
pub fn utc_offset_seconds(time: SystemTime) -> i64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;

    // 100 ns intervals between 1601-01-01 and 1970-01-01.
    const EPOCH_DIFF: u64 = 116_444_736_000_000_000;
    let ticks = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d.as_nanos() as u64 / 100 + EPOCH_DIFF,
        Err(_) => EPOCH_DIFF,
    };
    let utc = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut local = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: both pointers point at valid FILETIME values.
    if unsafe { FileTimeToLocalFileTime(&utc, &mut local) } == 0 {
        return 0;
    }
    let local_ticks = ((local.dwHighDateTime as u64) << 32) | local.dwLowDateTime as u64;
    (local_ticks as i64 - ticks as i64) / 10_000_000
}

#[cfg(not(any(windows, unix)))]
pub fn utc_offset_seconds(_time: SystemTime) -> i64 {
    0
}

/// Places for the drive menu (Alt+F1/F2): drive letters on Windows, "/", home and mounts elsewhere.
pub fn drives() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        ('A'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).filter(|p| p.exists()).collect()
    }

    #[cfg(not(windows))]
    {
        let mut places = vec![PathBuf::from("/")];
        if let Some(home) = home_dir() {
            places.push(home);
        }
        for base in ["/mnt", "/media", "/Volumes"] {
            if let Ok(read) = std::fs::read_dir(base) {
                let mut found: Vec<PathBuf> = read.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
                found.sort();
                places.extend(found);
            }
        }
        places
    }
}

/// The volume label (or kind of drive) and free space, for the drive list:
/// "System, 57G free" on Windows, "57G free" elsewhere.
pub fn drive_description(root: &Path) -> String {
    let free = free_space(root).map(|f| format!("{} free", crate::format::format_size(f)));
    match (volume_label(root), free) {
        (Some(label), Some(free)) => format!("{label}, {free}"),
        (Some(label), None) => label,
        (None, Some(free)) => free,
        (None, None) => String::new(),
    }
}

#[cfg(windows)]
fn volume_label(root: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeInformationW};

    let wide: Vec<u16> = root.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut name = [0u16; 261];
    // SAFETY: `wide` is NUL-terminated, `name` is a valid buffer of the given length, and the
    // optional out pointers may be null.
    let ok = unsafe {
        GetVolumeInformationW(
            wide.as_ptr(),
            name.as_mut_ptr(),
            name.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    let len = name.iter().position(|&c| c == 0).unwrap_or(0);
    if ok != 0 && len > 0 {
        return Some(String::from_utf16_lossy(&name[..len]));
    }
    // No label: say what kind of drive it is, like .NET's DriveType.
    // SAFETY: `wide` is a NUL-terminated root path.
    let kind = match unsafe { GetDriveTypeW(wide.as_ptr()) } {
        2 => "Removable",
        3 => "Fixed",
        4 => "Network",
        5 => "CDRom",
        6 => "Ram",
        _ => return None,
    };
    Some(kind.to_string())
}

#[cfg(not(windows))]
fn volume_label(_root: &Path) -> Option<String> {
    None
}

pub fn home_dir() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The directory for settings: %APPDATA%\DayCommander, or $XDG_CONFIG_HOME / ~/.config/DayCommander.
pub fn config_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|h| h.join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("DayCommander")
}

/// Whether the two paths are on the same volume (so a rename can move them).
pub fn same_volume(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        let root = |p: &Path| p.components().next().map(|c| c.as_os_str().to_string_lossy().to_uppercase());
        root(a) == root(b)
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let dev = |p: &Path| p.ancestors().find_map(|anc| std::fs::metadata(anc).ok()).map(|m| m.dev());
        dev(a).is_some() && dev(a) == dev(b)
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = (a, b);
        false
    }
}

/// Clears the read-only flag so the file can be replaced or deleted.
pub fn make_writable(path: &Path) {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
}
