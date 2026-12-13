// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Update check against GitHub releases.

/// All releases, newest first. `/releases/latest` is not used: it skips prereleases.
const RELEASES_API: &str =
    "https://api.github.com/repos/eldomk/rsm-character-counter/releases?per_page=30";
const RELEASES_PAGE: &str = "https://github.com/eldomk/rsm-character-counter/releases";

pub struct Release {
    pub version: String,
    pub url: String,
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
            }))
        }
        _ => Ok(UpdateStatus::UpToDate),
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
