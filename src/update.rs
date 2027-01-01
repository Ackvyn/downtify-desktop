//! GitHub Releases update check and AppImage self-update.
//!
//! The app checks `Ackvyn/downtify-desktop` releases. The Linux AppImage build
//! can download the newest AppImage, verify its `.sha256` checksum and replace
//! the running AppImage file. The new version starts on the next launch.
//! A clean HTTP client is used here so server tokens never go to GitHub.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use ureq::Agent;

pub const REPO: &str = "Ackvyn/downtify-desktop";
pub const RELEASES_URL: &str =
    "https://api.github.com/repos/Ackvyn/downtify-desktop/releases?per_page=25";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const USER_AGENT: &str = "Downtify-Desktop";

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub name: String,
    pub notes: String,
    pub html_url: String,
    pub published_at: String,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    pub fn appimage_asset(&self) -> Option<&ReleaseAsset> {
        self.assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
    }

    pub fn checksum_asset(&self, asset: &ReleaseAsset) -> Option<&ReleaseAsset> {
        let wanted = format!("{}.sha256", asset.name);
        self.assets
            .iter()
            .find(|a| a.name == wanted)
            .or_else(|| self.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".appimage.sha256")))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    is_pre: bool,
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| match (self.is_pre, other.is_pre) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => std::cmp::Ordering::Equal,
            })
    }
}

impl PartialOrd for ParsedVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let core = trimmed.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().unwrap_or(0);
    let patch = parts.next().unwrap_or("0").parse().unwrap_or(0);
    Some(ParsedVersion {
        major,
        minor,
        patch,
        is_pre: trimmed.contains('-'),
    })
}

/// True when `candidate` is a newer release tag than `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let Some(c) = parse_version(candidate) else {
        return false;
    };
    let Some(cur) = parse_version(current) else {
        return false;
    };
    c > cur
}

fn agent() -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn get_text(agent: &Agent, url: &str) -> Result<(u16, String), String> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Could not reach GitHub: {e}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| format!("Could not read the GitHub answer: {e}"))?;
    Ok((status, text))
}

/// Reads all releases from GitHub, newest first. Drafts are skipped.
pub fn fetch_releases() -> Result<Vec<ReleaseInfo>, String> {
    let agent = agent();
    let (status, text) = get_text(&agent, RELEASES_URL)?;
    if !(200..300).contains(&status) {
        return Err(match status {
            403 | 429 => "GitHub refused the update check (rate limit). Try again later.".into(),
            404 => "The update releases page was not found.".into(),
            code => format!("GitHub answered with HTTP {code}."),
        });
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("GitHub sent invalid release data: {e}"))?;
    Ok(parse_releases(&value))
}

pub fn parse_releases(value: &Value) -> Vec<ReleaseInfo> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(parse_release).collect())
        .unwrap_or_default()
}

pub fn parse_release(value: &Value) -> Option<ReleaseInfo> {
    if value.get("draft").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let tag_name = value
        .get("tag_name")
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    if tag_name.is_empty() {
        return None;
    }
    let version = tag_name.trim_start_matches(['v', 'V']).to_string();
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let notes = value
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let html_url = value
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let published_at = value
        .get("published_at")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let prerelease = value
        .get("prerelease")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let assets = value
        .get("assets")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let name = item.get("name").and_then(Value::as_str)?.to_string();
                    let url = item
                        .get("browser_download_url")
                        .and_then(Value::as_str)?
                        .to_string();
                    let size = item.get("size").and_then(Value::as_u64).unwrap_or(0);
                    Some(ReleaseAsset { name, url, size })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(ReleaseInfo {
        tag_name,
        version,
        name,
        notes,
        html_url,
        published_at,
        prerelease,
        assets,
    })
}

/// Returns the newest published release that has a newer version and an AppImage asset.
pub fn fetch_available_release(current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let releases = fetch_releases()?;
    Ok(releases
        .into_iter()
        .find(|r| r.appimage_asset().is_some() && is_newer(&r.tag_name, current_version)))
}

fn parse_checksum(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    if token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

#[cfg(test)]
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn fetch_checksum(agent: &Agent, release: &ReleaseInfo, asset: &ReleaseAsset) -> Result<Option<String>, String> {
    let Some(checksum_asset) = release.checksum_asset(asset) else {
        return Ok(None);
    };
    let (status, text) = get_text(agent, &checksum_asset.url)?;
    if !(200..300).contains(&status) {
        return Err(format!("Could not download the update checksum (HTTP {status})."));
    }
    let parsed = parse_checksum(&text)
        .ok_or_else(|| "The update checksum file is not valid.".to_string())?;
    Ok(Some(parsed))
}

/// Downloads the newest AppImage and replaces `target`. Progress is -1.0 when
/// the total size is unknown, otherwise 0.0..=1.0.
pub fn download_and_install_appimage(
    release: &ReleaseInfo,
    target: &Path,
    mut progress: impl FnMut(f32),
) -> Result<(), String> {
    let asset = release
        .appimage_asset()
        .ok_or_else(|| format!("No AppImage is attached to {}.", release.tag_name))?;
    let parent = target
        .parent()
        .ok_or_else(|| "Could not find the AppImage folder.".to_string())?;
    if !parent.is_dir() {
        return Err("The AppImage folder does not exist.".into());
    }
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "downtify-desktop.AppImage".into());
    let temp = parent.join(format!(".{file_name}.download"));
    let _ = std::fs::remove_file(&temp);

    let result = (|| {
        let agent = agent();
        let expected = fetch_checksum(&agent, release, asset)?;

        let mut resp = agent
            .get(&asset.url)
            .header("User-Agent", USER_AGENT)
            .call()
            .map_err(|e| format!("Could not start the download: {e}"))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(format!("The update download failed (HTTP {status})."));
        }
        let content_length = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let total = if asset.size > 0 {
            Some(asset.size)
        } else {
            content_length
        };

        let mut file = std::fs::File::create(&temp)
            .map_err(|e| format!("Could not write to the AppImage folder: {e}"))?;
        let mut reader = resp.body_mut().as_reader();
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut downloaded = 0u64;
        let mut last_pct = -1i32;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("The update download stopped: {e}"))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])
                .map_err(|e| format!("Could not write the update file: {e}"))?;
            hasher.update(&buf[..n]);
            downloaded += n as u64;
            if let Some(total) = total.filter(|t| *t > 0) {
                let pct = ((downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as i32;
                if pct != last_pct {
                    last_pct = pct;
                    progress(downloaded as f32 / total as f32);
                }
            } else {
                progress(-1.0);
            }
        }
        file.flush()
            .map_err(|e| format!("Could not finish writing the update file: {e}"))?;
        drop(file);

        if let Some(expected) = expected {
            let actual: String = hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if actual != expected {
                return Err("The update file checksum does not match. The download was not installed.".into());
            }
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Could not make the update executable: {e}"))?;
        }

        std::fs::rename(&temp, target)
            .map_err(|e| format!("Could not replace the AppImage: {e}"))?;
        progress(1.0);
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Path of the running AppImage, when the app was started from one.
pub fn running_appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
}

/// Starts the AppImage again after an update. The caller should close this app.
pub fn restart_appimage(path: &Path) -> Result<(), String> {
    Command::new(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start the updated AppImage: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_compare_handles_v_prefix_and_prerelease() {
        assert!(!is_newer("v0.5.0", "0.5.0"));
        assert!(is_newer("v0.5.1", "0.5.0"));
        assert!(is_newer("v0.5.1-dev.1", "0.5.0"));
        assert!(!is_newer("v0.5.0-dev.1", "0.5.0"));
        assert!(is_newer("v0.5.1", "0.5.1-dev.1"));
        assert!(!is_newer("not-a-version", "0.5.0"));
    }

    #[test]
    fn release_json_selects_appimage_and_checksum() {
        let value = json!({
            "tag_name": "v0.5.1-dev.1",
            "name": "Dev release",
            "body": "## Changes\n- Faster sync",
            "html_url": "https://github.com/Ackvyn/downtify-desktop/releases/tag/v0.5.1-dev.1",
            "published_at": "2026-12-31T18:00:00Z",
            "prerelease": true,
            "draft": false,
            "assets": [
                {"name": "downtify-desktop-v0.5.1-dev.1-x86_64.AppImage", "browser_download_url": "https://example.test/a.AppImage", "size": 1234},
                {"name": "downtify-desktop-v0.5.1-dev.1-x86_64.AppImage.sha256", "browser_download_url": "https://example.test/a.sha256", "size": 90}
            ]
        });
        let release = parse_release(&value).expect("release");
        assert_eq!(release.version, "0.5.1-dev.1");
        assert!(release.prerelease);
        assert_eq!(release.notes, "## Changes\n- Faster sync");
        let asset = release.appimage_asset().expect("appimage asset");
        assert_eq!(asset.size, 1234);
        assert_eq!(release.checksum_asset(asset).unwrap().name, "downtify-desktop-v0.5.1-dev.1-x86_64.AppImage.sha256");
    }

    #[test]
    fn draft_release_is_ignored() {
        let value = json!({
            "tag_name": "v9.0.0",
            "draft": true,
            "assets": []
        });
        assert!(parse_release(&value).is_none());
    }

    #[test]
    fn checksum_parser_reads_sha256sum_output() {
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(parse_checksum(&format!("{hash}  downtify.AppImage\n")).as_deref(), Some(hash));
        assert_eq!(parse_checksum("not a checksum"), None);
        assert_eq!(sha256_hex(b"abc"), hash);
    }
}
