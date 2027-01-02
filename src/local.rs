//! Local music folder: default folder detection, audio scan, metadata and
//! local downloads. Local files that match a library song replace streaming;
//! files with no server match show up as "Local only" songs.

use crate::model::{TextSearch, Track};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

pub const AUDIO_EXTENSIONS: [&str; 11] = ["mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "webm", "wma", "aiff", "aif"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LocalTrack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_artist: String,
    #[serde(default)]
    pub track_number: i32,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub isrc: String,
    #[serde(default)]
    pub has_cover: bool,
    #[serde(default)]
    pub duration: f64,
    /// Id of the matching server library track, when there is one.
    #[serde(default)]
    pub matched_id: String,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub mtime: i64,
    #[serde(default)]
    pub codec: String,
}

impl LocalTrack {
    pub fn display_title(&self) -> String {
        if self.title.trim().is_empty() {
            return file_stem(&self.path);
        }
        self.title.clone()
    }

    pub fn display_artist(&self) -> String {
        self.artist.clone()
    }

    /// A Track row for a local-only file.
    pub fn to_track(&self) -> Track {
        Track {
            id: format!("local:{}", self.id),
            file: self.path.clone(),
            title: self.display_title(),
            artist: self.artist.clone(),
            artists: if self.artist.trim().is_empty() {
                vec![]
            } else {
                vec![self.artist.clone()]
            },
            album: self.album.clone(),
            album_artist: self.album_artist.clone(),
            track_number: self.track_number,
            year: self.year.clone(),
            genre: self.genre.clone(),
            isrc: self.isrc.clone(),
            duration: self.duration,
            size: self.size,
            added: self.mtime,
            has_cover: self.has_cover,
            codec: self.codec.clone(),
            ..Default::default()
        }
    }
}

fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

pub fn is_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn expand_home(raw: &str, home: &Path) -> PathBuf {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed == "$HOME" {
        return home.to_path_buf();
    }
    if let Some(rest) = trimmed.strip_prefix("$HOME/") {
        return home.join(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(trimmed)
}

fn home_dir() -> Option<PathBuf> {
    if let Ok(h) = std::env::var("HOME") {
        if !h.trim().is_empty() {
            return Some(PathBuf::from(h));
        }
    }
    if let Ok(h) = std::env::var("USERPROFILE") {
        if !h.trim().is_empty() {
            return Some(PathBuf::from(h));
        }
    }
    match (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
        (Ok(d), Ok(p)) if !d.trim().is_empty() && !p.trim().is_empty() => Some(PathBuf::from(format!("{d}{p}"))),
        _ => None,
    }
}

/// Finds the default music folder for this computer. Returns `None` when no
/// standard folder exists yet.
pub fn default_music_folder() -> Option<PathBuf> {
    for key in ["DOWNTIFY_MUSIC_DIR", "XDG_MUSIC_DIR"] {
        if let Ok(v) = std::env::var(key) {
            if !v.trim().is_empty() {
                let p = home_dir()
                    .map(|h| expand_home(&v, &h))
                    .unwrap_or_else(|| PathBuf::from(&v));
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    let home = home_dir()?;
    // Linux desktops keep the folder name in user-dirs.dirs.
    let config = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join(".config"));
    if let Ok(text) = std::fs::read_to_string(config.join("user-dirs.dirs")) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("XDG_MUSIC_DIR=") {
                let p = expand_home(rest, &home);
                if p.is_dir() {
                    return Some(p);
                }
            }
        }
    }
    for name in ["Music", "Musique", "Música", "Musik", "音乐"] {
        let p = home.join(name);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// Finds an FFmpeg tool: an override env var, a copy beside the app (`bin/`,
/// `assets/bin/`), a copy in the working folder, or one on the PATH.
fn find_tool(env_key: &str, name: &str) -> Option<PathBuf> {
    if let Ok(p) = std::env::var(env_key) {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let file_name = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // Beside the executable (AppImage usr/bin and Windows bin/), then
            // the assets and bin folders around it.
            candidates.push(dir.join(&file_name));
            for rel in ["bin", "assets/bin", "../assets/bin"] {
                candidates.push(dir.join(rel).join(&file_name));
            }
        }
    }
    for rel in ["bin", "assets/bin"] {
        candidates.push(PathBuf::from(rel).join(&file_name));
    }
    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }
    if Command::new(&file_name)
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from(file_name));
    }
    None
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    find_tool("DOWNTIFY_FFMPEG", "ffmpeg")
}

pub fn find_ffplay() -> Option<PathBuf> {
    find_tool("DOWNTIFY_FFPLAY", "ffplay")
}

/// A cover image that sits beside the audio file, for example a download's
/// saved art or a folder.jpg/cover.jpg in an album folder.
pub fn sibling_cover_path(audio: &Path) -> Option<PathBuf> {
    let dir = audio.parent()?;
    let stem = audio.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut names: Vec<String> = Vec::new();
    if !stem.is_empty() {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            names.push(format!("{stem}.{ext}"));
        }
    }
    for base in ["cover", "folder", "front", "album"] {
        for ext in ["jpg", "jpeg", "png", "webp"] {
            names.push(format!("{base}.{ext}"));
        }
    }
    for name in names {
        let p = dir.join(&name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Finds cover bytes for an audio file: a sibling image first, then embedded art.
pub fn extract_cover(audio: &Path) -> Option<Vec<u8>> {
    if let Some(p) = sibling_cover_path(audio) {
        if let Ok(bytes) = std::fs::read(&p) {
            if image::load_from_memory(&bytes).is_ok() {
                return Some(bytes);
            }
        }
    }
    let tool = find_ffmpeg()?;
    let output = Command::new(tool)
        .args(["-v", "error", "-i"])
        .arg(audio)
        .args(["-map", "0:v:0", "-frames:v", "1", "-f", "image2pipe", "-vcodec", "mjpeg", "-"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    image::load_from_memory(&output.stdout).ok()?;
    Some(output.stdout)
}

/// Writes cover art beside a downloaded audio file, so the cover stays even
/// when the audio format cannot hold embedded art.
pub fn save_cover_sidecar(audio: &Path, bytes: &[u8]) -> bool {
    if bytes.is_empty() || image::load_from_memory(bytes).is_err() {
        return false;
    }
    let Some(stem) = audio.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let Some(dir) = audio.parent() else {
        return false;
    };
    let dest = dir.join(format!("{stem}.jpg"));
    std::fs::write(dest, bytes).is_ok()
}

/// Replaces the embedded cover art with the given image. Keeps the audio
/// stream as is and leaves the original file when ffmpeg cannot do the write.
/// Returns true when the file was updated.
pub fn embed_cover_bytes(audio: &Path, bytes: &[u8]) -> bool {
    let Ok(img) = image::load_from_memory(bytes) else {
        return false;
    };
    let Some(tool) = find_ffmpeg() else {
        return false;
    };
    let Some(ext) = audio.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let Some(stem) = audio.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    let Some(dir) = audio.parent() else {
        return false;
    };
    let cover = dir.join(format!(".{stem}.cover-art.jpg"));
    if img.save_with_format(&cover, image::ImageFormat::Jpeg).is_err() {
        let _ = std::fs::remove_file(&cover);
        return false;
    }
    let temp = dir.join(format!(".{stem}.cover-embed.{ext}"));
    let mut cmd = Command::new(tool);
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(audio)
        .arg("-i")
        .arg(&cover)
        .args(["-map", "0:a:0", "-map", "1:v:0", "-c:a", "copy", "-map_metadata", "0", "-c:v", "mjpeg", "-disposition:v:0", "attached_pic"]);
    if ext.eq_ignore_ascii_case("mp3") {
        cmd.args(["-id3v2_version", "3"]);
    }
    let ok = cmd
        .arg(&temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&cover);
    if ok && temp.metadata().map(|m| m.len() > 1024).unwrap_or(false) && std::fs::rename(&temp, audio).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&temp);
    false
}

pub fn find_ffprobe() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("DOWNTIFY_FFPROBE") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["assets/bin/ffprobe", "../assets/bin/ffprobe", "bin/ffprobe"] {
                let p = dir.join(rel);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let local = PathBuf::from("assets/bin/ffprobe");
    if local.is_file() {
        return Some(local);
    }
    if Command::new("ffprobe")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return Some(PathBuf::from("ffprobe"));
    }
    None
}

fn tag_value(tags: &serde_json::Map<String, serde_json::Value>, key: &str) -> String {
    for (name, value) in tags {
        if name.eq_ignore_ascii_case(key) {
            if let Some(s) = value.as_str() {
                return s.trim().to_string();
            }
        }
    }
    String::new()
}

fn tag_value_contains(tags: &serde_json::Map<String, serde_json::Value>, needle: &str) -> String {
    for (name, value) in tags {
        if name.to_lowercase().contains(needle) {
            if let Some(s) = value.as_str() {
                let text = s.trim();
                if !text.is_empty() {
                    return text.to_string();
                }
            }
        }
    }
    String::new()
}

/// Reads basic tags and length from one audio file with ffprobe. Falls back to
/// the file name when ffprobe is missing or the file has no tags.
pub fn probe_file(path: &Path) -> LocalTrack {
    let stem = file_stem(&path.to_string_lossy());
    let mut fallback_title = stem.clone();
    let mut fallback_artist = String::new();
    if let Some((artist, title)) = stem.split_once(" - ") {
        if !artist.trim().is_empty() && !title.trim().is_empty() {
            fallback_artist = artist.trim().to_string();
            fallback_title = title.trim().to_string();
        }
    }
    let mut out = LocalTrack {
        id: path_id(path),
        path: path.to_string_lossy().to_string(),
        title: fallback_title,
        artist: fallback_artist,
        ..Default::default()
    };
    if let Ok(meta) = std::fs::metadata(path) {
        out.size = meta.len() as i64;
        out.mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
    }
    if let Some(tool) = find_ffprobe() {
        let output = Command::new(tool)
            .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(output) = output {
            if output.status.success() {
                if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(format) = value.get("format") {
                        if let Some(d) = format.get("duration").and_then(|v| v.as_str()) {
                            out.duration = d.parse().unwrap_or(0.0);
                        }
                        if let Some(tags) = format.get("tags").and_then(|v| v.as_object()) {
                            let title = tag_value(tags, "title");
                            if !title.is_empty() {
                                out.title = title;
                            }
                            let mut artist = tag_value(tags, "artist");
                            if artist.is_empty() {
                                artist = tag_value(tags, "album_artist");
                            }
                            if !artist.is_empty() {
                                out.artist = artist;
                            }
                            let album = tag_value(tags, "album");
                            if !album.is_empty() {
                                out.album = album;
                            }
                            let album_artist = tag_value(tags, "album_artist");
                            if !album_artist.is_empty() {
                                out.album_artist = album_artist;
                            }
                            let track_no = tag_value(tags, "track");
                            if let Some(n) = track_no
                                .split('/')
                                .next()
                                .and_then(|n| n.trim().parse::<i32>().ok())
                            {
                                out.track_number = n;
                            }
                            let mut year = tag_value(tags, "year");
                            if year.is_empty() {
                                let date = tag_value(tags, "date");
                                year = date.chars().take(4).collect::<String>();
                            } else {
                                year = year.chars().take(4).collect::<String>();
                            }
                            if !year.trim().is_empty() {
                                out.year = year;
                            }
                            let genre = tag_value(tags, "genre");
                            if !genre.is_empty() {
                                out.genre = genre;
                            }
                            let mut isrc = tag_value(tags, "isrc");
                            if isrc.is_empty() {
                                isrc = tag_value(tags, "tsrc");
                            }
                            if isrc.is_empty() {
                                isrc = tag_value_contains(tags, "isrc");
                            }
                            if !isrc.is_empty() {
                                out.isrc = isrc.replace(['-', ' '], "").to_uppercase();
                            }
                        }
                    }
                    let mut embedded_cover = false;
                    if let Some(streams) = value.get("streams").and_then(|v| v.as_array()) {
                        for stream in streams {
                            let codec_type = stream.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
                            if codec_type == "video" {
                                let attached = stream
                                    .get("disposition")
                                    .and_then(|d| d.get("attached_pic"))
                                    .and_then(|v| v.as_i64())
                                    .unwrap_or(0)
                                    == 1;
                                let codec = stream.get("codec_name").and_then(|v| v.as_str()).unwrap_or("");
                                if attached || matches!(codec, "mjpeg" | "png" | "webp") {
                                    embedded_cover = true;
                                }
                            }
                            if codec_type == "audio" {
                                if out.duration <= 0.0 {
                                    if let Some(d) = stream.get("duration").and_then(|v| v.as_str()) {
                                        out.duration = d.parse().unwrap_or(0.0);
                                    }
                                }
                                if let Some(codec) = stream.get("codec_name").and_then(|v| v.as_str()) {
                                    out.codec = codec.to_string();
                                }
                            }
                        }
                    }
                    out.has_cover = embedded_cover || sibling_cover_path(path).is_some();
                }
            }
        }
    }
    out
}

fn path_id(path: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.to_string_lossy().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Normalizes artist and title for matching local files with library songs.
pub fn match_key(artist: &str, title: &str) -> String {
    format!("{}|{}", TextSearch::normalize(artist), TextSearch::normalize(title))
}

fn track_keys(track: &Track) -> Vec<String> {
    let title = track.display_title();
    let mut keys = Vec::new();
    let artist = track.display_artist();
    if !artist.trim().is_empty() {
        keys.push(match_key(&artist, &title));
    }
    for a in &track.artists {
        let key = match_key(a, &title);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if !track.album_artist.trim().is_empty() {
        let key = match_key(&track.album_artist, &title);
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// Sets `matched_id` on local files from the current library list. Local-only
/// rows have an empty `matched_id`.
pub fn rematch(local: &mut [LocalTrack], tracks: &[Track]) {
    use std::collections::HashMap;
    let mut map: HashMap<String, String> = HashMap::new();
    for t in tracks {
        if t.id.starts_with("local:") || t.id.starts_with("remote:") {
            continue;
        }
        for key in track_keys(t) {
            map.entry(key).or_insert_with(|| t.id.clone());
        }
    }
    for l in local.iter_mut() {
        let key = match_key(&l.artist, &l.display_title());
        l.matched_id = map.get(&key).cloned().unwrap_or_default();
    }
}

fn walk_audio(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            walk_audio(&path, out, depth + 1);
        } else if ft.is_file() && is_audio_path(&path) {
            out.push(path);
        }
    }
}

/// Looks through `folder` for audio files and reads basic metadata. Metadata
/// already kept for a file is used when the file has no tag for a field.
pub fn scan_folder_with_previous(folder: &Path, tracks: &[Track], previous: &[LocalTrack]) -> Result<Vec<LocalTrack>, String> {
    if !folder.is_dir() {
        return Err("The local music folder does not exist.".into());
    }
    let mut files = Vec::new();
    walk_audio(folder, &mut files, 0);
    files.sort();
    let mut local: Vec<LocalTrack> = files
        .iter()
        .map(|p| {
            let mut row = probe_file(p);
            let path_text = p.to_string_lossy();
            if let Some(old) = previous.iter().find(|l| l.path == path_text) {
                if row.title.trim().is_empty() || row.title == file_stem(&path_text) {
                    if !old.title.trim().is_empty() {
                        row.title = old.title.clone();
                    }
                }
                if row.artist.trim().is_empty() && !old.artist.trim().is_empty() {
                    row.artist = old.artist.clone();
                }
                if row.album.trim().is_empty() && !old.album.trim().is_empty() {
                    row.album = old.album.clone();
                }
                if row.album_artist.trim().is_empty() && !old.album_artist.trim().is_empty() {
                    row.album_artist = old.album_artist.clone();
                }
                if row.track_number == 0 {
                    row.track_number = old.track_number;
                }
                if row.year.trim().is_empty() && !old.year.trim().is_empty() {
                    row.year = old.year.clone();
                }
                if row.genre.trim().is_empty() && !old.genre.trim().is_empty() {
                    row.genre = old.genre.clone();
                }
                if row.isrc.trim().is_empty() && !old.isrc.trim().is_empty() {
                    row.isrc = old.isrc.clone();
                }
                if !row.has_cover && old.has_cover {
                    row.has_cover = true;
                }
                if row.duration <= 0.0 && old.duration > 0.0 {
                    row.duration = old.duration;
                }
            }
            row
        })
        .collect();
    rematch(&mut local, tracks);
    Ok(local)
}

pub fn scan_folder(folder: &Path, tracks: &[Track]) -> Result<Vec<LocalTrack>, String> {
    scan_folder_with_previous(folder, tracks, &[])
}

pub fn sanitize_name(text: &str, fallback: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(160).collect()
    }
}

pub fn file_base(artist: &str, title: &str) -> String {
    let artist = if artist.trim().is_empty() { "Unknown artist" } else { artist.trim() };
    let title = if title.trim().is_empty() { "Untitled" } else { title.trim() };
    sanitize_name(&format!("{artist} - {title}"), "song")
}

/// Target path in the local music folder for one song (flat, no folders).
pub fn destination_path(folder: &Path, artist: &str, title: &str, ext: &str) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err("Set a local music folder first. The folder must exist.".into());
    }
    let ext = ext.trim_start_matches('.').to_lowercase();
    let ext = if ext.is_empty() { "audio".to_string() } else { ext };
    Ok(folder.join(format!("{}.{}", file_base(artist, title), ext)))
}

fn is_various_artists(name: &str) -> bool {
    let key = TextSearch::normalize(name);
    matches!(key.as_str(), "various artists" | "various" | "va" | "v a")
}

fn filing_artist(artist: &str, album_artist: &str) -> String {
    let aa = album_artist.trim();
    if !aa.is_empty() && !is_various_artists(aa) {
        return aa.to_string();
    }
    let a = artist.trim();
    if !a.is_empty() {
        a.to_string()
    } else if !aa.is_empty() {
        aa.to_string()
    } else {
        "Unknown artist".to_string()
    }
}

/// `<folder>/<Artist>/<Album>/` for one song, as the server lays out a
/// library with "Organize by artist" and "Organize by album" on.
pub fn organized_dir(folder: &Path, artist: &str, album_artist: &str, album: &str) -> PathBuf {
    let artist_dir = sanitize_name(&filing_artist(artist, album_artist), "Unknown artist");
    let album_name = album.trim();
    let album_dir = sanitize_name(if album_name.is_empty() { "Unknown album" } else { album_name }, "Unknown album");
    folder.join(artist_dir).join(album_dir)
}

/// Target path in the local music folder for one song, in Artist/Album folders.
pub fn organized_path(
    folder: &Path,
    artist: &str,
    album_artist: &str,
    album: &str,
    title: &str,
    ext: &str,
) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err("Set a local music folder first. The folder must exist.".into());
    }
    let ext = ext.trim_start_matches('.').to_lowercase();
    let ext = if ext.is_empty() { "audio".to_string() } else { ext };
    let artist_for_file = if artist.trim().is_empty() { album_artist } else { artist };
    Ok(organized_dir(folder, artist, album_artist, album)
        .join(format!("{}.{}", file_base(artist_for_file, title), ext)))
}

fn normalize_path(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn relative_path(target: &Path, base: &Path) -> PathBuf {
    let t: Vec<_> = target.components().collect();
    let b: Vec<_> = base.components().collect();
    let mut same = 0;
    while same < t.len() && same < b.len() && t[same] == b[same] {
        same += 1;
    }
    let mut out = PathBuf::new();
    for _ in same..b.len() {
        out.push("..");
    }
    for comp in &t[same..] {
        out.push(comp.as_os_str());
    }
    out
}

fn free_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("song").to_string();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("audio").to_string();
    for n in 2..=9999 {
        let candidate = parent.join(format!("{stem} ({n}).{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    path
}

fn move_file(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    match std::fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(src, dest).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(src);
            Ok(())
        }
    }
}

/// Moves sibling sidecars (cover art, lyrics) with their audio file.
fn move_sidecars(src: &Path, dest: &Path, moved: &mut HashMap<PathBuf, PathBuf>) {
    let Some(src_stem) = src.file_stem().and_then(|s| s.to_str()) else { return };
    let Some(src_dir) = src.parent() else { return };
    let Some(dest_stem) = dest.file_stem().and_then(|s| s.to_str()) else { return };
    let Some(dest_dir) = dest.parent() else { return };
    let Ok(entries) = std::fs::read_dir(src_dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path == src {
            continue;
        }
        let same_stem = path.file_stem().and_then(|s| s.to_str()) == Some(src_stem);
        if !same_stem {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else { continue };
        if is_audio_path(&path) {
            continue;
        }
        let target = free_path(dest_dir.join(format!("{dest_stem}.{ext}")));
        if move_file(&path, &target).is_ok() {
            moved.insert(normalize_path(&path), normalize_path(&target));
        }
    }
}

fn update_m3u_after_moves(folder: &Path, moves: &HashMap<PathBuf, PathBuf>) -> usize {
    if moves.is_empty() {
        return 0;
    }
    let mut files = Vec::new();
    fn walk_playlists(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                walk_playlists(&p, out, depth + 1);
            } else if name.ends_with(".m3u") || name.ends_with(".m3u8") {
                out.push(p);
            }
        }
    }
    walk_playlists(folder, &mut files, 0);
    let mut updated = 0;
    for m3u in files {
        let Ok(text) = std::fs::read_to_string(&m3u) else { continue };
        let base = normalize_path(m3u.parent().unwrap_or(folder));
        let mut changed = false;
        let mut lines = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                lines.push(raw.to_string());
                continue;
            }
            let raw_path = Path::new(line);
            let resolved = if raw_path.is_absolute() {
                normalize_path(raw_path)
            } else {
                normalize_path(&base.join(raw_path))
            };
            if let Some(new_path) = moves.get(&resolved) {
                let rel = relative_path(new_path, &base);
                lines.push(rel.to_string_lossy().replace('\\', "/"));
                changed = true;
            } else {
                lines.push(raw.to_string());
            }
        }
        if changed {
            let content = lines.join("\n") + "\n";
            if std::fs::write(&m3u, content).is_ok() {
                updated += 1;
            }
        }
    }
    updated
}

fn remove_empty_dirs(folder: &Path) -> usize {
    fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect(&p, out, depth + 1);
                out.push(p);
            }
        }
    }
    let mut dirs = Vec::new();
    collect(folder, &mut dirs, 0);
    // Deepest folders first so parent folders become empty too.
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    let mut removed = 0;
    for dir in dirs {
        if std::fs::read_dir(&dir).map(|mut it| it.next().is_none()).unwrap_or(false)
            && std::fs::remove_dir(&dir).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// Summary of one pass of `organize_existing`.
#[derive(Clone, Debug, Default)]
pub struct OrganizeReport {
    pub moved: usize,
    pub already: usize,
    pub failed: usize,
    pub removed_folders: usize,
    pub playlists_updated: usize,
}

impl OrganizeReport {
    pub fn summary(&self) -> String {
        format!(
            "Moved {} songs into Artist/Album folders. {} were already in place. {} failed. Removed {} empty folders. Updated {} playlist files.",
            self.moved, self.already, self.failed, self.removed_folders, self.playlists_updated
        )
    }
}

/// Reads every audio file in `folder`, then moves it into
/// `<Artist>/<Album>/` folders. Cover art and lyrics sidecars move with it,
/// playlist files are rewritten for the new paths, and empty folders are removed.
pub fn organize_existing(folder: &Path) -> Result<OrganizeReport, String> {
    if !folder.is_dir() {
        return Err("The local music folder does not exist.".into());
    }
    let root = normalize_path(folder);
    let mut files = Vec::new();
    walk_audio(folder, &mut files, 0);
    files.sort();
    let mut report = OrganizeReport::default();
    let mut moves: HashMap<PathBuf, PathBuf> = HashMap::new();
    for src in files {
        let src_norm = normalize_path(&src);
        let row = probe_file(&src);
        let Some(ext) = src.extension().and_then(|e| e.to_str()) else {
            report.failed += 1;
            continue;
        };
        let mut target = match organized_path(
            &root,
            &row.artist,
            &row.album_artist,
            &row.album,
            &row.title,
            ext,
        ) {
            Ok(p) => p,
            Err(_) => {
                report.failed += 1;
                continue;
            }
        };
        let target_norm = normalize_path(&target);
        if src_norm == target_norm {
            report.already += 1;
            continue;
        }
        if target.exists() {
            target = free_path(target);
        }
        match move_file(&src, &target) {
            Ok(()) => {
                moves.insert(src_norm, normalize_path(&target));
                move_sidecars(&src, &target, &mut moves);
                report.moved += 1;
            }
            Err(_) => report.failed += 1,
        }
    }
    report.playlists_updated = update_m3u_after_moves(&root, &moves);
    report.removed_folders = remove_empty_dirs(&root);
    Ok(report)
}

/// Path of the M3U file for `playlist_name`, under `<folder>/Playlists/`.
/// This does not touch the disk; use it to check for an existing playlist file.
pub fn playlist_m3u_file(folder: &Path, playlist_name: &str) -> PathBuf {
    let name = sanitize_name(playlist_name, "playlist");
    folder.join("Playlists").join(format!("{name}.m3u"))
}

pub fn playlist_m3u_path(folder: &Path, playlist_name: &str) -> Result<PathBuf, String> {
    if !folder.is_dir() {
        return Err("Set a local music folder first. The folder must exist.".into());
    }
    let path = playlist_m3u_file(folder, playlist_name);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Counts the song paths in an M3U file.
pub fn m3u_entry_count(path: &Path) -> usize {
    let Ok(text) = std::fs::read_to_string(path) else { return 0 };
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count()
}

/// Finds the local file for a library track: first by matched id, then by
/// artist and title. Only files that still exist are returned.
pub fn find_local_for_track<'a>(rows: &'a [LocalTrack], track: &Track) -> Option<&'a LocalTrack> {
    let key = match_key(&track.display_artist(), &track.display_title());
    rows.iter().find(|l| {
        Path::new(&l.path).is_file()
            && ((!track.id.is_empty() && l.matched_id == track.id)
                || match_key(&l.display_artist(), &l.display_title()) == key)
    })
}

/// Writes a playlist file with paths relative to the M3U, like the server.
pub fn write_playlist_m3u(
    folder: &Path,
    playlist_name: &str,
    entries: &[(PathBuf, String, String, f64)],
) -> Result<PathBuf, String> {
    let path = playlist_m3u_path(folder, playlist_name)?;
    let base = path.parent().unwrap_or(folder);
    let mut lines = vec!["#EXTM3U".to_string()];
    for (file, title, artist, duration) in entries {
        if !file.is_file() {
            continue;
        }
        let secs = if *duration > 0.0 { duration.round() as i64 } else { -1 };
        let title = title.replace(['\r', '\n'], " ");
        let artist = artist.replace(['\r', '\n'], " ");
        let label = match (artist.trim().is_empty(), title.trim().is_empty()) {
            (false, false) => format!("{} - {}", artist.trim(), title.trim()),
            (false, true) => artist.trim().to_string(),
            (true, false) => title.trim().to_string(),
            (true, true) => String::new(),
        };
        if !label.is_empty() {
            lines.push(format!("#EXTINF:{secs},{label}"));
        }
        let rel = relative_path(&normalize_path(file), &normalize_path(base));
        lines.push(rel.to_string_lossy().replace('\\', "/"));
    }
    std::fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    Ok(path)
}

/// Builds a local row for a file that was just downloaded from the library.
pub fn local_row_from_track(path: &Path, track: &Track, matched_id: &str) -> LocalTrack {
    let mut row = probe_file(path);
    if !track.display_title().is_empty() {
        row.title = track.display_title();
    }
    if !track.display_artist().is_empty() {
        row.artist = track.display_artist();
    }
    if row.album.trim().is_empty() && !track.album.trim().is_empty() {
        row.album = track.album.clone();
    }
    if row.album_artist.trim().is_empty() && !track.album_artist.trim().is_empty() {
        row.album_artist = track.album_artist.clone();
    }
    if row.track_number == 0 {
        row.track_number = track.track_number;
    }
    if row.year.trim().is_empty() && !track.year.trim().is_empty() {
        row.year = track.year.clone();
    }
    if row.genre.trim().is_empty() && !track.genre.trim().is_empty() {
        row.genre = track.genre.clone();
    }
    if row.isrc.trim().is_empty() && !track.isrc.trim().is_empty() {
        row.isrc = track.isrc.clone();
    }
    if track.duration > 0.0 {
        row.duration = track.duration;
    }
    row.matched_id = matched_id.to_string();
    row
}

/// Writes the library song's tags into a downloaded audio file, replacing the
/// video title/channel tags from the audio helper. Uses the local ffmpeg and
/// keeps the original file if the rewrite fails.
pub fn write_track_metadata(audio: &Path, track: &Track) -> Option<PathBuf> {
    let tool = find_ffmpeg()?;
    let ext = audio.extension().and_then(|e| e.to_str())?.to_string();
    let stem = audio.file_stem().and_then(|s| s.to_str())?;
    let temp = audio.with_file_name(format!(".{stem}.downtify-tag.{ext}"));
    let mut cmd = Command::new(tool);
    cmd.args(["-y", "-v", "error", "-i"])
        .arg(audio)
        .args(["-map", "0:a:0", "-c:a", "copy", "-map_metadata", "-1"]);
    let mut add = |key: &str, value: &str| {
        let value = value.trim();
        if !value.is_empty() {
            cmd.arg("-metadata").arg(format!("{key}={value}"));
        }
    };
    add("title", &track.display_title());
    add("artist", &track.display_artist());
    add("album", &track.album);
    add("album_artist", &track.album_artist);
    if track.track_number > 0 {
        add("track", &track.track_number.to_string());
    }
    add("date", &track.year);
    add("genre", &track.genre);
    add("ISRC", &track.isrc);
    let ok = cmd
        .arg(&temp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && temp.metadata().map(|m| m.len() > 1024).unwrap_or(false) && std::fs::rename(&temp, audio).is_ok() {
        return Some(audio.to_path_buf());
    }
    let _ = std::fs::remove_file(&temp);
    None
}

/// Builds a local row for a file that was just downloaded from a remote search.
pub fn local_row_from_song(path: &Path, song: &crate::model::RemoteSong, matched_id: &str) -> LocalTrack {
    let mut row = probe_file(path);
    if !song.title.trim().is_empty() {
        row.title = song.title.clone();
    }
    if !song.artist().trim().is_empty() {
        row.artist = song.artist();
    }
    if row.album.trim().is_empty() && !song.album.trim().is_empty() {
        row.album = song.album.clone();
    }
    if row.year.trim().is_empty() && !song.year.trim().is_empty() {
        row.year = song.year.chars().take(4).collect::<String>();
    }
    if song.duration_seconds > 0 {
        row.duration = song.duration_seconds as f64;
    }
    row.matched_id = matched_id.to_string();
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_local_file_with_library_song() {
        let mut local = vec![LocalTrack {
            id: "abc".into(),
            path: "/music/a.flac".into(),
            title: "Song One".into(),
            artist: "The Artist".into(),
            ..Default::default()
        }];
        let tracks = vec![Track {
            id: "t1".into(),
            title: "Song One".into(),
            artist: "The Artist".into(),
            artists: vec!["The Artist".into()],
            ..Default::default()
        }];
        rematch(&mut local, &tracks);
        assert_eq!(local[0].matched_id, "t1");
    }

    #[test]
    fn builds_artist_album_paths_and_keeps_emoji() {
        let dir = std::env::temp_dir().join(format!("downtify-path-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = organized_path(&dir, "A/B", "A/B", "Album: One?", "Song 📈", ".MP3").unwrap();
        assert_eq!(p.strip_prefix(&dir).unwrap().to_string_lossy(), "A_B/Album_ One_/A_B - Song 📈.mp3");
        let p = organized_path(&dir, "Guest", "Various Artists", "", "Track", "flac").unwrap();
        assert_eq!(p.strip_prefix(&dir).unwrap().to_string_lossy(), "Guest/Unknown album/Guest - Track.flac");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_playlist_m3u_with_emoji_name_and_relative_paths() {
        let dir = std::env::temp_dir().join(format!("downtify-m3u-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let album = dir.join("Artist").join("Album");
        std::fs::create_dir_all(&album).unwrap();
        let song = album.join("Artist - Song.mp3");
        std::fs::write(&song, b"fake audio").unwrap();
        let title = "Finance Bro House Music 📈💸💼";
        let m3u = write_playlist_m3u(&dir, title, &[(song.clone(), "Song".into(), "Artist".into(), 125.4)]).unwrap();
        assert_eq!(m3u.file_name().unwrap().to_string_lossy(), format!("{title}.m3u"));
        let text = std::fs::read_to_string(&m3u).unwrap();
        assert!(text.starts_with("#EXTM3U\n#EXTINF:125,Artist - Song\n"));
        assert!(text.contains("../Artist/Album/Artist - Song.mp3"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn organizes_existing_music_and_updates_playlists() {
        let dir = std::env::temp_dir().join(format!("downtify-organize-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("raw")).unwrap();
        let src = dir.join("raw").join("Artist Name - Song Title.mp3");
        std::fs::write(&src, b"fake audio").unwrap();
        std::fs::write(dir.join("raw").join("Artist Name - Song Title.jpg"), b"cover").unwrap();
        let old_m3u = write_playlist_m3u(
            &dir,
            "Mix",
            &[(src.clone(), "Song Title".into(), "Artist Name".into(), 100.0)],
        )
        .unwrap();
        let report = organize_existing(&dir).unwrap();
        assert_eq!(report.moved, 1);
        assert_eq!(report.failed, 0);
        assert!(report.removed_folders >= 1);
        assert_eq!(report.playlists_updated, 1);
        let dest = dir.join("Artist Name").join("Unknown album").join("Artist Name - Song Title.mp3");
        assert!(dest.is_file());
        assert!(!src.exists());
        assert!(!dir.join("raw").exists());
        assert!(dir.join("Artist Name").join("Unknown album").join("Artist Name - Song Title.jpg").is_file());
        let text = std::fs::read_to_string(&old_m3u).unwrap();
        assert!(text.contains("../Artist Name/Unknown album/Artist Name - Song Title.mp3"));
        let again = organize_existing(&dir).unwrap();
        assert_eq!(again.moved, 0);
        assert_eq!(again.already, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scans_folder_and_handles_name_fallback() {
        let dir = std::env::temp_dir().join(format!("downtify-local-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("Artist Name - Song Title.mp3"), b"not real audio").unwrap();
        std::fs::write(dir.join("notes.txt"), b"skip me").unwrap();
        let tracks = vec![Track {
            id: "t9".into(),
            title: "Song Title".into(),
            artist: "Artist Name".into(),
            ..Default::default()
        }];
        let rows = scan_folder(&dir, &tracks).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].artist, "Artist Name");
        assert_eq!(rows[0].title, "Song Title");
        assert_eq!(rows[0].matched_id, "t9");
        let only = rows[0].to_track();
        assert!(only.id.starts_with("local:"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
