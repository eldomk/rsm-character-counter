// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which window controls to draw in the app's own title bar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowButtons {
    pub minimize: bool,
    pub maximize: bool,
    pub close: bool,
}

impl Default for WindowButtons {
    fn default() -> Self {
        Self {
            minimize: true,
            maximize: true,
            close: true,
        }
    }
}

/// Parses a GNOME/GTK button layout such as `appmenu:minimize,maximize,close`.
/// The app always draws its controls on the right, so only the set of buttons matters.
#[cfg(any(target_os = "linux", test))]
pub fn parse_button_layout(layout: &str) -> Option<WindowButtons> {
    let layout = layout.trim().trim_matches(['\'', '"']);
    if !layout.contains(':') {
        return None;
    }
    let names: Vec<&str> = layout.split([':', ',']).map(str::trim).collect();
    Some(WindowButtons {
        minimize: names.contains(&"minimize"),
        maximize: names.contains(&"maximize"),
        close: names.contains(&"close"),
    })
}

/// Reads the desktop's button layout (Linux), falling back to all three buttons.
pub fn desktop_buttons() -> WindowButtons {
    #[cfg(target_os = "linux")]
    {
        let output = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.wm.preferences", "button-layout"])
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(output) = output
            && output.status.success()
            && let Some(buttons) = parse_button_layout(&String::from_utf8_lossy(&output.stdout))
        {
            return buttons;
        }
    }
    WindowButtons::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts() {
        assert_eq!(
            parse_button_layout("':close'\n"),
            Some(WindowButtons {
                minimize: false,
                maximize: false,
                close: true
            })
        );
        assert_eq!(
            parse_button_layout("'appmenu:minimize,maximize,close'"),
            Some(WindowButtons::default())
        );
        assert_eq!(
            parse_button_layout("close,maximize:"),
            Some(WindowButtons {
                minimize: false,
                maximize: true,
                close: true
            })
        );
        assert_eq!(parse_button_layout(""), None);
    }
}
