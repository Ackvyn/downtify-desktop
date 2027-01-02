//! GitHub Releases update check and in-app updates for Linux AppImage and Windows zip.
//!
//! The app checks `Ackvyn/downtify-desktop` releases. On Linux, the running AppImage
//! downloads the newest AppImage, verifies its `.sha256` checksum and replaces itself.
//! On Windows, the app downloads the release zip, verifies its checksum and stages it;
//! on restart a small copy of the app (`--apply-update`) waits for this process to exit,
//! expands the zip over the install folder, removes old files and starts the new exe.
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

    pub fn windows_asset(&self) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".zip") && lower.contains("windows")
        })
    }

    /// The asset for the platform this build runs on.
    pub fn platform_asset(&self) -> Option<&ReleaseAsset> {
        if cfg!(windows) {
            self.windows_asset()
        } else {
            self.appimage_asset()
        }
    }

    pub fn checksum_asset(&self, asset: &ReleaseAsset) -> Option<&ReleaseAsset> {
        let wanted = format!("{}.sha256", asset.name).to_ascii_lowercase();
        self.assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase() == wanted)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PreIdent {
    Num(u64),
    Text(String),
}

impl Ord for PreIdent {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (PreIdent::Num(a), PreIdent::Num(b)) => a.cmp(b),
            (PreIdent::Num(_), PreIdent::Text(_)) => std::cmp::Ordering::Less,
            (PreIdent::Text(_), PreIdent::Num(_)) => std::cmp::Ordering::Greater,
            (PreIdent::Text(a), PreIdent::Text(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreIdent {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<PreIdent>,
}

impl Ord for ParsedVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                (true, true) => std::cmp::Ordering::Equal,
                (false, false) => self.pre.cmp(&other.pre),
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
    // Build metadata after `+` does not change the version order.
    let without_build = trimmed.split('+').next().unwrap_or("");
    let (core, pre_text) = match without_build.split_once('-') {
        Some((core, pre)) => (core, pre),
        None => (without_build, ""),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().unwrap_or(0);
    let patch = parts.next().unwrap_or("0").parse().unwrap_or(0);
    let pre = pre_text
        .split('.')
        .filter(|s| !s.is_empty())
        .map(|s| match s.parse::<u64>() {
            Ok(n) => PreIdent::Num(n),
            Err(_) => PreIdent::Text(s.to_ascii_lowercase()),
        })
        .collect();
    Some(ParsedVersion {
        major,
        minor,
        patch,
        pre,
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

/// Returns the newest published release that has a newer version and an asset
/// for the platform this build runs on.
pub fn fetch_available_release(current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let releases = fetch_releases()?;
    Ok(releases
        .into_iter()
        .find(|r| r.platform_asset().is_some() && is_newer(&r.tag_name, current_version)))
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

/// Downloads one release asset to `dest`, checks its `.sha256` when the release
/// has one, and replaces `dest` only after the checksum passes.
fn download_asset_to(
    release: &ReleaseInfo,
    asset: &ReleaseAsset,
    dest: &Path,
    mut progress: impl FnMut(f32),
) -> Result<(), String> {
    let parent = dest
        .parent()
        .ok_or_else(|| "Could not find the update folder.".to_string())?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Could not create the update folder: {e}"))?;
    let file_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "downtify-update.download".into());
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
            .map_err(|e| format!("Could not write to the update folder: {e}"))?;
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

        std::fs::rename(&temp, dest)
            .map_err(|e| format!("Could not finish the update file: {e}"))?;
        progress(1.0);
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// Downloads the newest AppImage and replaces `target`. Progress is -1.0 when
/// the total size is unknown, otherwise 0.0..=1.0.
pub fn download_and_install_appimage(
    release: &ReleaseInfo,
    target: &Path,
    progress: impl FnMut(f32),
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
    download_asset_to(release, asset, target, progress)
}

/// Where a downloaded Windows update zip waits until the app restarts.
pub fn windows_pending_zip() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Downtify")
        .map(|d| d.cache_dir().join("update").join("pending.zip"))
}

/// Downloads the Windows release zip and checks its checksum. The files are
/// applied on restart by [`restart_after_update`].
pub fn download_and_install_windows(
    release: &ReleaseInfo,
    progress: impl FnMut(f32),
) -> Result<(), String> {
    let asset = release
        .windows_asset()
        .ok_or_else(|| format!("No Windows zip is attached to {}.", release.tag_name))?;
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not find the running app: {e}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "Could not find the app folder.".to_string())?;
    let probe = dir.join(".downtify-write-test");
    std::fs::write(&probe, b"test").map_err(|_| {
        "The Downtify folder is not writable. Move the app to a folder you own, or open the release page."
            .to_string()
    })?;
    let _ = std::fs::remove_file(&probe);
    let dest = windows_pending_zip()
        .ok_or_else(|| "Could not find the update folder.".to_string())?;
    let marker = dest.with_file_name("pending.version");
    let _ = std::fs::remove_file(&marker);
    download_asset_to(release, asset, &dest, progress)?;
    std::fs::write(&marker, &release.version)
        .map_err(|e| format!("Could not save the update state: {e}"))?;
    Ok(())
}

/// Returns the staged Windows update, when one is waiting for a restart.
pub fn pending_update_release() -> Option<ReleaseInfo> {
    if !cfg!(windows) {
        return None;
    }
    let zip = windows_pending_zip()?;
    if !zip.is_file() {
        return None;
    }
    let version = std::fs::read_to_string(zip.with_file_name("pending.version"))
        .ok()?
        .trim()
        .to_string();
    if version.is_empty() {
        return None;
    }
    Some(ReleaseInfo {
        tag_name: format!("v{version}"),
        version,
        name: String::new(),
        notes: String::new(),
        html_url: String::new(),
        published_at: String::new(),
        prerelease: false,
        assets: Vec::new(),
    })
}

/// True when this build can install updates from inside the app.
pub fn can_auto_update() -> bool {
    if cfg!(windows) {
        true
    } else {
        running_appimage().is_some()
    }
}

/// Explains how the update is installed on this build.
pub fn auto_update_note() -> &'static str {
    if cfg!(windows) {
        "Downtify downloads the new zip, checks its checksum, and swaps the app files when you restart."
    } else if running_appimage().is_some() {
        "The AppImage downloads, checks its checksum, and replaces itself. Restart after it finishes."
    } else {
        "Automatic install works in the Windows build and the Linux AppImage build. Use the release page for other builds."
    }
}

/// Downloads and prepares the update for this build. Windows keeps the zip for
/// the helper on restart; Linux replaces the running AppImage directly.
pub fn download_and_install(
    release: &ReleaseInfo,
    progress: impl FnMut(f32),
) -> Result<(), String> {
    if cfg!(windows) {
        download_and_install_windows(release, progress)
    } else if let Some(target) = running_appimage() {
        download_and_install_appimage(release, &target, progress)
    } else {
        Err("Automatic install works in the Windows build and the Linux AppImage build. Use the release page instead.".into())
    }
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

#[cfg(windows)]
fn spawn_hidden(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

/// Starts the update helper after the current app closes. Windows only: the
/// helper is a copy of this exe that waits for this process, expands the staged
/// zip over the install folder and starts the new version.
#[cfg(windows)]
pub fn windows_restart_for_update() -> Result<(), String> {
    let zip = windows_pending_zip()
        .ok_or_else(|| "Could not find the update folder.".to_string())?;
    if !zip.is_file() {
        return Err("No update file is ready. Download the update again.".into());
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not find the running app: {e}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "Could not find the app folder.".to_string())?;
    let helper = std::env::temp_dir().join(format!("downtify-updater-{}.exe", std::process::id()));
    let _ = std::fs::remove_file(&helper);
    std::fs::copy(&exe, &helper)
        .map_err(|e| format!("Could not prepare the update helper: {e}"))?;
    let mut cmd = Command::new(&helper);
    cmd.arg("--apply-update")
        .arg(std::process::id().to_string())
        .arg(&zip)
        .arg(dir)
        .arg(&exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    spawn_hidden(&mut cmd);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start the update helper: {e}"))
}

#[cfg(not(windows))]
pub fn windows_restart_for_update() -> Result<(), String> {
    Err("Automatic update install is not available on this build.".into())
}

/// Restarts the app on the new version. Returns `Ok(true)` when the helper or
/// AppImage was started and the caller should close this app; `Ok(false)` when
/// the build has no automatic restart and the user should open it by hand.
pub fn restart_after_update() -> Result<bool, String> {
    if cfg!(windows) {
        windows_restart_for_update().map(|_| true)
    } else if let Some(path) = running_appimage() {
        restart_appimage(&path).map(|_| true)
    } else {
        Ok(false)
    }
}

/// Handles the hidden `--apply-update` helper mode. Returns the process exit
/// code when this launch is the helper instead of the normal GUI.
pub fn run_helper_from_args(args: &[String]) -> Option<i32> {
    if args.get(1).map(|s| s.as_str()) != Some("--apply-update") {
        return None;
    }
    let pid = args.get(2).and_then(|s| s.parse::<u32>().ok());
    let (Some(pid), Some(zip), Some(dir), Some(exe)) = (
        pid,
        args.get(3).map(PathBuf::from),
        args.get(4).map(PathBuf::from),
        args.get(5).map(PathBuf::from),
    ) else {
        return Some(1);
    };
    Some(run_apply_update(pid, &zip, &dir, &exe))
}

#[cfg(windows)]
fn wait_for_parent(pid: u32) {
    // Wait until the old app exits, with a 60 s safety timeout, without
    // spawning any shell or script that antivirus tools may flag.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn WaitForSingleObject(handle: *mut core::ffi::c_void, ms: u32) -> u32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    unsafe {
        let handle = OpenProcess(SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let _ = WaitForSingleObject(handle, 60_000);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
fn wait_for_parent(_pid: u32) {}

fn extract_zip(zip: &Path, dest: &Path) -> Result<(), String> {
    let mut cmd = if cfg!(windows) {
        let tar = std::env::var_os("SystemRoot")
            .map(|root| PathBuf::from(root).join("System32").join("tar.exe"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("tar.exe"));
        let mut cmd = Command::new(tar);
        #[cfg(windows)]
        spawn_hidden(&mut cmd);
        cmd
    } else {
        Command::new("tar")
    };
    let status = cmd
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(dest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Could not start the extractor: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Could not extract the update zip ({status})."))
    }
}

fn copy_dir_overwrite(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Could not create {}: {e}", dst.display()))?;
    let entries = std::fs::read_dir(src)
        .map_err(|e| format!("Could not read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Could not read the update files: {e}"))?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_overwrite(&path, &target)?;
        } else {
            let mut last_err = None;
            for attempt in 0..20u64 {
                match std::fs::copy(&path, &target) {
                    Ok(_) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => {
                        last_err = Some(e);
                        std::thread::sleep(Duration::from_millis(250 + attempt * 50));
                    }
                }
            }
            if let Some(e) = last_err {
                return Err(format!("Could not replace {}: {e}", target.display()));
            }
        }
    }
    Ok(())
}

/// The helper body: wait for the app to exit, expand the staged zip over the
/// install folder, remove the update files and start the new version.
pub fn run_apply_update(pid: u32, zip: &Path, install_dir: &Path, exe: &Path) -> i32 {
    wait_for_parent(pid);
    let stage = std::env::temp_dir().join(format!("downtify-update-stage-{pid}"));
    let _ = std::fs::remove_dir_all(&stage);
    let result = (|| {
        std::fs::create_dir_all(&stage)
            .map_err(|e| format!("Could not create the staging folder: {e}"))?;
        extract_zip(zip, &stage)?;
        copy_dir_overwrite(&stage, install_dir)?;
        Ok::<(), String>(())
    })();
    let _ = std::fs::remove_dir_all(&stage);
    if let Err(err) = result {
        let log = install_dir.join("update-error.log");
        let _ = std::fs::write(&log, format!("{err}\n"));
        return 1;
    }
    let _ = std::fs::remove_file(zip);
    let _ = std::fs::remove_file(zip.with_file_name("pending.version"));
    let mut cmd = Command::new(exe);
    cmd.current_dir(install_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    spawn_hidden(&mut cmd);
    if let Err(err) = cmd.spawn() {
        let log = install_dir.join("update-error.log");
        let _ = std::fs::write(&log, format!("Could not start the new version: {err}\n"));
        return 1;
    }
    0
}

/// Removes leftover updater helpers and staging folders from earlier updates.
pub fn cleanup_update_temp() {
    let dir = std::env::temp_dir();
    let current = std::env::current_exe().ok();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if name.starts_with("downtify-updater-") {
            if current.as_deref() != Some(path.as_path()) {
                let _ = std::fs::remove_file(&path);
            }
        } else if name.starts_with("downtify-update-stage-") {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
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
        assert!(is_newer("v0.5.1-dev.2", "0.5.1-dev.1"));
        assert!(is_newer("v0.5.1-dev.10", "0.5.1-dev.3"));
        assert!(!is_newer("v0.5.1-dev.3", "0.5.1-dev.3"));
        assert!(!is_newer("v0.5.1-dev.2", "0.5.1-dev.3"));
        assert!(is_newer("v0.5.1-dev.1", "0.5.0"));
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
    fn release_json_selects_windows_zip_and_checksum() {
        let value = json!({
            "tag_name": "v0.5.1-dev.3",
            "draft": false,
            "assets": [
                {"name": "downtify-desktop-v0.5.1-dev.3-source.zip", "browser_download_url": "https://example.test/source.zip", "size": 100},
                {"name": "downtify-desktop-v0.5.1-dev.3-x86_64.AppImage", "browser_download_url": "https://example.test/a.AppImage", "size": 1234},
                {"name": "downtify-desktop-v0.5.1-dev.3-windows-x64.zip", "browser_download_url": "https://example.test/windows.zip", "size": 5678},
                {"name": "downtify-desktop-v0.5.1-dev.3-windows-x64.zip.sha256", "browser_download_url": "https://example.test/windows.sha256", "size": 90}
            ]
        });
        let release = parse_release(&value).expect("release");
        let asset = release.windows_asset().expect("windows asset");
        assert_eq!(asset.name, "downtify-desktop-v0.5.1-dev.3-windows-x64.zip");
        assert_eq!(asset.size, 5678);
        assert_eq!(
            release.checksum_asset(asset).expect("checksum").name,
            "downtify-desktop-v0.5.1-dev.3-windows-x64.zip.sha256"
        );
        assert!(release.appimage_asset().is_some());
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
