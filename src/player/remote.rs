//! Client-side YouTube helper built on the bundled `yt-dlp` tool.
//!
//! * Playback streams the audio straight from yt-dlp to `ffplay` on this
//!   computer. The server is not asked to fetch or cache the song.
//! * The next songs are downloaded to a local stream cache in the background,
//!   so they start at once (and can seek) when they come up.
//! * Search and download links still go to the server when the user asks to
//!   download a song to the library.

use directories::ProjectDirs;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The tool bundled into Linux binaries; written to the cache folder on first
/// use when no copy sits beside the app. Windows builds ship `yt-dlp.exe` in
/// the `bin` folder beside the app instead.
#[cfg(not(windows))]
static YTDLP_BYTES: &[u8] = include_bytes!("../../assets/bin/yt-dlp");
#[cfg(windows)]
static YTDLP_BYTES: &[u8] = &[];

fn ytdlp_name() -> &'static str {
    if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }
}

fn cache_dir() -> Option<PathBuf> {
    ProjectDirs::from("", "", "Downtify").map(|d| d.cache_dir().to_path_buf())
}

fn stream_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join("stream"))
}

fn tool_path() -> Result<PathBuf, String> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        if let Ok(p) = std::env::var("DOWNTIFY_YTDLP") {
            let p = PathBuf::from(p);
            if p.is_file() {
                return Some(p);
            }
        }
        let name = ytdlp_name();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                for rel in ["bin", "assets/bin", "../assets/bin"] {
                    let p = dir.join(rel).join(name);
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        for rel in ["bin", "assets/bin"] {
            let p = PathBuf::from(rel).join(name);
            if p.is_file() {
                return Some(p);
            }
        }
        if let Some(dir) = cache_dir() {
            let p = dir.join("bin").join(name);
            if p.is_file() {
                return Some(p);
            }
            if !YTDLP_BYTES.is_empty()
                && std::fs::create_dir_all(p.parent().unwrap_or(&dir)).is_ok()
                && std::fs::write(&p, YTDLP_BYTES).is_ok()
            {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
                }
                return Some(p);
            }
        }
        Some(PathBuf::from(name))
    })
    .clone()
    .ok_or_else(|| "The audio helper is not available.".to_string())
}

fn has_node() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| {
        Command::new("node")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

fn tool_command(tool: &PathBuf) -> Command {
    let mut cmd = Command::new(tool);
    // yt-dlp uses a JavaScript runtime for some YouTube formats.
    if has_node() {
        cmd.args(["--js-runtimes", "node"]);
    }
    cmd
}

fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={video_id}")
}

fn stamp(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// A yt-dlp command that writes the audio stream to stdout for `ffplay`.
pub fn pipe_command(video_id: &str, start_ms: i64) -> Result<Command, String> {
    let tool = tool_path()?;
    let mut cmd = tool_command(&tool);
    cmd.args(["-f", "bestaudio/best", "--no-playlist", "--no-warnings", "-o", "-"]);
    if start_ms >= 1000 {
        cmd.args(["--download-sections", &format!("*{}-inf", stamp(start_ms))]);
    }
    cmd.arg(watch_url(video_id))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok(cmd)
}

fn looks_cached(name: &str) -> bool {
    !name.ends_with(".part") && !name.contains(".ytdl") && !name.ends_with(".temp")
}

/// The downloaded audio file for `video_id` in the local stream cache, if present.
pub fn cached_file(video_id: &str) -> Option<PathBuf> {
    let dir = stream_dir()?;
    let prefix = format!("{video_id}.");
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(u64, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&prefix) && looks_cached(&name) {
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if len > 1024 {
                if best.as_ref().map(|(l, _)| len > *l).unwrap_or(true) {
                    best = Some((len, entry.path()));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn inflight() -> &'static Mutex<HashSet<String>> {
    static SET: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Downloads one song's audio into the local stream cache.
fn download_to_cache(video_id: &str) -> Result<PathBuf, String> {
    if let Some(path) = cached_file(video_id) {
        return Ok(path);
    }
    let dir = stream_dir().ok_or_else(|| "No cache folder is available.".to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the stream cache: {e}"))?;
    let tool = tool_path()?;
    // Keep an incomplete download under a hidden temp name pattern, then find
    // the finished file by its video id.
    let template = dir.join(format!("{video_id}.%(ext)s"));
    let status = tool_command(&tool)
        .args(["-f", "bestaudio/best", "--no-playlist", "--no-warnings", "-o"])
        .arg(&template)
        .arg(watch_url(video_id))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !status.success() {
        // Clean any broken partial files for this song.
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&format!("{video_id}.")) && !looks_cached(&name) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        return Err("The audio helper could not download this song.".into());
    }
    let path = cached_file(video_id).ok_or_else(|| "The download gave no audio file.".to_string())?;
    prune_cache(&dir);
    Ok(path)
}

fn prune_cache(dir: &Path) {
    let settings = crate::store::Store::load().settings;
    let _ = crate::cache::prune_dir(dir, crate::cache::stream_budget_bytes(settings.cache_limit_mb), 600);
    let _ = crate::cache::prune_dir_count(dir, settings.stream_cache_songs.max(1) as usize, 0);
}

/// Downloads one YouTube song into `dir` as `<base>.<ext>` with tags and
/// cover embedded when the helper can do it. Returns the finished file.
pub fn download_audio_to(video_id: &str, dir: &Path, base: &str, embed_thumbnail: bool) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create the music folder: {e}"))?;
    let tool = tool_path()?;
    let template = dir.join(format!("{base}.%(ext)s"));
    let find_result = |prefix: &str| -> Option<PathBuf> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut best: Option<(u64, PathBuf)> = None;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with(prefix) || !looks_cached(&name) {
                continue;
            }
            let len = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if len > 1024 && best.as_ref().map(|(l, _)| len > *l).unwrap_or(true) {
                best = Some((len, entry.path()));
            }
        }
        best.map(|(_, p)| p)
    };
    let prefix = format!("{base}.");
    if let Some(existing) = find_result(&prefix) {
        return Ok(existing);
    }
    // First try with tags and cover; retry without the cover if the helper
    // cannot write a thumbnail for this file. When a preferred cover is used,
    // skip the video thumbnail and embed that cover after the download.
    let modes: &[bool] = if embed_thumbnail { &[true, false] } else { &[false] };
    for &with_thumbnail in modes {
        let mut cmd = tool_command(&tool);
        cmd.args(["-f", "bestaudio/best", "--no-playlist", "--no-warnings", "--embed-metadata"]);
        if with_thumbnail {
            cmd.args(["--embed-thumbnail", "--convert-thumbnails", "jpg"]);
        }
        let status = cmd
            .arg("-o")
            .arg(&template)
            .arg(watch_url(video_id))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("Could not start the audio helper: {e}"))?;
        if status.success() {
            if let Some(path) = find_result(&prefix) {
                return Ok(path);
            }
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&prefix) && !looks_cached(&name) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    Err("The audio helper could not download this song.".into())
}

/// Starts downloading a song to the local stream cache in the background.
pub fn prefetch(video_id: &str) {
    if cached_file(video_id).is_some() {
        return;
    }
    let inserted = inflight()
        .lock()
        .map(|mut set| set.insert(video_id.to_string()))
        .unwrap_or(false);
    if !inserted {
        return;
    }
    let id = video_id.to_string();
    std::thread::spawn(move || {
        let _ = download_to_cache(&id);
        if let Ok(mut set) = inflight().lock() {
            set.remove(&id);
        }
    });
}

/// Finds the first YouTube video for a search phrase, on this computer.
pub fn search_video(query: &str) -> Result<String, String> {
    let tool = tool_path()?;
    let output = tool_command(&tool)
        .args(["--get-id", "--skip-download", "--flat-playlist", "--no-warnings"])
        .arg(format!("ytsearch1:{query}"))
        .output()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !output.status.success() {
        return Err("The audio helper could not search YouTube.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .map(str::trim)
        .find(|line| crate::model::StreamVideo::is_video_id(line))
        .map(String::from)
        .ok_or_else(|| "No YouTube result was found.".into())
}

/// Searches YouTube on this computer and returns up to `limit` video ids.
pub fn search_videos(query: &str, limit: usize) -> Result<Vec<String>, String> {
    let tool = tool_path()?;
    let output = tool_command(&tool)
        .args(["--get-id", "--skip-download", "--flat-playlist", "--no-warnings"])
        .arg(format!("ytsearch{limit}:{query}"))
        .output()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !output.status.success() {
        return Err("The audio helper could not search YouTube.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let ids: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| crate::model::StreamVideo::is_video_id(line))
        .map(String::from)
        .collect();
    if ids.is_empty() {
        return Err("No YouTube result was found.".into());
    }
    Ok(ids)
}

/// One YouTube search result with the fields used to match a library song.
#[derive(Clone, Debug)]
pub struct YoutubeCandidate {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub duration: i32,
    pub thumbnail: String,
}

/// Searches YouTube and returns result rows with title, channel and length.
/// This uses the same search that the server calls for YouTube music-video
/// and YouTube fallback matching, run on this computer with the bundled tool.
pub fn search_candidates(query: &str, limit: usize) -> Result<Vec<YoutubeCandidate>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 20);
    let tool = tool_path()?;
    let output = tool_command(&tool)
        .args([
            "--flat-playlist",
            "--skip-download",
            "--no-warnings",
            "--playlist-end",
            &limit.to_string(),
            "--print",
            "%(id)s\t%(title)s\t%(channel)s\t%(uploader)s\t%(duration)s",
        ])
        .arg(format!("ytsearch{limit}:{query}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !output.status.success() {
        return Err("The audio helper could not search YouTube.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut found = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let id = parts.next().unwrap_or("").trim().to_string();
        if !crate::model::StreamVideo::is_video_id(&id) {
            continue;
        }
        let title = parts.next().unwrap_or("").trim().to_string();
        let mut channel = parts.next().unwrap_or("").trim().to_string();
        let uploader = parts.next().unwrap_or("").trim().to_string();
        if channel == "NA" {
            channel.clear();
        }
        if channel.is_empty() && uploader != "NA" {
            channel = uploader;
        }
        let duration = parts
            .next()
            .map(str::trim)
            .and_then(|v| v.parse::<f64>().ok())
            .map(|v| v.max(0.0) as i32)
            .unwrap_or(0);
        let thumbnail = format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
        found.push(YoutubeCandidate { video_id: id, title, channel, duration, thumbnail });
    }
    Ok(found)
}

fn clean_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

fn bracket_is_noise(inner: &str) -> bool {
    let low = inner.to_lowercase();
    low.contains("official")
        || low.contains("lyric")
        || low.contains("letra")
        || low.contains("visualiz")
        || low.contains("remaster")
        || low.contains("deluxe")
        || low.contains("anniversary")
        || low.contains("bonus track")
        || low.contains("explicit")
        || low.contains("clean version")
        || low.contains("color coded")
        || matches!(
            low.trim(),
            "audio" | "video" | "hd" | "hq" | "4k" | "mv" | "m/v" | "music video" | "official audio"
        )
        || low.contains("feat.")
        || low.contains("feat ")
        || low.contains("ft.")
        || low.contains("featuring ")
}

/// Removes video decorations such as "(Official Music Video)" and "[Lyrics]".
pub fn clean_video_title(title: &str) -> String {
    let mut out = String::new();
    let mut inner = String::new();
    let mut open: Option<char> = None;
    for ch in title.chars() {
        match open {
            None => {
                if ch == '(' || ch == '[' || ch == '{' {
                    open = Some(ch);
                    inner.clear();
                    inner.push(ch);
                } else {
                    out.push(ch);
                }
            }
            Some(opening) => {
                inner.push(ch);
                let closes = (opening == '(' && ch == ')')
                    || (opening == '[' && ch == ']')
                    || (opening == '{' && ch == '}');
                if closes {
                    if !bracket_is_noise(&inner[1..inner.len() - 1]) {
                        out.push_str(&inner);
                    }
                    open = None;
                }
            }
        }
    }
    if open.is_some() {
        out.push_str(&inner);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn compact_title(text: &str) -> String {
    clean_words(&clean_video_title(text)).join(" ")
}

const VERSION_WORDS: &[&str] = &[
    "live", "remix", "cover", "karaoke", "acoustic", "unplugged", "demo",
    "instrumental", "tribute", "spanish", "espanol", "english", "portuguese",
    "french", "italian", "german", "japanese", "korean", "chinese", "slowed",
    "reverb", "nightcore", "sped",
];

fn version_words(text: &str) -> std::collections::BTreeSet<String> {
    clean_words(text)
        .into_iter()
        .filter(|w| VERSION_WORDS.contains(&w.as_str()))
        .collect()
}

fn names_match(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (shorter, longer) = if a.chars().count() <= b.chars().count() { (a, b) } else { (b, a) };
    if shorter.chars().count() < 4 || !longer.starts_with(shorter) {
        return false;
    }
    let tail = &longer[shorter.len()..];
    if !tail.is_empty() && !tail.starts_with(' ') {
        return false;
    }
    !clean_words(tail)
        .iter()
        .any(|w| VERSION_WORDS.contains(&w.as_str()))
}

fn titles_match(target: &str, candidate: &str) -> bool {
    let t = compact_title(target);
    let c = compact_title(candidate);
    if names_match(&t, &c) {
        return true;
    }
    // A video title often reads "Artist - Title" or bundles a version.
    for whole in [&t, &c] {
        let other_raw = if whole == &t { clean_video_title(candidate) } else { clean_video_title(target) };
        let segments: Vec<String> = other_raw.split(" - ").map(compact_title).filter(|s| !s.is_empty()).collect();
        if segments.len() < 2 {
            continue;
        }
        for (i, segment) in segments.iter().enumerate() {
            if !names_match(whole, segment) {
                continue;
            }
            let rest = segments
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, s)| s.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if !clean_words(&rest)
                .iter()
                .any(|w| VERSION_WORDS.contains(&w.as_str()))
            {
                return true;
            }
        }
    }
    false
}

fn norm_artist(name: &str) -> String {
    let mut words = clean_words(name);
    if words.first().map(|w| w == "the").unwrap_or(false) {
        words.remove(0);
    }
    words.join(" ")
}

fn split_artists(text: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    for chunk in text.split(|c| c == ',' || c == ';' || c == '&' || c == '|' || c == '/') {
        let lower = chunk.to_lowercase();
        let mut split = lower.as_str();
        for pat in [" featuring ", " feat. ", " feat ", " ft. ", " with "] {
            if let Some((left, _right)) = split.split_once(pat) {
                split = left;
            }
        }
        let trimmed = split.trim();
        if trimmed.is_empty() {
            continue;
        }
        // "Artist and Other" is a common joint credit outside one channel name.
        for part in trimmed.split(" and ") {
            let norm = norm_artist(part);
            if !norm.is_empty() {
                pieces.push(norm);
            }
        }
    }
    if pieces.is_empty() {
        let norm = norm_artist(text);
        if !norm.is_empty() {
            pieces.push(norm);
        }
    }
    pieces.sort();
    pieces.dedup();
    pieces
}

fn target_artists(track: &crate::model::Track) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for a in std::iter::once(track.display_artist()).chain(track.artists.iter().cloned()) {
        if !a.trim().is_empty() {
            names.extend(split_artists(&a));
        }
    }
    names.sort();
    names.dedup();
    names
}

fn candidate_artists(candidate: &YoutubeCandidate) -> Vec<String> {
    let mut names = split_artists(&candidate.channel);
    if let Some((left, right)) = candidate.title.split_once(" - ") {
        if !left.trim().is_empty() && !right.trim().is_empty() {
            names.extend(split_artists(left));
        }
    }
    names.sort();
    names.dedup();
    names
}

fn artist_key(name: &str) -> String {
    let mut key: String = norm_artist(name).chars().filter(|c| c.is_alphanumeric()).collect();
    for suffix in ["vevo", "official", "topic", "music"] {
        if let Some(stripped) = key.strip_suffix(suffix) {
            if stripped.chars().count() >= 3 {
                key = stripped.to_string();
                break;
            }
        }
    }
    key
}

fn artists_overlap(targets: &[String], candidate: &YoutubeCandidate) -> bool {
    if targets.is_empty() {
        return true;
    }
    let names = candidate_artists(candidate);
    let target_keys: Vec<String> = targets.iter().map(|t| artist_key(t)).collect();
    let name_keys: Vec<String> = names.iter().map(|n| artist_key(n)).collect();
    if target_keys.iter().any(|t| name_keys.iter().any(|c| t == c && !t.is_empty())) {
        return true;
    }
    targets.iter().any(|t| names.iter().any(|c| names_match(t, c)))
}

fn strip_artist_prefix(title: &str, targets: &[String]) -> String {
    if let Some((left, right)) = title.split_once(" - ") {
        let names = split_artists(left);
        if !right.trim().is_empty() && names.iter().any(|n| targets.contains(n)) {
            return right.trim().to_string();
        }
    }
    title.to_string()
}

const NEGATIVE_KEYWORDS: &[&str] = &[
    "karaoke", "instrumental", "cover ", "cover)", "tribute", "guitar lesson",
    "sped up", "slowed", "reverb", "nightcore", "8d audio", "1 hour",
    "bass boosted",
];

/// Picks the best YouTube row for a library song with the same gates as the
/// server's Doctor/Finder matching: title, artist, length and other versions.
pub fn pick_youtube_match(
    track: &crate::model::Track,
    candidates: &[YoutubeCandidate],
) -> Option<YoutubeCandidate> {
    let target_title = track.display_title();
    if target_title.trim().is_empty() {
        return None;
    }
    let targets = target_artists(track);
    let target_l = clean_video_title(&target_title).to_lowercase();
    let target_duration = track.duration.max(0.0);
    let mut ranked: Vec<((u8, u8, i32, usize), YoutubeCandidate)> = Vec::new();
    for (index, candidate) in candidates.iter().enumerate() {
        if !crate::model::StreamVideo::is_video_id(&candidate.video_id) {
            continue;
        }
        let raw_l = candidate.title.to_lowercase();
        if NEGATIVE_KEYWORDS
            .iter()
            .any(|kw| raw_l.contains(kw) && !target_l.contains(kw))
        {
            continue;
        }
        let song_title = strip_artist_prefix(&candidate.title, &targets);
        let song_l = clean_video_title(&song_title).to_lowercase();
        if version_words(&song_l) != version_words(&target_title) {
            continue;
        }
        if !titles_match(&target_title, &song_title) && !titles_match(&target_title, &candidate.title) {
            continue;
        }
        if !artists_overlap(&targets, candidate) {
            continue;
        }
        let seconds = candidate.duration.max(0) as f64;
        if target_duration > 0.0 && seconds > 0.0 {
            let official = raw_l.contains("official") || raw_l.contains("topic") || candidate.channel.to_lowercase().contains("topic");
            let fits = if official {
                seconds >= target_duration - 45.0 && seconds <= target_duration * 2.0 + 45.0
            } else {
                (seconds - target_duration).abs() <= 30.0
            };
            if !fits {
                continue;
            }
        }
        let official = raw_l.contains("official") || raw_l.contains("topic") || candidate.channel.to_lowercase().contains("topic");
        let lyric = ["lyric", "lyrics", "letra"]
            .iter()
            .any(|w| raw_l.contains(w) && !target_l.contains(w));
        let gap = if target_duration > 0.0 && seconds > 0.0 {
            (seconds - target_duration).abs() as i32
        } else {
            10_000
        };
        ranked.push(((if lyric { 1 } else { 0 }, if official { 0 } else { 1 }, gap, index), candidate.clone()));
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().next().map(|(_, candidate)| candidate)
}

/// Splits a video title like "Artist - Song (Official Video)" into artist and song name.
pub fn split_video_credit(title: &str) -> (String, String) {
    let clean = clean_video_title(title);
    if let Some((left, right)) = clean.split_once(" - ") {
        let artist = left.trim();
        let song = right.trim();
        if !artist.is_empty() && !song.is_empty() {
            return (artist.to_string(), song.to_string());
        }
    }
    (String::new(), clean)
}

/// One row from a YouTube mix radio list.
pub struct MixEntry {
    pub video_id: String,
    pub title: String,
    pub channel: String,
    pub duration: i32,
}

/// Reads the YouTube "mix" radio for `video_id` on this computer.
pub fn mix_entries(video_id: &str, limit: usize) -> Result<Vec<MixEntry>, String> {
    let tool = tool_path()?;
    let url = format!("https://www.youtube.com/watch?v={video_id}&list=RD{video_id}");
    let output = tool_command(&tool)
        .args([
            "--flat-playlist",
            "--skip-download",
            "--no-warnings",
            "--playlist-end",
            &(limit + 1).to_string(),
            "--print",
            "%(id)s\t%(title)s\t%(channel)s\t%(duration)s",
        ])
        .arg(url)
        .output()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !output.status.success() {
        return Err("Could not load the YouTube mix.".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let id = parts.next().unwrap_or("").trim().to_string();
        if !crate::model::StreamVideo::is_video_id(&id) {
            continue;
        }
        let title = parts.next().unwrap_or("").trim().to_string();
        let channel = parts.next().unwrap_or("").trim().to_string();
        let duration = parts.next().unwrap_or("").trim().parse::<i32>().unwrap_or(0);
        entries.push(MixEntry { video_id: id, title, channel, duration });
        if entries.len() >= limit {
            break;
        }
    }
    if entries.is_empty() {
        return Err("The YouTube mix was empty.".into());
    }
    Ok(entries)
}

/// One song in a linked YouTube playlist.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct YoutubePlaylistEntry {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub duration: i32,
    pub thumbnail: String,
}

/// A fresh read of a linked YouTube playlist: its cover and current songs.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct YoutubePlaylist {
    pub title: String,
    pub uploader: String,
    pub thumbnail: String,
    pub entries: Vec<YoutubePlaylistEntry>,
}

fn json_thumbnail(value: &serde_json::Value) -> String {
    if let Some(url) = value.get("thumbnail").and_then(|v| v.as_str()) {
        if !url.trim().is_empty() {
            return url.trim().to_string();
        }
    }
    if let Some(arr) = value.get("thumbnails").and_then(|v| v.as_array()) {
        // The last entries are normally the largest picture.
        for thumb in arr.iter().rev() {
            if let Some(url) = thumb.get("url").and_then(|v| v.as_str()) {
                if !url.trim().is_empty() {
                    return url.trim().to_string();
                }
            }
        }
    }
    String::new()
}

/// Reads a public YouTube playlist with the bundled helper: fresh song list,
/// playlist title and cover address. Works without a Downtify server.
pub fn youtube_playlist(url: &str, limit: usize) -> Result<YoutubePlaylist, String> {
    let tool = tool_path()?;
    let output = tool_command(&tool)
        .args([
            "--flat-playlist",
            "--skip-download",
            "--no-warnings",
            "--dump-single-json",
            "--playlist-end",
            &limit.to_string(),
        ])
        .arg(url)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("Could not start the audio helper: {e}"))?;
    if !output.status.success() {
        return Err("Could not read the YouTube playlist.".into());
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "The YouTube playlist answer was not readable.".to_string())?;
    let title = value.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let uploader = value
        .get("uploader")
        .or_else(|| value.get("channel"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let mut entries = Vec::new();
    if let Some(list) = value.get("entries").and_then(|v| v.as_array()) {
        for entry in list {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            if !crate::model::StreamVideo::is_video_id(&id) {
                continue;
            }
            let raw_title = entry.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let channel = entry
                .get("artist")
                .or_else(|| entry.get("creator"))
                .or_else(|| entry.get("uploader"))
                .or_else(|| entry.get("channel"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let mut artist = channel;
            let mut title = raw_title;
            if let Some((left, right)) = title.split_once(" - ") {
                if !left.trim().is_empty() && !right.trim().is_empty() {
                    if artist.is_empty() {
                        artist = left.trim().to_string();
                    }
                    title = right.trim().to_string();
                }
            }
            let duration = entry
                .get("duration")
                .and_then(|v| v.as_f64())
                .map(|d| d as i32)
                .unwrap_or(0);
            let mut thumbnail = json_thumbnail(entry);
            if thumbnail.is_empty() {
                thumbnail = format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
            }
            entries.push(YoutubePlaylistEntry { video_id: id, title, artist, duration, thumbnail });
        }
    }
    let mut cover = json_thumbnail(&value);
    if cover.is_empty() {
        cover = entries.first().map(|e| e.thumbnail.clone()).unwrap_or_default();
    }
    Ok(YoutubePlaylist { title, uploader, thumbnail: cover, entries })
}

/// Waits a short time for a prefetched file; used by tests and tools.
pub fn wait_for_cache(video_id: &str, timeout: Duration) -> Option<PathBuf> {
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if let Some(p) = cached_file(video_id) {
            return Some(p);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn candidate(id: &str, title: &str, channel: &str, duration: i32) -> YoutubeCandidate {
        YoutubeCandidate {
            video_id: id.to_string(),
            title: title.to_string(),
            channel: channel.to_string(),
            duration,
            thumbnail: String::new(),
        }
    }

    fn song() -> Track {
        Track {
            title: "Die With A Smile".into(),
            artist: "Lady Gaga, Bruno Mars".into(),
            duration: 253.0,
            ..Default::default()
        }
    }

    #[test]
    fn picks_official_song_before_lyrics() {
        let rows = vec![
            candidate("lyricvid001", "Lady Gaga, Bruno Mars - Die With A Smile (Lyrics)", "7clouds", 250),
            candidate("official001", "Lady Gaga, Bruno Mars - Die With A Smile (Official Music Video)", "Lady Gaga", 253),
        ];
        let picked = pick_youtube_match(&song(), &rows).unwrap();
        assert_eq!(picked.video_id, "official001");
    }

    #[test]
    fn rejects_live_other_artist_and_wrong_song() {
        let rows = vec![
            candidate("livevid0001", "Lady Gaga, Bruno Mars - Die With A Smile (Live in Las Vegas)", "Bruno Mars", 282),
            candidate("wrongart001", "Other Band - Die With A Smile", "Other Band", 253),
            candidate("wrongsong1", "Lady Gaga - Poker Face", "Lady Gaga", 238),
        ];
        assert!(pick_youtube_match(&song(), &rows).is_none());
    }

    #[test]
    fn splits_clean_video_credit() {
        assert_eq!(
            split_video_credit("Lady Gaga, Bruno Mars - Die With A Smile (Official Music Video)"),
            ("Lady Gaga, Bruno Mars".to_string(), "Die With A Smile".to_string())
        );
    }
}
