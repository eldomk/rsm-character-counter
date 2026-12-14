// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Linux desktop specifics that Wayland leaves to each compositor: keeping the
//! window above others (KDE Plasma through a KWin script) and which desktop we are on.

/// Desktops that need their own handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Desktop {
    Kde,
    Gnome,
    Other,
}

/// The desktop of this session, from `XDG_CURRENT_DESKTOP` (e.g. "KDE", "ubuntu:GNOME").
pub fn current() -> Desktop {
    classify(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

fn classify(value: &str) -> Desktop {
    let has = |name: &str| value.split(':').any(|part| part.eq_ignore_ascii_case(name));
    if has("KDE") {
        Desktop::Kde
    } else if has("GNOME") {
        Desktop::Gnome
    } else {
        Desktop::Other
    }
}

/// Whether the app runs as a Wayland client (Slint picks Wayland when it is available).
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// KDE Plasma on Wayland: sets "Keep above others" on this process' main window by
/// loading a one-off KWin script over D-Bus. Wayland gives apps no way to ask for this
/// themselves. Blocking: call from a background thread.
pub fn kwin_set_keep_above(above: bool) -> Result<(), String> {
    let pid = std::process::id();
    let titles =
        serde_json::to_string(&crate::hyprland::MAIN_WINDOW_TITLES).map_err(|e| e.to_string())?;
    // Plasma 6 has windowList(), Plasma 5 clientList().
    let script = format!(
        "var pid = {pid}; var above = {above}; var titles = {titles};\n\
         var list = workspace.windowList ? workspace.windowList() : workspace.clientList();\n\
         for (var i = 0; i < list.length; i++) {{\n\
         \x20   var w = list[i];\n\
         \x20   if (w.pid === pid && titles.indexOf(w.caption) >= 0) {{ w.keepAbove = above; }}\n\
         }}\n"
    );
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!("rsm-character-counter-keep-above-{pid}.js"));
    std::fs::write(&path, script).map_err(|e| e.to_string())?;
    let result = run_kwin_script(&path, &format!("rsm-character-counter-{pid}"));
    let _ = std::fs::remove_file(&path);
    result
}

fn run_kwin_script(path: &std::path::Path, name: &str) -> Result<(), String> {
    use zbus::blocking::Connection;
    let err = |e: zbus::Error| e.to_string();
    let conn = Connection::session().map_err(err)?;
    // A script left over under the same name would make loadScript fail.
    let _ = conn.call_method(
        Some("org.kde.KWin"),
        "/Scripting",
        Some("org.kde.kwin.Scripting"),
        "unloadScript",
        &(name,),
    );
    let reply = conn
        .call_method(
            Some("org.kde.KWin"),
            "/Scripting",
            Some("org.kde.kwin.Scripting"),
            "loadScript",
            &(path.to_string_lossy().as_ref(), name),
        )
        .map_err(err)?;
    let id: i32 = reply.body().deserialize().map_err(err)?;
    if id < 0 {
        return Err("KWin refused the script".into());
    }
    // Plasma 6 exports the script at /Scripting/Script<id>, Plasma 5 at /<id>.
    let ran = [format!("/Scripting/Script{id}"), format!("/{id}")]
        .iter()
        .any(|object| {
            conn.call_method(
                Some("org.kde.KWin"),
                object.as_str(),
                Some("org.kde.kwin.Script"),
                "run",
                &(),
            )
            .is_ok()
        });
    let _ = conn.call_method(
        Some("org.kde.KWin"),
        "/Scripting",
        Some("org.kde.kwin.Scripting"),
        "unloadScript",
        &(name,),
    );
    if ran {
        Ok(())
    } else {
        Err("could not run the KWin script".into())
    }
}

#[cfg(test)]
mod tests {
    use super::{Desktop, classify};

    #[test]
    fn detects_desktop() {
        assert_eq!(classify("ubuntu:GNOME"), Desktop::Gnome);
        assert_eq!(classify("KDE"), Desktop::Kde);
        assert_eq!(classify("Hyprland"), Desktop::Other);
        assert_eq!(classify(""), Desktop::Other);
    }
}
