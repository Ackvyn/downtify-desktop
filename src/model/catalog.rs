use serde::{Deserialize, Deserializer, Serialize};
use url::Url;

fn null_to_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}


/// Where a song found through the server's search comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogSource {
    Spotify,
    YouTube,
    Deezer,
    TextSearch,
    #[default]
    Other,
}

impl CatalogSource {
    pub fn of(wire: &str) -> CatalogSource {
        match wire {
            "spotify" => CatalogSource::Spotify,
            "youtube" | "youtube-music" => CatalogSource::YouTube,
            "deezer" => CatalogSource::Deezer,
            "text_search" => CatalogSource::TextSearch,
            _ => CatalogSource::Other,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            CatalogSource::Spotify => "Spotify",
            CatalogSource::YouTube => "YouTube",
            CatalogSource::Deezer => "Deezer",
            CatalogSource::TextSearch => "Text search",
            CatalogSource::Other => "Other",
        }
    }
}

/// A song the server can download, not in the library yet. `raw` is the server's own object.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteSong {
    pub id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: String,
    pub cover_url: String,
    pub duration_seconds: i32,
    pub url: String,
    pub source: CatalogSource,
    pub preview_url: String,
    pub year: String,
    pub raw: String,
    /// Deezer ids when known, for "Go to artist" / "Go to album".
    pub artist_id: String,
    pub album_id: String,
}

impl RemoteSong {
    pub fn artist(&self) -> String {
        self.artists.join(", ")
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteAlbum {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover_url: String,
    pub year: String,
    pub url: String,
    pub release_type: String,
}

impl RemoteAlbum {
    /// Key of this album's page: Deezer id, album link, or a Deezer search.
    pub fn page_key(&self) -> String {
        if !self.id.is_empty() && self.id.chars().all(|c| c.is_ascii_digit()) {
            self.id.clone()
        } else if !self.url.trim().is_empty() {
            format!("url:{}", self.url)
        } else {
            format!("search:{}\t{}", self.artist, self.title)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkKind {
    Track,
    Album,
    Playlist,
    Artist,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResolvedLink {
    pub url: String,
    pub kind: LinkKind,
    pub name: String,
    pub subtitle: String,
    pub cover_url: String,
    pub year: String,
    pub tracks: Vec<RemoteSong>,
    pub albums: Vec<RemoteAlbum>,
}

const SPOTIFY_HOSTS: [&str; 2] = ["open.spotify.com", "play.spotify.com"];
const YOUTUBE_HOSTS: [&str; 5] = ["music.youtube.com", "youtube.com", "www.youtube.com", "m.youtube.com", "youtu.be"];
const DEEZER_HOSTS: [&str; 3] = ["www.deezer.com", "deezer.com", "link.deezer.com"];

/// Links the server can resolve: Spotify, YouTube (Music), and Deezer.
pub struct CatalogLinks;

impl CatalogLinks {
    pub fn is_link(text: &str) -> bool {
        let Some(url) = Self::parse(text) else {
            return false;
        };
        let Some(host) = url.host_str().map(|h| h.to_lowercase()) else {
            return false;
        };
        let path = url.path();
        if SPOTIFY_HOSTS.contains(&host.as_str()) {
            ["track", "album", "playlist", "artist"].iter().any(|k| path.contains(&format!("/{k}/")))
        } else if YOUTUBE_HOSTS.contains(&host.as_str()) {
            host == "youtu.be" || ["/watch", "/playlist", "/browse/", "/channel/", "/@"].iter().any(|p| path.starts_with(p))
        } else if DEEZER_HOSTS.contains(&host.as_str()) {
            host == "link.deezer.com"
                || ["track", "album", "playlist", "artist"].iter().any(|k| path.contains(&format!("/{k}/")))
        } else {
            false
        }
    }

    pub fn is_playlist(url: &str) -> bool {
        Self::parse(url).map(|u| u.path().contains("/playlist")).unwrap_or(false)
    }

    fn parse(text: &str) -> Option<Url> {
        let trimmed = text.trim();
        if trimmed.contains(' ') || !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            return None;
        }
        Url::parse(trimmed).ok()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerJobStatus {
    #[default]
    Queued,
    Downloading,
    Done,
    Error,
}

impl ServerJobStatus {
    pub fn is_active(self) -> bool {
        matches!(self, ServerJobStatus::Queued | ServerJobStatus::Downloading)
    }
    pub fn of(wire: &str) -> ServerJobStatus {
        match wire {
            "downloading" => ServerJobStatus::Downloading,
            "done" => ServerJobStatus::Done,
            "error" => ServerJobStatus::Error,
            _ => ServerJobStatus::Queued,
        }
    }
}

/// A song in the server's download queue (`GET /api/queue`).
#[derive(Clone, Debug)]
pub struct ServerJob {
    pub song_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: String,
    pub status: ServerJobStatus,
    pub progress: f32,
    pub message: String,
    pub position: Option<i32>,
    pub provider: String,
    pub filename: String,
    /// The job's song object as JSON, used to retry a failed download.
    pub raw: String,
}

/// One artist in the Discover chart (`GET /api/discover/chart`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ChartArtist {
    pub id: String,
    pub name: String,
    pub cover_url: String,
}

/// One playlist in the Discover chart.
#[derive(Clone, Debug, Default)]
pub struct ChartPlaylist {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub cover_url: String,
}

/// The global chart: trending tracks, albums, artists and playlists.
#[derive(Clone, Debug, Default)]
pub struct ChartPage {
    pub tracks: Vec<RemoteSong>,
    pub albums: Vec<RemoteAlbum>,
    pub artists: Vec<ChartArtist>,
    pub playlists: Vec<ChartPlaylist>,
}

/// An artist summary from a Deezer search or related list.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteArtistInfo {
    pub id: String,
    pub name: String,
    pub cover_url: String,
    pub fans: u64,
    pub album_count: u32,
    pub url: String,
}

/// Everything an artist page shows. Deezer's public API supplies the rows.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteArtistPage {
    pub info: RemoteArtistInfo,
    pub top_songs: Vec<RemoteSong>,
    pub albums: Vec<RemoteAlbum>,
    pub related: Vec<ChartArtist>,
}

/// An album's own details on top of its summary row.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteAlbumDetail {
    pub album: RemoteAlbum,
    pub artist_id: String,
    pub release_date: String,
    pub label: String,
    pub genres: Vec<String>,
    pub duration: u32,
    pub track_count: u32,
}

/// Everything an album page shows.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteAlbumPage {
    pub detail: RemoteAlbumDetail,
    pub tracks: Vec<RemoteSong>,
    pub more_by: Vec<RemoteAlbum>,
}

/// Saved artist profile from `GET /api/artists/profile`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArtistProfile {
    #[serde(default, deserialize_with = "null_to_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub bio: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub origin: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub born_or_formed: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub genre: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub is_group: Option<bool>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub banner_bg_color: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub platforms_id: std::collections::HashMap<String, String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub social: std::collections::HashMap<String, String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub related_artists: Vec<String>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub current_cover: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub current_cover_banner: String,
}

/// Saved artist photo and banner from `GET /api/artists/art`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArtistArt {
    #[serde(default, deserialize_with = "null_to_default")]
    pub photo_url: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub banner_url: String,
    #[serde(default, deserialize_with = "null_to_default")]
    pub photo_version: Option<i64>,
    #[serde(default, deserialize_with = "null_to_default")]
    pub banner_version: Option<i64>,
}

/// One photo or banner candidate from the server's art search.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArtistArtCandidate {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub image_url: String,
}
