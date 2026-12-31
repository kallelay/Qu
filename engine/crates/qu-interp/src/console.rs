//! Programs without a console window (Windows).
//!
//! `qu build` makes a program that opens a window of its own without the
//! black console beside it. Such a program has nowhere to print, and every
//! console program it starts would open a black window for itself. This is
//! where both are taken care of. On other systems nothing here does anything.

use std::process::Command;

/// For a command that is about to be started: no console window of its own
/// when this program has none either.
pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    if !win::has_window() {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// At the start of a built program: when it was started from a terminal,
/// print there.
pub fn use_terminal() {
    #[cfg(windows)]
    win::attach();
}

/// Tell the user why the program ended: on the error output when somebody
/// can read it, else in a message window.
pub fn last_words(program: &str, message: &str) {
    #[cfg(windows)]
    if !win::can_print() {
        win::message(program, message);
        return;
    }
    let _ = program;
    eprintln!("qu: {message}");
}

/// The place in a Windows program that says whether it gets a console: 2 is
/// a program with windows, 3 one with a console. `None`: not such a program.
fn subsystem(exe: &[u8]) -> Option<usize> {
    let word = |at: usize| exe.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if exe.get(..2)? != b"MZ" {
        return None;
    }
    let head = word(0x3c)?;
    if exe.get(head..head.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    // The signature (4), the file header (20), then 68 bytes of the optional
    // header, the same for 32 and 64 bit.
    let at = head + 4 + 20 + 68;
    matches!(exe.get(at..at + 2)?, [2 | 3, 0]).then_some(at)
}

/// Take the console away from a program, given as the bytes of its file.
/// False when this is no Windows program.
pub fn without_console(exe: &mut [u8]) -> bool {
    match subsystem(exe) {
        Some(at) => {
            exe[at] = 2;
            true
        }
        None => false,
    }
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleWindow() -> *mut c_void;
        fn AttachConsole(process: u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn GetFileType(handle: *mut c_void) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    pub fn has_window() -> bool {
        unsafe { !GetConsoleWindow().is_null() }
    }

    pub fn can_print() -> bool {
        const ERROR_OUTPUT: u32 = -12i32 as u32;
        unsafe {
            let h = GetStdHandle(ERROR_OUTPUT);
            !h.is_null() && h as isize != -1 && GetFileType(h) != 0
        }
    }

    pub fn attach() {
        // Output that goes to a file or another program stays there.
        if !can_print() {
            unsafe { AttachConsole(u32::MAX) }; // the console of the parent
        }
    }

    pub fn message(title: &str, text: &str) {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide(title));
        const ERROR_SIGN_IN_FRONT: u32 = 0x10 | 0x1_0000;
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), ERROR_SIGN_IN_FRONT) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_windows_program_loses_its_console() {
        let mut exe = vec![0u8; 400];
        exe[..2].copy_from_slice(b"MZ");
        exe[0x3c] = 0x80;
        exe[0x80..0x84].copy_from_slice(b"PE\0\0");
        let at = 0x80 + 4 + 20 + 68;
        exe[at] = 3;
        assert!(without_console(&mut exe));
        assert_eq!(exe[at], 2);
        assert!(without_console(&mut exe), "twice does no harm");

        let mut other = b"\x7fELF and then some".to_vec();
        assert!(!without_console(&mut other));
        assert_eq!(other, b"\x7fELF and then some");
        for cut in [0, 1, 2, 0x3e, 0x82, at, at + 1] {
            assert!(!without_console(&mut exe[..cut].to_vec()), "cut at {cut}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn this_very_program_has_the_place() {
        let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert!(subsystem(&exe).is_some());
    }
}
