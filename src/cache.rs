//! Local cache size limits and cleanup. Saved library metadata and playlists
//! live in the app config file; cover art and stream audio live in the cache
//! folder. The cache is kept inside a user-set limit so there is always room
//! for the core library data.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CacheStats {
    pub covers_bytes: u64,
    pub covers_files: u64,
    pub stream_bytes: u64,
    pub stream_files: u64,
}

impl CacheStats {
    pub fn total_bytes(&self) -> u64 {
        self.covers_bytes + self.stream_bytes
    }
}

pub fn cache_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Downtify").map(|d| d.cache_dir().to_path_buf())
}

pub fn covers_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join("covers"))
}

pub fn stream_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join("stream"))
}

fn dir_stats(dir: &Path) -> (u64, u64) {
    let mut bytes = 0;
    let mut files = 0;
    let Ok(entries) = std::fs::read_dir(dir) else { return (0, 0) };
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                bytes += meta.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

pub fn stats() -> CacheStats {
    let (covers_bytes, covers_files) = covers_dir().map(|d| dir_stats(&d)).unwrap_or((0, 0));
    let (stream_bytes, stream_files) = stream_dir().map(|d| dir_stats(&d)).unwrap_or((0, 0));
    CacheStats { covers_bytes, covers_files, stream_bytes, stream_files }
}

pub fn clear_covers() -> u64 {
    let Some(dir) = covers_dir() else { return 0 };
    let (bytes, _) = dir_stats(&dir);
    let Ok(entries) = std::fs::read_dir(&dir) else { return 0 };
    for entry in entries.flatten() {
        if entry.metadata().map(|m| m.is_file()).unwrap_or(false) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    bytes
}

pub fn clear_stream() -> u64 {
    let Some(dir) = stream_dir() else { return 0 };
    let (bytes, _) = dir_stats(&dir);
    let Ok(entries) = std::fs::read_dir(&dir) else { return 0 };
    for entry in entries.flatten() {
        if entry.metadata().map(|m| m.is_file()).unwrap_or(false) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    bytes
}

/// Removes the oldest files in `dir` until the total is at or below `max_bytes`.
/// Files changed in the last `keep_recent_secs` seconds are protected so live
/// playback and fresh downloads are not touched.
pub fn prune_dir(dir: &Path, max_bytes: u64, keep_recent_secs: u64) -> u64 {
    let mut files: Vec<(u64, u64, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        total += meta.len();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        files.push((modified, meta.len(), entry.path()));
    }
    files.sort_by_key(|(t, _, _)| *t);
    let mut removed = 0u64;
    for (modified, len, path) in files {
        if total <= max_bytes {
            break;
        }
        if now.saturating_sub(modified) < keep_recent_secs {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
            removed += 1;
        }
    }
    removed
}

/// Removes the oldest files in `dir` until at most `max_files` remain.
pub fn prune_dir_count(dir: &Path, max_files: usize, keep_recent_secs: u64) -> u64 {
    let mut files: Vec<(u64, u64, PathBuf)> = Vec::new();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() || !looks_cached_stream(&entry.file_name().to_string_lossy()) {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        files.push((modified, meta.len(), entry.path()));
    }
    if files.len() <= max_files {
        return 0;
    }
    files.sort_by_key(|(t, _, _)| *t);
    let mut remaining = files.len();
    let mut removed = 0u64;
    for (modified, _len, path) in files {
        if remaining <= max_files {
            break;
        }
        if now.saturating_sub(modified) < keep_recent_secs {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
            remaining -= 1;
        }
    }
    removed
}

fn looks_cached_stream(name: &str) -> bool {
    !name.ends_with(".part") && !name.contains(".ytdl") && !name.ends_with(".temp")
}

/// The stream cache gets 65% of the limit and cover art gets 35%. The limit
/// has a floor of 64 MB so the app stays useful with a small setting. It also
/// keeps at most `stream_songs` streamed songs, oldest removed first.
pub fn enforce_limits(limit_mb: u32, stream_songs: u32) -> CacheStats {
    let limit = (limit_mb.max(64) as u64) * 1024 * 1024;
    let stream_budget = limit * 65 / 100;
    let cover_budget = limit - stream_budget;
    if let Some(dir) = stream_dir() {
        prune_dir(&dir, stream_budget, 600);
        prune_dir_count(&dir, stream_songs.max(1) as usize, 0);
    }
    if let Some(dir) = covers_dir() {
        prune_dir(&dir, cover_budget, 5);
    }
    stats()
}

pub fn enforce_budget(limit_mb: u32) -> CacheStats {
    enforce_limits(limit_mb, u32::MAX)
}

pub fn stream_budget_bytes(limit_mb: u32) -> u64 {
    let limit = (limit_mb.max(64) as u64) * 1024 * 1024;
    limit * 65 / 100
}

/// Keeps a folder while it is young. Used by tests.
pub fn prune_dir_after(dir: &Path, max_bytes: u64, age: Duration) {
    let secs = age.as_secs();
    prune_dir(dir, max_bytes, secs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prunes_oldest_stream_songs_over_count() {
        let dir = std::env::temp_dir().join(format!("downtify-cache-count-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..5 {
            std::fs::write(dir.join(format!("vid{n}.mp3")), vec![0u8; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }
        let removed = prune_dir_count(&dir, 2, 0);
        assert!(removed >= 3);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prunes_oldest_files_over_limit() {
        let dir = std::env::temp_dir().join(format!("downtify-cache-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..5 {
            let p = dir.join(format!("f{n}.bin"));
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            std::thread::sleep(Duration::from_millis(15));
        }
        // Make old enough that keep_recent does not protect them.
        let removed = prune_dir(&dir, 250, 0);
        assert!(removed >= 2);
        let (bytes, _) = dir_stats(&dir);
        assert!(bytes <= 250);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
