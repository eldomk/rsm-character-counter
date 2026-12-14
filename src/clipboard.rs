// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Clipboard access.
//!
//! On Linux, reading prefers `wl-paste` (Wayland) or `xclip` (X11) like the
//! legacy version, falling back to arboard.

use std::cell::RefCell;

thread_local! {
    // Kept alive so that X11/Wayland clipboard ownership is not lost.
    static WRITER: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) };
}

/// Reads the clipboard text. Safe to call from any thread.
pub fn read_text() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Some(text) = read_with_command() {
            return Some(text);
        }
    }
    arboard::Clipboard::new().ok()?.get_text().ok()
}

#[cfg(target_os = "linux")]
fn read_with_command() -> Option<String> {
    use std::process::{Command, Stdio};
    let output = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Command::new("wl-paste")
            .args(["--no-newline", "--type", "text"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
    } else {
        Command::new("xclip")
            .args(["-o", "-selection", "clipboard"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
    }
    .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// A number that changes whenever the clipboard contents change, where the platform
/// offers one that can be read without opening the clipboard (Windows).
pub fn change_count() -> Option<u32> {
    #[cfg(windows)]
    {
        clipboard_win::raw::seq_num().map(|n| n.get())
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Writes text to the clipboard. Call from the UI thread.
pub fn write_text(text: &str) -> Result<(), String> {
    WRITER.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            *cell = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let clipboard = cell.as_mut().expect("clipboard initialized");
        match clipboard.set_text(text) {
            Ok(()) => Ok(()),
            Err(e) => {
                #[cfg(target_os = "linux")]
                if write_with_command(text) {
                    return Ok(());
                }
                Err(e.to_string())
            }
        }
    })
}

#[cfg(target_os = "linux")]
fn write_with_command(text: &str) -> bool {
    use std::io::Write;
    use std::process::{Command, Stdio};
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() else {
        return false;
    };
    let ok = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    ok && child.wait().is_ok_and(|s| s.success())
}

/// Whether the external clipboard helpers are installed (Linux only).
#[cfg(target_os = "linux")]
pub fn has_linux_helpers() -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path)
        .any(|dir| dir.join("wl-paste").is_file() || dir.join("xclip").is_file())
}
