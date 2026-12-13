// Character Counter - A simple tool to count characters copied to the clipboard.
// Copyright (C) 2025 eldomk
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Update check against GitHub releases.

const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/eldomk/rsm-character-counter/releases/latest";

pub struct Release {
    pub version: String,
    pub url: String,
}

pub enum UpdateStatus {
    Available(Release),
    UpToDate,
}

fn parse_version(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map_while(|part| part.parse().ok())
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parse_version(latest), parse_version(current));
    let len = a.len().max(b.len());
    let pad = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    for i in 0..len {
        match pad(&a, i).cmp(&pad(&b, i)) {
            std::cmp::Ordering::Greater => return true,
            std::cmp::Ordering::Less => return false,
            std::cmp::Ordering::Equal => {}
        }
    }
    false
}

/// Blocking: call from a background thread.
pub fn check() -> Result<UpdateStatus, String> {
    let json: serde_json::Value = ureq::get(LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "rsm-character-counter")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_json()
        .map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or(crate::i18n::tr(
        "リリース情報を取得できませんでした",
        "Could not read the release information",
    ))?;
    let url = json["html_url"]
        .as_str()
        .unwrap_or("https://github.com/eldomk/rsm-character-counter/releases");
    if is_newer(tag, env!("CARGO_PKG_VERSION")) {
        Ok(UpdateStatus::Available(Release {
            version: tag.trim_start_matches(['v', 'V']).to_string(),
            url: url.to_string(),
        }))
    } else {
        Ok(UpdateStatus::UpToDate)
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn version_compare() {
        assert!(is_newer("v1.2.0", "1.1.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("v1.1.2", "1.1.2"));
        assert!(!is_newer("1.0.0", "1.1.0"));
    }
}
