//! F10: the shell that started DayCommander goes to the directory of the active panel.
//!
//! A program cannot change its parent's directory, so (like Far Manager and others) we type
//! a `cd` command into the console the shell reads from, just before quitting: on Windows
//! with WriteConsoleInput, on Unix with TIOCSTI (where the kernel still allows it). The shell
//! is the parent process: cmd.exe, PowerShell, or a Unix shell; for anything else (DayCommander
//! started from Explorer, an IDE or `cargo run`) nothing is typed.
//!
//! The wrapper scripts (`dc.cmd`, `dc.ps1`, `dc.sh` with `--printwd`) do the same job without
//! typing; with them this is not used.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Cmd,
    PowerShell,
    /// sh, bash, zsh, ksh, dash.
    Posix,
    Fish,
}

/// The shell for a process name ("cmd.exe", "pwsh", "-bash").
pub fn shell_from_name(name: &str) -> Option<Shell> {
    let name = name.trim().trim_start_matches('-').to_lowercase();
    let name = name.rsplit(['/', '\\']).next().unwrap_or("");
    let name = name.strip_suffix(".exe").unwrap_or(name);
    match name {
        "cmd" => Some(Shell::Cmd),
        "powershell" | "pwsh" | "powershell_ise" => Some(Shell::PowerShell),
        "sh" | "bash" | "zsh" | "ksh" | "mksh" | "dash" | "ash" | "yash" => Some(Shell::Posix),
        "fish" => Some(Shell::Fish),
        _ => None,
    }
}

/// The command that takes `shell` to `dir`, quoted for that shell.
/// Unix commands start with a space so shells set to ignore those keep them out of history.
pub fn cd_command(shell: Shell, dir: &Path) -> String {
    let d = dir.display().to_string();
    match shell {
        Shell::Cmd => format!("cd /d \"{d}\""),
        // PowerShell also takes the typographic quotes as quotes.
        Shell::PowerShell => {
            let mut q = String::new();
            for c in d.chars() {
                if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
                    q.push(c);
                }
                q.push(c);
            }
            format!("Set-Location -LiteralPath '{q}'")
        }
        Shell::Posix => format!(" cd -- '{}'", d.replace('\'', "'\\''")),
        Shell::Fish => format!(" cd '{}'", d.replace('\\', "\\\\").replace('\'', "\\'")),
    }
}

/// Types the `cd` command for the parent shell. Ok(false): the parent is not a shell, so
/// nothing was typed; Err: it is one, but typing failed.
pub fn change_parent_dir(dir: &Path) -> Result<bool, String> {
    let Some(shell) = imp::parent_name().as_deref().and_then(shell_from_name) else { return Ok(false) };
    let mut command = cd_command(shell, dir);
    // For the packaging test: a command to run after the cd (to report where the shell is).
    if let Ok(after) = std::env::var("DAYCOMMANDER_TEST_AFTER_CD") {
        command.push_str(&after);
    }
    imp::type_line(&command).map(|()| true)
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Console::{
        GetStdHandle, INPUT_RECORD, INPUT_RECORD_0, KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, SHIFT_PRESSED,
        STD_INPUT_HANDLE, WriteConsoleInputW,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VkKeyScanW};

    pub fn parent_name() -> Option<String> {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut entries = Vec::new();
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e) != 0;
            while ok {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                entries.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
                ok = Process32NextW(snap, &mut e) != 0;
            }
            CloseHandle(snap);
            let me = GetCurrentProcessId();
            let parent = entries.iter().find(|(pid, _, _)| *pid == me)?.1;
            entries.into_iter().find(|(pid, _, _)| *pid == parent).map(|(_, _, name)| name)
        }
    }

    fn key(down: bool, unit: u16, vk: u16, state: u32) -> INPUT_RECORD {
        INPUT_RECORD {
            EventType: KEY_EVENT as u16,
            Event: INPUT_RECORD_0 {
                KeyEvent: KEY_EVENT_RECORD {
                    bKeyDown: down as i32,
                    wRepeatCount: 1,
                    wVirtualKeyCode: vk,
                    wVirtualScanCode: 0,
                    uChar: KEY_EVENT_RECORD_0 { UnicodeChar: unit },
                    dwControlKeyState: state,
                },
            },
        }
    }

    pub fn type_line(line: &str) -> Result<(), String> {
        let mut records = Vec::new();
        for unit in line.encode_utf16() {
            // The key for the character where the keyboard has one without Ctrl or Alt
            // (PSReadLine looks at it); other characters go in as text only.
            let scan = unsafe { VkKeyScanW(unit) };
            let (vk, state) = if scan != -1 && (scan >> 8) & 0b110 == 0 {
                ((scan & 0xff) as u16, if (scan >> 8) & 1 != 0 { SHIFT_PRESSED } else { 0 })
            } else {
                (0, 0)
            };
            records.push(key(true, unit, vk, state));
            records.push(key(false, unit, vk, state));
        }
        records.push(key(true, '\r' as u16, VK_RETURN, 0));
        records.push(key(false, '\r' as u16, VK_RETURN, 0));
        unsafe {
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let mut written = 0u32;
            if WriteConsoleInputW(input, records.as_ptr(), records.len() as u32, &mut written) == 0 {
                return Err(format!("cannot type into the console: {}", std::io::Error::last_os_error()));
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
mod imp {
    pub fn parent_name() -> Option<String> {
        let ppid = unsafe { libc::getppid() };
        if let Ok(comm) = std::fs::read_to_string(format!("/proc/{ppid}/comm")) {
            return Some(comm.trim().to_string());
        }
        // macOS and the BSDs have no /proc.
        let out = std::process::Command::new("ps").args(["-o", "comm=", "-p", &ppid.to_string()]).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn type_line(line: &str) -> Result<(), String> {
        use std::os::fd::AsRawFd;
        let tty = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty").map_err(|e| e.to_string())?;
        let fd = tty.as_raw_fd();
        // No echo while typing: the shell shows the line itself when it reads it.
        let mut saved: libc::termios = unsafe { std::mem::zeroed() };
        let have_termios = unsafe { libc::tcgetattr(fd, &mut saved) } == 0;
        if have_termios {
            let mut quiet = saved;
            quiet.c_lflag &= !libc::ECHO;
            unsafe { libc::tcsetattr(fd, libc::TCSANOW, &quiet) };
        }
        let mut result = Ok(());
        for b in line.bytes().chain(std::iter::once(b'\n')) {
            // Linux 6.2+ can forbid this (dev.tty.legacy_tiocsti = 0); then use dc.sh.
            if unsafe { libc::ioctl(fd, libc::TIOCSTI, &b as *const u8) } != 0 {
                result = Err(format!("cannot type into the terminal: {}", std::io::Error::last_os_error()));
                break;
            }
        }
        if have_termios {
            unsafe { libc::tcsetattr(fd, libc::TCSANOW, &saved) };
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shells_are_known_by_their_process_names() {
        assert_eq!(shell_from_name("cmd.exe"), Some(Shell::Cmd));
        assert_eq!(shell_from_name("CMD.EXE"), Some(Shell::Cmd));
        assert_eq!(shell_from_name("pwsh.exe"), Some(Shell::PowerShell));
        assert_eq!(shell_from_name("powershell.exe"), Some(Shell::PowerShell));
        assert_eq!(shell_from_name("-bash"), Some(Shell::Posix));
        assert_eq!(shell_from_name("/bin/zsh"), Some(Shell::Posix));
        assert_eq!(shell_from_name("fish"), Some(Shell::Fish));
        assert_eq!(shell_from_name("explorer.exe"), None);
        assert_eq!(shell_from_name("cargo"), None);
    }

    #[test]
    fn the_directory_is_quoted_for_each_shell() {
        let p = Path::new(r"C:\Users\Zażółć\it's & 100%");
        assert_eq!(cd_command(Shell::Cmd, p), r#"cd /d "C:\Users\Zażółć\it's & 100%""#);
        assert_eq!(cd_command(Shell::PowerShell, p), r"Set-Location -LiteralPath 'C:\Users\Zażółć\it''s & 100%'");
        assert_eq!(
            cd_command(Shell::PowerShell, Path::new("C:\\a\u{2019}b")),
            "Set-Location -LiteralPath 'C:\\a\u{2019}\u{2019}b'"
        );
        assert_eq!(cd_command(Shell::Posix, Path::new("/tmp/it's $HOME")), r" cd -- '/tmp/it'\''s $HOME'");
        assert_eq!(cd_command(Shell::Fish, Path::new(r"/tmp/a'b\c")), r" cd '/tmp/a\'b\\c'");
    }
}
