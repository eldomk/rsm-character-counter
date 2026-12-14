// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Persistent settings, stored as JSON like the legacy version.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    Auto,
}

/// UI language: follow the system, or chosen in the Tool menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "en")]
    English,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub language: Language,
    /// Rounded window corners (Tool menu); square while maximized.
    #[serde(default = "default_true")]
    pub rounded_corners: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_clipboard_warning: bool,
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            language: Language::default(),
            rounded_corners: true,
            hide_clipboard_warning: false,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    Some(
        dirs::config_dir()?
            .join("CharacterCounter")
            .join("CharacterCounterData.json"),
    )
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(data) => serde_json::from_str(&data).unwrap_or_else(|e| {
                eprintln!("Failed to read settings, using defaults: {e}");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(path) = settings_path() else { return };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
            std::fs::write(&path, json)
        })();
        if let Err(e) = result {
            eprintln!("Failed to save settings: {e}");
        }
    }
}
