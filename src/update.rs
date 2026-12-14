// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Update check against GitHub releases, and auto-update through cargo-packager-updater.
//!
//! The newest release (prereleases included) is found through the GitHub API. Its
//! `latest.json` (made by `packaging/make-latest-json.sh`) names the installer (Windows),
//! AppImage (Linux) or archived .app (macOS) and its signature, checked against the
//! public key in `packaging/updater.pub`.

use cargo_packager_updater::{Config, Update, UpdaterBuilder, semver::Version};
use std::time::Duration;

/// All releases, newest first. `/releases/latest` is not used: it skips prereleases.
const RELEASES_API: &str =
    "https://api.github.com/repos/eldomk/rsm-character-counter/releases?per_page=30";
const RELEASES_PAGE: &str = "https://github.com/eldomk/rsm-character-counter/releases";
/// Update manifest of one release; `{tag}` is its tag. `/releases/latest/download/` is
/// not used: like `/releases/latest`, it skips prereleases.
const MANIFEST_URL: &str =
    "https://github.com/eldomk/rsm-character-counter/releases/download/{tag}/latest.json";
/// Public key (minisign, from `cargo packager signer generate`) the updates are signed
/// with. Empty: no auto-update, only the download page is offered.
const UPDATER_PUBKEY: &str = include_str!("../packaging/updater.pub");

pub struct Release {
    pub version: String,
    pub url: String,
    /// Set when this release can be downloaded and installed from the app.
    pub update: Option<Box<Update>>,
}

pub enum UpdateStatus {
    Available(Release),
    UpToDate,
}

/// Numeric part of a version plus whether it has a pre-release suffix ("2.1.0-beta.1").
fn parse_version(v: &str) -> (Vec<u64>, bool) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split('+').next().unwrap_or(v); // build metadata does not count
    let (core, pre) = match v.split_once('-') {
        Some((core, pre)) => (core, !pre.is_empty()),
        None => (v, false),
    };
    let numbers = core
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect();
    (numbers, pre)
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ((a, a_pre), (b, b_pre)) = (parse_version(a), parse_version(b));
    let len = a.len().max(b.len());
    let pad = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    for i in 0..len {
        match pad(&a, i).cmp(&pad(&b, i)) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    // A pre-release comes before the release of the same number (2.1.0-beta < 2.1.0).
    b_pre.cmp(&a_pre)
}

fn is_newer(latest: &str, current: &str) -> bool {
    compare_versions(latest, current) == std::cmp::Ordering::Greater
}

/// The highest published version (prereleases included, drafts skipped): (tag, page URL).
fn newest_release(releases: &serde_json::Value) -> Option<(&str, &str)> {
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            Some((tag, r["html_url"].as_str().unwrap_or(RELEASES_PAGE)))
        })
        .max_by(|a, b| compare_versions(a.0, b.0))
}

/// Blocking: call from a background thread.
pub fn check() -> Result<UpdateStatus, String> {
    let json: serde_json::Value = ureq::get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "rsm-character-counter")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    if !json.is_array() {
        return Err(crate::i18n::tr(
            "リリース情報を取得できませんでした",
            "Could not read the release information",
        )
        .to_string());
    }
    match newest_release(&json) {
        Some((tag, url)) if is_newer(tag, env!("CARGO_PKG_VERSION")) => {
            Ok(UpdateStatus::Available(Release {
                version: tag.trim_start_matches(['v', 'V']).to_string(),
                url: url.to_string(),
                update: installable_update(tag).map(Box::new),
            }))
        }
        _ => Ok(UpdateStatus::UpToDate),
    }
}

/// Whether this copy can replace itself: the Windows installer can always be run again,
/// on Linux only an AppImage can be swapped and on macOS only an installed .app (not a
/// build run from elsewhere).
fn can_self_update() -> bool {
    if cfg!(windows) {
        true
    } else if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE").is_some()
    } else if cfg!(target_os = "macos") {
        macos_app_bundle().is_some()
    } else {
        false
    }
}

/// macOS: the .app this copy runs from, if it can be replaced. Not when run straight
/// from the disk image (read-only) or from the read-only copy macOS makes of an app it
/// has not let out of quarantine yet (App Translocation).
pub fn macos_app_bundle() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos_dir = exe.parent()?;
    let bundle = macos_dir.parent()?.parent()?;
    let in_bundle = macos_dir.ends_with("Contents/MacOS")
        && bundle
            .extension()
            .is_some_and(|extension| extension == "app");
    let path = bundle.to_string_lossy();
    if !in_bundle || path.starts_with("/Volumes/") || path.contains("/AppTranslocation/") {
        return None;
    }
    Some(bundle.to_path_buf())
}

/// The update described by the `latest.json` of release `tag`, if this copy can install
/// it. Any failure only means falling back to the download page.
fn installable_update(tag: &str) -> Option<Update> {
    let pubkey = UPDATER_PUBKEY.trim();
    if pubkey.is_empty() || !can_self_update() {
        return None;
    }
    let endpoint = MANIFEST_URL.replace("{tag}", tag).parse().ok()?;
    let config = Config {
        endpoints: vec![endpoint],
        pubkey: pubkey.to_string(),
        // Passive (the default): the installer shows only its progress bar, then starts
        // the app again.
        windows: None,
    };
    let current = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    let checked = UpdaterBuilder::new(current, config)
        .timeout(Duration::from_secs(60))
        .build()
        .and_then(|updater| updater.check());
    match checked {
        Ok(update) => update,
        Err(e) => {
            eprintln!("Auto-update not available for {tag}: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_newer, newest_release};

    #[test]
    fn version_compare() {
        assert!(is_newer("v1.2.0", "1.1.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("v1.1.2", "1.1.2"));
        assert!(!is_newer("1.0.0", "1.1.0"));
        assert!(is_newer("v2.1.0-beta.1", "2.0.0"));
        assert!(is_newer("v2.1.0", "2.1.0-beta.1"));
        assert!(!is_newer("v2.1.0-beta.1", "2.1.0"));
        assert!(!is_newer("v2.0.0+build.5", "2.0.0"));
    }

    #[test]
    fn picks_newest_release_including_prereleases() {
        let releases = serde_json::json!([
            { "tag_name": "v2.0.0", "html_url": "u200", "draft": false, "prerelease": false },
            { "tag_name": "v2.2.0", "html_url": "u220", "draft": true, "prerelease": false },
            { "tag_name": "v2.1.0-beta.1", "html_url": "u210b", "draft": false, "prerelease": true },
        ]);
        assert_eq!(newest_release(&releases), Some(("v2.1.0-beta.1", "u210b")));
        assert_eq!(newest_release(&serde_json::json!([])), None);
    }
}
