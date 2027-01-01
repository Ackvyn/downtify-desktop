//! Pure domain model — direct port of `:core:model` from the Android app.

pub mod catalog;
pub mod collections;
pub mod formatting;
pub mod library_grouping;
pub mod listen_counter;
pub mod loudness;
pub mod lyrics;
pub mod pairing_uri;
pub mod queue;
pub mod server_address;
pub mod server_info;
pub mod stream_quality;
pub mod streams;
pub mod text_search;
pub mod track;

pub use catalog::*;
pub use collections::*;
pub use formatting::*;
pub use library_grouping::*;
pub use listen_counter::*;
pub use loudness::*;
pub use lyrics::*;
pub use pairing_uri::*;
pub use queue::*;
pub use server_address::*;
pub use server_info::*;
pub use stream_quality::*;
pub use streams::*;
pub use text_search::*;
pub use track::*;

use serde::{Deserialize, Serialize};

/// Where the queue came from (shown in Now Playing, recorded for Home).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackContext {
    #[serde(rename = "type")]
    pub kind: PlaybackContextType,
    pub ref_id: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackContextType {
    #[default]
    Album,
    Artist,
    Playlist,
    Liked,
    Songs,
}

/// Something the user played from, for Home's "Jump back in".
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentContext {
    #[serde(rename = "type")]
    pub kind: PlaybackContextType,
    pub ref_id: String,
    pub title: String,
    pub cover_track_id: Option<String>,
    pub played_at: i64,
}

impl RecentContext {
    pub fn key(&self) -> String {
        format!("{:?}:{}", self.kind, self.ref_id)
    }
}

/// One answer of the `/api/v1/library` change feed.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct LibraryPage {
    #[serde(default)]
    pub cursor: i64,
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub tracks: Vec<crate::network::dto::TrackDto>,
    #[serde(default)]
    pub deleted: Vec<String>,
}

/// The typeface the app's text uses (Settings › Appearance).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppFont {
    #[default]
    GoogleSansFlex,
    Downtify,
    System,
}

impl AppFont {
    pub fn of(name: &str) -> AppFont {
        match name {
            "Downtify" => AppFont::Downtify,
            "System" => AppFont::System,
            "GoogleSansFlex" => AppFont::GoogleSansFlex,
            _ => AppFont::default(),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            AppFont::GoogleSansFlex => "Google Sans Flex",
            AppFont::Downtify => "Downtify classic",
            AppFont::System => "System",
        }
    }
}
