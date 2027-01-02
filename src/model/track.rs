use serde::{Deserialize, Serialize};

/// One library track, as the server's `/api/v1/library` feed describes it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_artist: String,
    #[serde(default)]
    pub album_id: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub track_number: i32,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub isrc: String,
    #[serde(default)]
    pub spotify_id: String,
    #[serde(default)]
    pub youtube_id: String,
    /// Video id for a direct YouTube song or a resolved offline fallback.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub video_id: String,
    /// Cover address for a direct YouTube song.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cover_url: String,
    /// Length in seconds.
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub codec: String,
    /// Bits per second.
    #[serde(default)]
    pub bitrate: i32,
    #[serde(default)]
    pub sample_rate: i32,
    #[serde(default)]
    pub channels: i32,
    /// Bytes.
    #[serde(default)]
    pub size: i64,
    /// Unix seconds when the file was added to the library.
    #[serde(default)]
    pub added: i64,
    #[serde(default)]
    pub has_cover: bool,
    #[serde(default)]
    pub playlists: Vec<String>,
}

impl Track {
    /// What to show as the title: the tag, else the file name without extension.
    pub fn display_title(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        let file = self.file.rsplit('/').next().unwrap_or(&self.file);
        let stem = match file.rfind('.') {
            Some(i) if i > 0 => &file[..i],
            _ => file,
        };
        stem.to_string()
    }

    pub fn display_artist(&self) -> String {
        if self.artist.trim().is_empty() {
            self.album_artist.clone()
        } else {
            self.artist.clone()
        }
    }

    /// File format shown in song tables, like the web TrackList: the file
    /// extension in capitals, else the codec tag.
    pub fn display_format(&self) -> String {
        let file = self.file.rsplit('/').next().unwrap_or("");
        if let Some((_, ext)) = file.rsplit_once('.') {
            let ext = ext.trim();
            if !ext.is_empty()
                && ext.len() <= 5
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
            {
                return ext.to_uppercase();
            }
        }
        self.codec.trim().to_uppercase()
    }

    pub fn is_lossless(&self) -> bool {
        matches!(self.codec.to_lowercase().as_str(), "flac" | "alac" | "wav")
    }
}
