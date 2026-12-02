use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use url::Url;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/hiez1337/dnsplane/releases/latest";
pub const ALLOWED_RELEASE_URL_PREFIX: &str = "https://github.com/hiez1337/dnsplane/";
const ALLOWED_EXTERNAL_REPO_ROOTS: &[&str] = &[
    "https://github.com/hiez1337/dnsplane",
    "https://github.com/pingdotgg/t3code",
];
const MAX_UPDATE_ARCHIVE_BYTES: u64 = 100 * 1024 * 1024;
const ALLOWED_ARCHIVE_FILES: &[&str] = &["dnsplane.exe", "README.md", "README.en.md", "LICENSE"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub published_at: Option<String>,
    pub notes_excerpt: Option<String>,
    pub release_notes: Option<String>,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub status: String,
    pub version: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedUpdateInfo {
    pub version: String,
    pub sha256: String,
    pub staged_dir: String,
    pub staged_exe_path: String,
    pub zip_path: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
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

fn parse_github_https_url(raw: &str) -> Result<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("Release URL cannot be empty or contain whitespace");
    }
    let parsed = Url::parse(trimmed).with_context(|| format!("Invalid release URL '{trimmed}'"))?;
    if parsed.scheme() != "https" {
        bail!("Release URL must use https://");
    }
    if parsed.host_str() != Some("github.com")
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        bail!("Release URL must point directly to https://github.com");
    }
    Ok(parsed)
}

/// Validates that an external GitHub URL belongs to an allowlisted repository
/// (`https://github.com/hiez1337/dnsplane` or `https://github.com/pingdotgg/t3code`),
/// normalizing dot-segments via `Url::parse` so `/../../` path traversal cannot escape.
pub fn validate_release_url(raw: &str) -> Result<String> {
    let parsed = parse_github_https_url(raw)?;
    let normalized = parsed.as_str();
    let allowed = ALLOWED_EXTERNAL_REPO_ROOTS.iter().any(|root| {
        normalized == *root
            || normalized
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
    });
    if !allowed {
        bail!(
            "Release URL must belong to https://github.com/hiez1337/dnsplane or https://github.com/pingdotgg/t3code"
        );
    }
    Ok(normalized.to_string())
}

/// Strictly validates that a release/download URL belongs to `https://github.com/hiez1337/dnsplane/`.
pub fn validate_dnsplane_release_url(raw: &str) -> Result<String> {
    let parsed = parse_github_https_url(raw)?;
    let normalized = parsed.as_str();
    if !normalized.starts_with(ALLOWED_RELEASE_URL_PREFIX) {
        bail!("Release URL must start with {ALLOWED_RELEASE_URL_PREFIX}");
    }
    Ok(normalized.to_string())
}

/// Validates that a single filename or directory component cannot traverse paths or escape `updates_root`.
pub fn validate_update_path_component(raw: &str, field: &str) -> Result<()> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.chars().any(|c| c.is_control())
    {
        bail!("Unsafe {field} path component: '{raw}'");
    }
    Ok(())
}

/// Validates that a release version string is both a valid semver tuple and a safe path component.
pub fn validate_update_version(raw: &str) -> Result<()> {
    validate_update_path_component(raw, "version")?;
    if parse_semver_tuple(raw).is_none() {
        bail!("Invalid release version '{raw}'");
    }
    Ok(())
}

fn extract_notes_excerpt(body: &str) -> Option<String> {
    let cleaned_lines: Vec<String> = body
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with('#')
                && !line.starts_with("---")
                && !line.starts_with("**Full Changelog**:")
                && !line.starts_with("Full Changelog:")
        })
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

/// Cleans GitHub release Markdown while keeping headings, bullets, bold, and code spans intact.
pub fn clean_release_notes(body: &str) -> Option<String> {
    let normalized = body.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.starts_with("**Full Changelog**:") && !trimmed.starts_with("Full Changelog:")
        })
        .collect();

    let joined = lines.join("\n").trim().to_string();
    if joined.is_empty() {
        return None;
    }

    if joined.chars().count() > 4000 {
        let truncated: String = joined.chars().take(4000).collect();
        Some(format!("{}…", truncated.trim_end()))
    } else {
        Some(joined)
    }
}

/// Parses a `SHA256SUMS.txt` manifest and returns the lowercase 64-char hex digest for `expected_filename`.
pub fn parse_sha256sums(content: &str, expected_filename: &str) -> Option<String> {
    let target = expected_filename.trim();
    if target.is_empty() {
        return None;
    }
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let rest = parts
            .next()?
            .trim()
            .trim_start_matches('*')
            .trim_start_matches("./");
        if hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
            && rest.eq_ignore_ascii_case(target)
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Safely extracts an update ZIP into `dest_dir`, rejecting path traversal and oversize entries.
pub fn extract_verified_update_zip(zip_path: &Path, dest_dir: &Path) -> Result<PathBuf> {
    if dest_dir.exists() {
        fs::remove_dir_all(dest_dir)
            .with_context(|| format!("failed to clear staged directory {}", dest_dir.display()))?;
    }
    fs::create_dir_all(dest_dir)
        .with_context(|| format!("failed to create staged directory {}", dest_dir.display()))?;

    let file =
        File::open(zip_path).with_context(|| format!("failed to open {}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .with_context(|| format!("invalid update zip archive {}", zip_path.display()))?;

    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .with_context(|| format!("failed to read zip entry #{idx}"))?;
        let raw_name = entry.name().to_string();

        if raw_name.contains("..") || raw_name.starts_with('/') || raw_name.starts_with('\\') {
            bail!("Refusing zip archive with unsafe entry path: {raw_name}");
        }
        if entry.is_dir() {
            continue;
        }
        if raw_name.contains('/') || raw_name.contains('\\') {
            continue;
        }
        let Some(&canonical_name) = ALLOWED_ARCHIVE_FILES
            .iter()
            .find(|allowed| allowed.eq_ignore_ascii_case(&raw_name))
        else {
            continue;
        };
        if entry.size() > MAX_UPDATE_ARCHIVE_BYTES {
            bail!("Update archive entry '{canonical_name}' exceeds size limit");
        }

        let out_path = dest_dir.join(canonical_name);
        let mut out_file = File::create(&out_path)
            .with_context(|| format!("failed to create {}", out_path.display()))?;
        let copied = std::io::copy(&mut entry.take(MAX_UPDATE_ARCHIVE_BYTES + 1), &mut out_file)
            .with_context(|| format!("failed to extract {canonical_name}"))?;
        if copied > MAX_UPDATE_ARCHIVE_BYTES {
            bail!("Extracted entry '{canonical_name}' exceeded size limit");
        }
        out_file.flush()?;
    }

    let exe_path = dest_dir.join("dnsplane.exe");
    let meta = fs::metadata(&exe_path)
        .with_context(|| "Update archive did not contain dnsplane.exe".to_string())?;
    if !meta.is_file() || meta.len() == 0 {
        bail!("Extracted dnsplane.exe is missing or empty");
    }
    Ok(exe_path)
}

/// Fetches the latest stable GitHub Release for DNSPlane and compares it with `current_version`.
/// Uses the default reqwest client (respects system proxy) with a 5-second timeout.
pub async fn check_github_release(current_version: &str) -> Result<ReleaseUpdateInfo> {
    let cur_clean = current_version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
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
    let release_url = validate_dnsplane_release_url(&release.html_url)?;

    let mut asset_url = None;
    let mut asset_name = None;
    let mut asset_size = None;
    let mut checksums_url = None;

    for asset in release.assets {
        if validate_update_path_component(&asset.name, "assetName").is_err() {
            continue;
        }
        let lower = asset.name.to_ascii_lowercase();
        if asset_url.is_none()
            && lower.ends_with("-windows-x64.zip")
            && let Ok(valid_url) = validate_dnsplane_release_url(&asset.browser_download_url)
        {
            asset_url = Some(valid_url);
            asset_name = Some(asset.name);
            asset_size = asset.size;
        } else if checksums_url.is_none()
            && lower == "sha256sums.txt"
            && let Ok(valid_url) = validate_dnsplane_release_url(&asset.browser_download_url)
        {
            checksums_url = Some(valid_url);
        }
    }

    let has_update =
        !release.draft && !release.prerelease && is_newer_version(&cur_clean, &release.tag_name);

    Ok(ReleaseUpdateInfo {
        current_version: cur_clean,
        latest_version: latest_clean,
        has_update,
        release_url,
        published_at: release.published_at,
        notes_excerpt: release.body.as_deref().and_then(extract_notes_excerpt),
        release_notes: release.body.as_deref().and_then(clean_release_notes),
        asset_url,
        asset_name,
        asset_size,
        checksums_url,
    })
}

fn format_sha256_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Downloads the latest Windows ZIP asset from GitHub, verifies SHA-256 against `SHA256SUMS.txt`,
/// and stages `dnsplane.exe` under `updates_root/v<version>/staged`.
pub async fn download_and_stage_update<F>(
    current_version: &str,
    updates_root: &Path,
    mut on_progress: F,
) -> Result<StagedUpdateInfo>
where
    F: FnMut(UpdateProgressEvent),
{
    let info = check_github_release(current_version).await?;
    if !info.has_update {
        bail!(
            "No newer DNSPlane release is available (current v{})",
            info.current_version
        );
    }

    validate_update_version(&info.latest_version)?;

    let asset_url = info
        .asset_url
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("Latest release has no Windows x64 ZIP asset"))?;
    let asset_url = validate_dnsplane_release_url(asset_url)?;
    let asset_name = info
        .asset_name
        .clone()
        .ok_or_else(|| anyhow::anyhow!("Latest release asset name is missing"))?;
    validate_update_path_component(&asset_name, "assetName")?;
    let checksums_url = info
        .checksums_url
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("Latest release has no SHA256SUMS.txt asset"))?;
    let checksums_url = validate_dnsplane_release_url(checksums_url)?;

    let cur_clean = current_version.trim().trim_start_matches(['v', 'V']);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent(format!("DNSPlane/{cur_clean}"))
        .build()?;

    let checksums_text = client
        .get(&checksums_url)
        .send()
        .await
        .context("Failed to download SHA256SUMS.txt")?
        .error_for_status()
        .context("GitHub returned non-200 for SHA256SUMS.txt")?
        .text()
        .await
        .context("Failed to read SHA256SUMS.txt body")?;

    let expected_sha256 = parse_sha256sums(&checksums_text, &asset_name).ok_or_else(|| {
        anyhow::anyhow!("SHA256SUMS.txt does not contain checksum for {asset_name}")
    })?;

    let version_dir = updates_root.join(format!("v{}", info.latest_version));
    fs::create_dir_all(&version_dir)
        .with_context(|| format!("failed to create {}", version_dir.display()))?;
    let zip_path = version_dir.join(&asset_name);
    let staged_dir = version_dir.join("staged");

    let mut resp = client
        .get(&asset_url)
        .send()
        .await
        .context("Failed to start update download")?
        .error_for_status()
        .context("GitHub returned non-200 for update ZIP")?;

    let total_bytes = resp.content_length().or(info.asset_size);
    if let Some(len) = total_bytes
        && len > MAX_UPDATE_ARCHIVE_BYTES
    {
        bail!("Update archive exceeds 100 MiB safety limit ({len} bytes)");
    }

    on_progress(UpdateProgressEvent {
        status: "downloading".to_string(),
        version: info.latest_version.clone(),
        downloaded_bytes: 0,
        total_bytes,
        percent: total_bytes.map(|_| 0),
        message: None,
    });

    let zip_file = File::create(&zip_path)
        .with_context(|| format!("failed to create {}", zip_path.display()))?;
    let mut writer = BufWriter::new(zip_file);
    let mut hasher = Sha256::new();
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = Instant::now();
    let mut last_percent: Option<u8> = Some(0);

    while let Some(chunk) = resp
        .chunk()
        .await
        .context("Update download stream interrupted")?
    {
        downloaded_bytes += chunk.len() as u64;
        if downloaded_bytes > MAX_UPDATE_ARCHIVE_BYTES {
            drop(writer);
            let _ = fs::remove_file(&zip_path);
            bail!("Update download exceeded 100 MiB safety limit");
        }
        writer.write_all(&chunk)?;
        hasher.update(&chunk);

        let percent = total_bytes.and_then(|total| {
            downloaded_bytes
                .saturating_mul(100)
                .checked_div(total)
                .map(|pct| pct.min(100) as u8)
        });
        let pct_jumped = match (percent, last_percent) {
            (Some(p), Some(prev)) => p >= prev.saturating_add(2),
            (Some(_), None) => true,
            _ => false,
        };
        if pct_jumped || last_emit.elapsed() >= Duration::from_millis(100) {
            last_emit = Instant::now();
            last_percent = percent;
            on_progress(UpdateProgressEvent {
                status: "downloading".to_string(),
                version: info.latest_version.clone(),
                downloaded_bytes,
                total_bytes,
                percent,
                message: None,
            });
        }
    }
    writer.flush()?;
    drop(writer);

    on_progress(UpdateProgressEvent {
        status: "verifying".to_string(),
        version: info.latest_version.clone(),
        downloaded_bytes,
        total_bytes: total_bytes.or(Some(downloaded_bytes)),
        percent: Some(100),
        message: None,
    });

    let actual_sha256 = format_sha256_hex(&hasher.finalize());
    if actual_sha256 != expected_sha256 {
        let _ = fs::remove_file(&zip_path);
        bail!(
            "SHA-256 verification failed for {asset_name}: expected {expected_sha256}, got {actual_sha256}"
        );
    }

    on_progress(UpdateProgressEvent {
        status: "extracting".to_string(),
        version: info.latest_version.clone(),
        downloaded_bytes,
        total_bytes: total_bytes.or(Some(downloaded_bytes)),
        percent: Some(100),
        message: None,
    });

    let zip_for_extract = zip_path.clone();
    let staged_for_extract = staged_dir.clone();
    let staged_exe_path = tokio::task::spawn_blocking(move || {
        extract_verified_update_zip(&zip_for_extract, &staged_for_extract)
    })
    .await
    .context("Update extraction worker panicked")??;

    on_progress(UpdateProgressEvent {
        status: "downloaded".to_string(),
        version: info.latest_version.clone(),
        downloaded_bytes,
        total_bytes: total_bytes.or(Some(downloaded_bytes)),
        percent: Some(100),
        message: None,
    });

    Ok(StagedUpdateInfo {
        version: info.latest_version,
        sha256: actual_sha256,
        staged_dir: staged_dir.to_string_lossy().into_owned(),
        staged_exe_path: staged_exe_path.to_string_lossy().into_owned(),
        zip_path: zip_path.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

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
        assert_eq!(
            validate_release_url("https://github.com/hiez1337/dnsplane").unwrap(),
            "https://github.com/hiez1337/dnsplane"
        );
        assert_eq!(
            validate_release_url("https://github.com/pingdotgg/t3code").unwrap(),
            "https://github.com/pingdotgg/t3code"
        );
        // Strict release download validator rejects non-dnsplane repos
        assert!(validate_dnsplane_release_url("https://github.com/pingdotgg/t3code").is_err());
        // Path traversal and lookalike repo names must be rejected after URL normalization
        assert!(
            validate_release_url("https://github.com/hiez1337/dnsplane/../../evil/repo").is_err()
        );
        assert!(
            validate_release_url("https://github.com/hiez1337/dnsplane-evil/releases").is_err()
        );
        assert!(validate_release_url("https://user@github.com/hiez1337/dnsplane").is_err());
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
    fn sanitizes_update_version_and_asset_path_components() {
        assert!(validate_update_version("1.2.3").is_ok());
        assert!(validate_update_version("../1.2.3").is_err());
        assert!(validate_update_version("1.2.3/../../evil").is_err());
        assert!(validate_update_version(r"1.2.3\..\evil").is_err());
        assert!(validate_update_version("not-a-semver").is_err());

        assert!(validate_update_path_component("dnsplane-v1.2.3-windows-x64.zip", "asset").is_ok());
        assert!(validate_update_path_component("../evil.zip", "asset").is_err());
        assert!(validate_update_path_component("dir/evil.zip", "asset").is_err());
        assert!(validate_update_path_component(r"dir\evil.zip", "asset").is_err());
        assert!(validate_update_path_component("C:evil.zip", "asset").is_err());
        assert!(validate_update_path_component("", "asset").is_err());
    }

    #[test]
    fn extracts_notes_excerpt_and_clean_release_notes() {
        let body = "## Что нового\n- **Очередь тостов** и `Switch`\n- Сохранение геометрии окна\n\n**Full Changelog**: https://github.com/hiez1337/dnsplane/compare/v1.0.4...v1.1.0\n";
        assert_eq!(
            extract_notes_excerpt(body).as_deref(),
            Some("Очередь тостов и Switch · Сохранение геометрии окна")
        );
        assert_eq!(
            clean_release_notes(body).as_deref(),
            Some("## Что нового\n- **Очередь тостов** и `Switch`\n- Сохранение геометрии окна")
        );
    }

    #[test]
    fn parses_sha256sums_lines_reliably() {
        let manifest = "\
694f95ff545d54c272e72fac4070674a2ec283da8ae0aebb811ba7c8c098560d  dnsplane-v1.1.1-windows-x64.zip
ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789 *./other-file.zip
12345  broken.zip
";
        assert_eq!(
            parse_sha256sums(manifest, "dnsplane-v1.1.1-windows-x64.zip").as_deref(),
            Some("694f95ff545d54c272e72fac4070674a2ec283da8ae0aebb811ba7c8c098560d")
        );
        assert_eq!(
            parse_sha256sums(manifest, "OTHER-FILE.ZIP").as_deref(),
            Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")
        );
        assert!(parse_sha256sums(manifest, "broken.zip").is_none());
        assert!(parse_sha256sums(manifest, "missing.zip").is_none());
    }

    #[test]
    fn extract_verified_update_zip_validates_contents_and_rejects_traversal() {
        let dir = tempdir().unwrap();

        // 1. Valid ZIP archive
        let valid_zip = dir.path().join("valid.zip");
        {
            let f = File::create(&valid_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("dnsplane.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"MZ-fake-binary").unwrap();
            zw.start_file("README.md", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"# DNSPlane").unwrap();
            zw.start_file("ignored.txt", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"ignore me").unwrap();
            zw.finish().unwrap();
        }
        let staged = dir.path().join("staged-ok");
        let exe = extract_verified_update_zip(&valid_zip, &staged).unwrap();
        assert_eq!(exe, staged.join("dnsplane.exe"));
        assert!(staged.join("README.md").is_file());
        assert!(!staged.join("ignored.txt").exists());

        // 2. Archive missing dnsplane.exe
        let missing_exe_zip = dir.path().join("missing-exe.zip");
        {
            let f = File::create(&missing_exe_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("README.md", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"# Only readme").unwrap();
            zw.finish().unwrap();
        }
        assert!(
            extract_verified_update_zip(&missing_exe_zip, &dir.path().join("staged-missing"))
                .is_err()
        );

        // 3. Archive with path traversal
        let traversal_zip = dir.path().join("traversal.zip");
        {
            let f = File::create(&traversal_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("../evil.exe", SimpleFileOptions::default())
                .unwrap();
            zw.write_all(b"evil").unwrap();
            zw.finish().unwrap();
        }
        assert!(
            extract_verified_update_zip(&traversal_zip, &dir.path().join("staged-evil")).is_err()
        );
    }
}
