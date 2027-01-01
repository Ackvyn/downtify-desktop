use crate::model::catalog::{CatalogSource, RemoteSong};

/// Percent-encode one URL path segment or query value (space as `%20`).
pub fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A song that isn't in the library, played in full from the server's stream cache.
pub struct StreamIds;

const STREAM_PREFIX: &str = "stream:";

impl StreamIds {
    pub fn media_id(video_id: &str) -> String {
        format!("{STREAM_PREFIX}{video_id}")
    }
    pub fn is_stream(media_id: &str) -> bool {
        media_id.starts_with(STREAM_PREFIX)
    }
    pub fn video_id_of(media_id: &str) -> Option<&str> {
        if !Self::is_stream(media_id) {
            return None;
        }
        let rest = &media_id[STREAM_PREFIX.len()..];
        (!rest.trim().is_empty()).then_some(rest)
    }
}

/// Resolving a song to the YouTube video the server streams.
pub struct StreamVideo;

const YOUTUBE_HOSTS: [&str; 4] = ["music.youtube.com", "youtube.com", "www.youtube.com", "m.youtube.com"];

impl StreamVideo {
    pub fn is_video_id(text: &str) -> bool {
        text.len() == 11 && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }

    /// The video id to stream without asking the server.
    pub fn video_id_of(song: &RemoteSong) -> Option<String> {
        if song.source == CatalogSource::YouTube && Self::is_video_id(&song.id) {
            return Some(song.id.clone());
        }
        if !is_youtube_watch_url(&song.url) {
            return None;
        }
        let query = song.url.split_once('?').map(|(_, q)| q).unwrap_or("");
        let v = query
            .split('&')
            .find_map(|part| part.strip_prefix("v="))
            .unwrap_or("");
        Self::is_video_id(v).then(|| v.to_string())
    }

    /// `/api/stream/file?video_id=…` on `base_url`: cached audio served by the server.
    pub fn file_url(base_url: &str, video_id: &str) -> String {
        format!(
            "{}/api/stream/file?video_id={}",
            base_url.trim_end_matches('/'),
            encode_component(video_id)
        )
    }
}

fn is_youtube_watch_url(url: &str) -> bool {
    if !url.contains("watch") {
        return false;
    }
    let host = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
        .to_lowercase();
    YOUTUBE_HOSTS.contains(&host.as_str())
}
