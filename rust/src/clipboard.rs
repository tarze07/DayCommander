//! The system clipboard: copying from the viewer and the editor, pasting into the editor.
//!
//! On Windows this is the real clipboard (CF_UNICODETEXT). Elsewhere text is sent to the
//! terminal with the OSC 52 escape sequence, which most terminals (and tmux) put on the
//! clipboard; reading it back is not possible there, so pasting uses the terminal's own paste.

/// Puts `text` on the clipboard. Returns false when that failed.
pub fn set(text: &str) -> bool {
    imp::set(text)
}

/// The text on the clipboard, where it can be read (Windows).
pub fn get() -> Option<String> {
    imp::get()
}

/// Base64 for OSC 52.
pub fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(windows)]
mod imp {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows_sys::Win32::System::Ole::CF_UNICODETEXT;

    /// Another program may hold the clipboard for a moment.
    fn open() -> bool {
        for _ in 0..10 {
            if unsafe { OpenClipboard(null_mut()) } != 0 {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    }

    pub fn set(text: &str) -> bool {
        // Windows programs expect CRLF line ends in clipboard text.
        let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        if !open() {
            return false;
        }
        let ok = unsafe {
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if mem.is_null() {
                false
            } else {
                let p = GlobalLock(mem) as *mut u16;
                if p.is_null() {
                    GlobalFree(mem);
                    false
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                    GlobalUnlock(mem);
                    // The clipboard owns the memory once this succeeds.
                    if SetClipboardData(CF_UNICODETEXT as u32, mem).is_null() {
                        GlobalFree(mem);
                        false
                    } else {
                        true
                    }
                }
            }
        };
        unsafe { CloseClipboard() };
        ok
    }

    pub fn get() -> Option<String> {
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT as u32) } == 0 || !open() {
            return None;
        }
        let text = unsafe {
            let mem = GetClipboardData(CF_UNICODETEXT as u32);
            let p = if mem.is_null() { null_mut() } else { GlobalLock(mem) as *const u16 };
            if p.is_null() {
                None
            } else {
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
                GlobalUnlock(mem);
                Some(s)
            }
        };
        unsafe { CloseClipboard() };
        text.map(|t| t.replace("\r\n", "\n"))
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io::Write;

    pub fn set(text: &str) -> bool {
        let seq = format!("\x1b]52;c;{}\x07", super::base64(text.as_bytes()));
        // Inside tmux the sequence has to be passed through to the outer terminal.
        let seq = if std::env::var_os("TMUX").is_some() {
            format!("\x1bPtmux;{}\x1b\\", seq.replace('\x1b', "\x1b\x1b"))
        } else {
            seq
        };
        let mut out = std::io::stdout();
        out.write_all(seq.as_bytes()).and_then(|()| out.flush()).is_ok()
    }

    pub fn get() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foo"), "Zm9v");
        assert_eq!(super::base64("zażółć".as_bytes()), "emHFvMOzxYLEhw==");
    }
}
