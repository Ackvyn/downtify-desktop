use crate::model::track::Track;
use serde::{Deserialize, Serialize};

/// Tracks grouped by `album_id`.
#[derive(Clone, Debug)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub year: String,
    pub tracks: Vec<Track>,
    /// One track whose cover art is used for the whole album.
    pub cover_id: Option<String>,
    /// Unix seconds: when the newest of its tracks was added.
    pub added: i64,
}

impl Album {
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }
    pub fn duration(&self) -> f64 {
        self.tracks.iter().map(|t| t.duration).sum()
    }
    /// A track whose cover stands for the album, or None when none has one.
    pub fn cover_track_id(&self) -> Option<String> {
        self.cover_id
            .clone()
            .filter(|id| self.tracks.iter().any(|t| &t.id == id && t.has_cover))
            .or_else(|| self.tracks.iter().find(|t| t.has_cover).map(|t| t.id.clone()))
    }
}

/// Tracks grouped by `artist_id`.
#[derive(Clone, Debug)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
}

impl Artist {
    pub fn cover_track_id(&self) -> Option<String> {
        self.albums
            .iter()
            .find_map(|a| a.cover_track_id())
            .or_else(|| self.tracks.iter().find(|t| t.has_cover).map(|t| t.id.clone()))
    }
}

/// A playlist the server lists, with its tracks in playlist order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub cover: String,
    #[serde(default, rename = "trackIds")]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default, rename = "displayName")]
    pub display_name: String,
    /// Source link of a linked playlist (for example a YouTube Music playlist).
    #[serde(default)]
    pub source_url: String,
    /// Source service name when known: `youtube_music`, `spotify` or `deezer`.
    #[serde(default)]
    pub source: String,
    /// YouTube playlist id when known.
    #[serde(default)]
    pub youtube_id: String,
    /// Who owns the playlist; empty when the server does not say.
    #[serde(default)]
    pub owner: String,
    /// `private`, `shared` or `public`.
    #[serde(default)]
    pub visibility: String,
    /// True when someone shared this playlist with the signed-in user.
    #[serde(default)]
    pub shared_with_me: bool,
    /// True when the signed-in user follows this public playlist.
    #[serde(default)]
    pub followed: bool,
    /// Usernames this playlist is shared with (owners and admins get this).
    #[serde(default)]
    pub shared_with: Vec<String>,
    /// Usernames that may add and remove songs.
    #[serde(default)]
    pub editors: Vec<String>,
    /// True when the signed-in user may add and remove songs.
    #[serde(default)]
    pub can_edit_tracks: bool,
    /// True until the user opens a playlist shared with them.
    #[serde(default)]
    pub new: bool,
    /// True when the server says this playlist was made in the Library.
    #[serde(default)]
    pub manual: bool,
    /// Whether the server lets the signed-in user change this playlist.
    /// Old servers do not send it, so the playlist is treated as their own.
    #[serde(default = "default_mine")]
    pub mine: bool,
    #[serde(skip)]
    pub favorite_supported: bool,
}

fn default_mine() -> bool {
    true
}

impl Playlist {
    pub fn title(&self) -> String {
        if self.display_name.trim().is_empty() {
            self.name.clone()
        } else {
            self.display_name.clone()
        }
    }

    /// A YouTube playlist link when this playlist is linked to one.
    pub fn youtube_url(&self) -> Option<String> {
        let url = self.source_url.trim();
        if !url.is_empty() && (url.contains("youtube.com") || url.contains("youtu.be")) && url.contains("list=") {
            return Some(url.to_string());
        }
        let id = self.youtube_id.trim();
        if !id.is_empty() && (self.source.contains("youtube") || url.is_empty()) {
            return Some(format!("https://www.youtube.com/playlist?list={id}"));
        }
        None
    }
}
