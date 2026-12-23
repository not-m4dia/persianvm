// PersianVM — checking GitHub releases for newer PersianVM versions.

use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const RELEASES_API: &str = "https://api.github.com/repos/not-m4dia/persianvm/releases/latest";

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseInfo {
    #[serde(default)]
    pub tag_name: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

fn version_tuple(value: &str) -> Vec<u32> {
    value
        .split('.')
        .map(|part| part.trim().parse::<u32>().unwrap_or(0))
        .collect()
}

/// Extract a dotted numeric version like "1.0" or "0.2.5" from a tag or
/// release name such as "Release" / "BETA V1.0" / "v0.3.0".
fn extract_version(candidate: &str) -> Option<String> {
    let mut best: Option<String> = None;
    let mut current = String::new();
    let mut consider = |run: &str| {
        let trimmed = run.trim_matches('.');
        if trimmed.contains('.') && trimmed.chars().all(|c| c.is_ascii_digit() || c == '.') {
            let longer = best
                .as_ref()
                .map(|existing| trimmed.len() > existing.len())
                .unwrap_or(true);
            if longer {
                best = Some(trimmed.to_owned());
            }
        }
    };
    for character in candidate.chars() {
        if character.is_ascii_digit() || character == '.' {
            current.push(character);
        } else {
            consider(&current);
            current.clear();
        }
    }
    consider(&current);
    best
}

fn compare_versions(left: &[u32], right: &[u32]) -> std::cmp::Ordering {
    let length = left.len().max(right.len());
    for index in 0..length {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        if a != b {
            return a.cmp(&b);
        }
    }
    std::cmp::Ordering::Equal
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Fetch the latest release and build the update-report payload consumed by
/// the frontend. Network failures become a state:"error" report, never a panic.
pub fn check_for_update() -> serde_json::Value {
    let current = env!("CARGO_PKG_VERSION");

    let client_result = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("PersianVM/", env!("CARGO_PKG_VERSION")))
        .default_headers({
            use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, USER_AGENT};
            let mut headers = HeaderMap::new();
            headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
            headers.insert(USER_AGENT, HeaderValue::from_static("PersianVM"));
            headers
        })
        .build();

    let release: Result<ReleaseInfo, String> = (|| {
        let client = client_result.map_err(|e| format!("ساخت اتصال ناموفق بود: {e}"))?;
        let response = client
            .get(RELEASES_API)
            .send()
            .and_then(|response| response.error_for_status())
            .map_err(|e| format!("دریافت اطلاعات ریلیز ناموفق بود: {e}"))?;
        response
            .json::<ReleaseInfo>()
            .map_err(|e| format!("پاسخ گیت‌هاب معتبر نبود: {e}"))
    })();

    match release {
        Ok(release) => {
            let latest = extract_version(&release.tag_name)
                .or_else(|| extract_version(&release.name))
                .unwrap_or_else(|| "0".to_owned());
            let has_update =
                compare_versions(&version_tuple(&latest), &version_tuple(current)) == std::cmp::Ordering::Greater;
            let assets: Vec<serde_json::Value> = release
                .assets
                .iter()
                .map(|asset| serde_json::json!({"name": asset.name, "url": asset.download_url}))
                .collect();
            serde_json::json!({
                "state": "ok",
                "checked_at": now_unix(),
                "current_version": current,
                "latest_version": latest,
                "release_name": release.name,
                "published_at": release.published_at,
                "has_update": has_update,
                "notes": release.body,
                "url": if release.html_url.is_empty() { crate::config::RELEASES_PAGE.to_owned() } else { release.html_url },
                "assets": assets,
            })
        }
        Err(error) => serde_json::json!({
            "state": "error",
            "checked_at": now_unix(),
            "current_version": current,
            "message": error,
            "url": crate::config::RELEASES_PAGE,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_version_from_release_name() {
        assert_eq!(extract_version("Release"), None);
        assert_eq!(extract_version("BETA V1.0"), Some("1.0".to_owned()));
        assert_eq!(extract_version("v0.2.5"), Some("0.2.5".to_owned()));
        assert_eq!(extract_version("release-1.2.10-final"), Some("1.2.10".to_owned()));
    }

    #[test]
    fn compares_versions() {
        assert_eq!(
            compare_versions(&version_tuple("1.0"), &version_tuple("0.2.0")),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_versions(&version_tuple("0.2.0"), &version_tuple("0.2.0")),
            std::cmp::Ordering::Equal
        );
        assert_eq!(
            compare_versions(&version_tuple("0.1.9"), &version_tuple("0.2")),
            std::cmp::Ordering::Less
        );
    }
}
