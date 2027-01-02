//! Wire shapes of the mobile client contract (api_version 1).
//! Unknown fields are ignored and missing ones take defaults.

use crate::model::{Playlist, Track};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DeviceDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PairedServerDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct UserDto {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub role: String,
}

/// `POST /api/auth/pair` and `POST /api/auth/token`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct PairResponse {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub device: DeviceDto,
    #[serde(default)]
    pub server: PairedServerDto,
    #[serde(default)]
    pub user: Option<UserDto>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LibraryPageDto {
    #[serde(default)]
    pub cursor: i64,
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub tracks: Vec<TrackDto>,
    #[serde(default)]
    pub deleted: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TrackDto {
    #[serde(default)]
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
    #[serde(default, rename = "album_artist")]
    pub album_artist: String,
    #[serde(default, rename = "album_id")]
    pub album_id: String,
    #[serde(default, rename = "artist_id")]
    pub artist_id: String,
    #[serde(default, rename = "track_number")]
    pub track_number: i32,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub isrc: String,
    #[serde(default, rename = "spotify_id")]
    pub spotify_id: String,
    #[serde(default, rename = "youtube_id")]
    pub youtube_id: String,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub bitrate: i32,
    #[serde(default, rename = "sample_rate")]
    pub sample_rate: i32,
    #[serde(default)]
    pub channels: i32,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub added: i64,
    #[serde(default, rename = "has_cover")]
    pub has_cover: bool,
    #[serde(default)]
    pub playlists: Vec<String>,
}

impl TrackDto {
    pub fn to_model(self) -> Track {
        Track {
            id: self.id,
            file: self.file,
            title: self.title,
            artist: self.artist,
            artists: self.artists,
            album: self.album,
            album_artist: self.album_artist,
            album_id: self.album_id,
            artist_id: self.artist_id,
            track_number: self.track_number,
            year: self.year,
            genre: self.genre,
            isrc: self.isrc,
            spotify_id: self.spotify_id,
            youtube_id: self.youtube_id,
            duration: self.duration,
            codec: self.codec,
            bitrate: self.bitrate,
            sample_rate: self.sample_rate,
            channels: self.channels,
            size: self.size,
            added: self.added,
            has_cover: self.has_cover,
            playlists: self.playlists,
            video_id: String::new(),
            cover_url: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PlaylistDto {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub count: i32,
    #[serde(default)]
    pub cover: String,
    #[serde(default, rename = "track_ids")]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub favorite: Option<bool>,
    #[serde(default, rename = "display_name")]
    pub display_name: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub visibility: String,
    #[serde(default, rename = "shared_with_me")]
    pub shared_with_me: bool,
    #[serde(default)]
    pub followed: bool,
    #[serde(default)]
    pub shared_with: Vec<String>,
    #[serde(default)]
    pub editors: Vec<String>,
    #[serde(default, rename = "can_edit_tracks")]
    pub can_edit_tracks: bool,
    #[serde(default, rename = "new")]
    pub is_new: bool,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub mine: Option<bool>,
}

impl PlaylistDto {
    pub fn to_model(self) -> Playlist {
        Playlist {
            name: self.name,
            liked: self.liked,
            cover: self.cover,
            track_ids: self.track_ids,
            favorite: self.favorite.unwrap_or(false),
            display_name: self.display_name,
            source_url: String::new(),
            source: String::new(),
            youtube_id: String::new(),
            owner: self.owner,
            visibility: if self.visibility.trim().is_empty() {
                "private".to_string()
            } else {
                self.visibility
            },
            shared_with_me: self.shared_with_me,
            followed: self.followed,
            shared_with: self.shared_with,
            editors: self.editors,
            can_edit_tracks: self.can_edit_tracks,
            new: self.is_new,
            manual: self.manual,
            mine: self.mine.unwrap_or(true),
            favorite_supported: self.favorite.is_some(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LikesDto {
    #[serde(default, rename = "track_ids")]
    pub track_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LyricsDto {
    #[serde(default)]
    pub synced: String,
    #[serde(default)]
    pub plain: String,
}
