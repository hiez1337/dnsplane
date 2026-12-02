use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use url::Url;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/hiez1337/dnsplane/releases/latest";
pub const ALLOWED_RELEASE_URL_PREFIX: &str = "https://github.com/hiez1337/dnsplane/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub published_at: Option<String>,
    pub notes_excerpt: Option<String>,
    pub asset_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubReleaseResponse {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

/// Parses a semver version (`v1.2.3` or `1.2.3-rc.1+build`) into `(major, minor, patch)`.
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn has_prerelease_suffix(raw: &str) -> bool {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    trimmed.contains('-')
}

/// Returns true only when `candidate` is a non-prerelease version strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    if has_prerelease_suffix(candidate) {
        return false;
    }
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Validates that an update release or download URL belongs to `https://github.com/hiez1337/dnsplane/`.
pub fn validate_release_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("Release URL cannot be empty or contain whitespace");
    }
    let parsed = Url::parse(trimmed).with_context(|| format!("Invalid release URL '{trimmed}'"))?;
    if parsed.scheme() != "https" {
        bail!("Release URL must use https://");
    }
    if !trimmed.starts_with(ALLOWED_RELEASE_URL_PREFIX) {
        bail!("Release URL must start with {ALLOWED_RELEASE_URL_PREFIX}");
    }
    Ok(trimmed.to_string())
}

fn extract_notes_excerpt(body: &str) -> Option<String> {
    let cleaned_lines: Vec<String> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("---"))
        .map(|line| {
            line.trim_start_matches(['-', '*', ' '])
                .replace("**", "")
                .replace('`', "")
        })
        .collect();
    if cleaned_lines.is_empty() {
        return None;
    }
    let joined = cleaned_lines.join(" · ");
    let excerpt: String = joined.chars().take(280).collect();
    if joined.chars().count() > 280 {
        Some(format!("{}…", excerpt.trim_end()))
    } else {
        Some(excerpt)
    }
}

/// Fetches the latest stable GitHub Release for DNSPlane and compares it with `current_version`.
/// Uses the default reqwest client (respects system proxy) with a 5-second timeout.
pub async fn check_github_release(current_version: &str) -> Result<ReleaseUpdateInfo> {
    let cur_clean = current_version.trim().trim_start_matches(['v', 'V']).to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .user_agent(format!("DNSPlane/{cur_clean}"))
        .build()?;

    let resp = client
        .get(GITHUB_LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("GitHub release check request failed")?
        .error_for_status()
        .context("GitHub release API returned non-200 status")?;

    let release: GithubReleaseResponse = resp
        .json()
        .await
        .context("Could not parse GitHub release JSON")?;

    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let release_url = validate_release_url(&release.html_url)?;
    let asset_url = release
        .assets
        .into_iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with("-windows-x64.zip"))
        .and_then(|a| validate_release_url(&a.browser_download_url).ok());

    let has_update =
        !release.draft && !release.prerelease && is_newer_version(&cur_clean, &release.tag_name);

    Ok(ReleaseUpdateInfo {
        current_version: cur_clean,
        latest_version: latest_clean,
        has_update,
        release_url,
        published_at: release.published_at,
        notes_excerpt: release.body.as_deref().and_then(extract_notes_excerpt),
        asset_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_multi_digit_and_prereleases() {
        assert_eq!(parse_semver_tuple("v1.0.4"), Some((1, 0, 4)));
        assert_eq!(parse_semver_tuple("1.10.2"), Some((1, 10, 2)));
        assert_eq!(parse_semver_tuple("1.2"), None);

        assert!(is_newer_version("1.0.4", "v1.0.10"));
        assert!(is_newer_version("1.0.4", "v1.1.0"));
        assert!(!is_newer_version("1.1.0", "v1.1.0"));
        assert!(!is_newer_version("1.1.0", "v1.0.4"));
        assert!(!is_newer_version("1.0.4", "v1.1.0-beta.1"));
    }

    #[test]
    fn validates_only_dnsplane_github_release_urls() {
        assert!(
            validate_release_url("https://github.com/hiez1337/dnsplane/releases/tag/v1.1.0")
                .is_ok()
        );
        assert!(validate_release_url("https://evil.example.com/dnsplane.zip").is_err());
        assert!(
            validate_release_url("http://github.com/hiez1337/dnsplane/releases/tag/v1.1.0")
                .is_err()
        );
        assert!(
            validate_release_url("https://github.com/hiez1337/dnsplane/releases/tag/v1.1.0 extra")
                .is_err()
        );
    }

    #[test]
    fn extracts_notes_excerpt_cleanly() {
        let body = "## Что нового\n- **Очередь тостов** и `Switch`\n- Сохранение геометрии окна\n";
        assert_eq!(
            extract_notes_excerpt(body).as_deref(),
            Some("Очередь тостов и Switch · Сохранение геометрии окна")
        );
    }
}
