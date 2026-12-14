// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Window control through Hyprland's IPC socket.
//!
//! Tiling compositors ignore client-side resize requests for tiled windows, so
//! compact mode asks Hyprland directly to float and resize our window.
//! Both the Lua dispatcher syntax (Hyprland 0.55+) and the classic
//! `setfloating` / `resizewindowpixel` syntax are supported.

// Only used on Linux; the module also builds on other Unix systems (macOS).
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// Main window titles (Japanese / English UI).
pub const MAIN_WINDOW_TITLES: [&str; 2] = ["RSM文字数カウンター", "RSM Character Counter"];

pub struct WindowInfo {
    pub address: String,
    pub floating: bool,
    pub position: (i64, i64),
    pub size: (i64, i64),
    /// Hyprland's own maximized state (fullscreen mode 1). Unlike the xdg "maximized"
    /// flag clients receive, this is false for ordinary tiled and floating windows.
    pub maximized: bool,
    pub pinned: bool,
}

#[derive(Clone)]
pub struct Hyprland {
    socket: PathBuf,
}

impl Hyprland {
    /// Returns a handle when running under Hyprland.
    pub fn detect() -> Option<Self> {
        let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
        let mut candidates = Vec::new();
        if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
            candidates.push(
                PathBuf::from(runtime)
                    .join("hypr")
                    .join(&signature)
                    .join(".socket.sock"),
            );
        }
        candidates.push(
            PathBuf::from("/tmp/hypr")
                .join(&signature)
                .join(".socket.sock"),
        );
        let socket = candidates.into_iter().find(|p| p.exists())?;
        Some(Self { socket })
    }

    fn request(&self, command: &str) -> Option<String> {
        let mut stream = UnixStream::connect(&self.socket).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        stream.write_all(command.as_bytes()).ok()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).ok()?;
        Some(reply)
    }

    fn dispatch(&self, args: &str) -> bool {
        self.request(&format!("/dispatch {args}"))
            .is_some_and(|reply| reply.trim() == "ok")
    }

    /// Finds this process' main window.
    pub fn main_window(&self) -> Option<WindowInfo> {
        let reply = self.request("j/clients")?;
        let clients: serde_json::Value = serde_json::from_str(&reply).ok()?;
        let pid = std::process::id() as u64;
        let ours: Vec<_> = clients
            .as_array()?
            .iter()
            .filter(|c| c["pid"].as_u64() == Some(pid))
            .collect();
        let client = ours
            .iter()
            .find(|c| {
                c["title"]
                    .as_str()
                    .is_some_and(|t| MAIN_WINDOW_TITLES.contains(&t))
            })
            .or(ours.first())?;
        Some(WindowInfo {
            address: client["address"].as_str()?.to_string(),
            floating: client["floating"].as_bool().unwrap_or(false),
            position: (client["at"][0].as_i64()?, client["at"][1].as_i64()?),
            size: (client["size"][0].as_i64()?, client["size"][1].as_i64()?),
            maximized: client["fullscreen"].as_i64() == Some(1),
            pinned: client["pinned"].as_bool().unwrap_or(false),
        })
    }

    pub fn set_floating(&self, address: &str, floating: bool) -> bool {
        let action = if floating { "enable" } else { "disable" };
        self.dispatch(&format!(
            "hl.dsp.window.float({{ action = \"{action}\", window = \"address:{address}\" }})"
        )) || self.dispatch(&format!(
            "{} address:{address}",
            if floating { "setfloating" } else { "settiled" }
        ))
    }

    pub fn resize(&self, address: &str, width: u32, height: u32) -> bool {
        self.dispatch(&format!(
            "hl.dsp.window.resize({{ x = {width}, y = {height}, window = \"address:{address}\" }})"
        )) || self.dispatch(&format!(
            "resizewindowpixel exact {width} {height},address:{address}"
        ))
    }

    pub fn move_to(&self, address: &str, x: i64, y: i64) -> bool {
        self.dispatch(&format!(
            "hl.dsp.window.move({{ x = {x}, y = {y}, window = \"address:{address}\" }})"
        )) || self.dispatch(&format!("movewindowpixel exact {x} {y},address:{address}"))
    }

    /// Sets Hyprland's maximized state of the window.
    pub fn set_maximized(&self, address: &str, maximized: bool) -> bool {
        let action = if maximized { "set" } else { "unset" };
        self.dispatch(&format!(
            "hl.dsp.window.fullscreen({{ mode = \"maximized\", action = \"{action}\", window = \"address:{address}\" }})"
        )) || self.dispatch(&format!(
            // The classic dispatcher acts on the focused window, which is ours here.
            "fullscreenstate {} -1",
            if maximized { 1 } else { 0 }
        ))
    }

    /// Turns Hyprland's corner rounding off for the window, or back to the user's config.
    pub fn set_rounding(&self, address: &str, rounded: bool) -> bool {
        let value = if rounded { "unset" } else { "0" };
        self.dispatch(&format!(
            "hl.dsp.window.set_prop({{ window = \"address:{address}\", prop = \"rounding\", value = \"{value}\" }})"
        )) || self
            .request(&format!("/setprop address:{address} rounding {value}"))
            .is_some_and(|reply| reply.trim() == "ok")
    }

    /// Pins the window (Hyprland's "always on top": above other windows, on every
    /// workspace). Only floating windows can be pinned.
    pub fn set_pinned(&self, info: &WindowInfo, pinned: bool) -> bool {
        let address = &info.address;
        let action = if pinned { "enable" } else { "disable" };
        self.dispatch(&format!(
            "hl.dsp.window.pin({{ action = \"{action}\", window = \"address:{address}\" }})"
        )) || (info.pinned != pinned && self.dispatch(&format!("pin address:{address}")))
    }

    pub fn center(&self, address: &str) -> bool {
        // The classic `centerwindow` only acts on the focused window, which is ours here.
        self.dispatch(&format!(
            "hl.dsp.window.center({{ window = \"address:{address}\" }})"
        )) || self.dispatch("centerwindow")
    }
}
