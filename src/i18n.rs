// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! UI language: Japanese on Japanese systems, English everywhere else.
//!
//! Slint text uses `@tr()` with the bundled `lang/ja` translation; text built in Rust
//! (dialogs, toasts) picks its language with [`tr`].

use std::sync::atomic::{AtomicBool, Ordering};

use crate::settings::Language;

static JAPANESE: AtomicBool = AtomicBool::new(false);

/// Whether the system UI language is Japanese.
pub fn system_is_japanese() -> bool {
    sys_locale::get_locales()
        .next()
        .is_some_and(|l| is_japanese_locale(&l))
}

fn is_japanese_locale(locale: &str) -> bool {
    let lang = locale.split(['-', '_', '.', '@']).next().unwrap_or("");
    lang.eq_ignore_ascii_case("ja")
}

/// Resolves the setting to the language actually shown.
pub fn resolve(setting: Language) -> bool {
    match setting {
        Language::Auto => system_is_japanese(),
        Language::Japanese => true,
        Language::English => false,
    }
}

/// Switches the UI language. Call after the Slint window has been created.
pub fn apply(setting: Language) -> bool {
    let japanese = resolve(setting);
    JAPANESE.store(japanese, Ordering::Relaxed);
    if let Err(e) = slint::select_bundled_translation(if japanese { "ja" } else { "" }) {
        eprintln!("Failed to select translation: {e}");
    }
    japanese
}

pub fn is_japanese() -> bool {
    JAPANESE.load(Ordering::Relaxed)
}

/// Picks the Japanese or English text for the current language.
pub fn tr<'a>(ja: &'a str, en: &'a str) -> &'a str {
    if is_japanese() { ja } else { en }
}

/// The application name in the current language.
pub fn app_name() -> &'static str {
    tr("RSM文字数カウンター", "RSM Character Counter")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_locales() {
        for l in ["ja", "ja-JP", "ja_JP.UTF-8", "JA-jp"] {
            assert!(is_japanese_locale(l), "{l}");
        }
        for l in ["en-US", "C", "", "jav", "zh-Hans"] {
            assert!(!is_japanese_locale(l), "{l}");
        }
    }
}
