//! Lenient parsing of the web API's song, album and queue objects (port of `CatalogJson.kt`).
//! They come from several providers and are not versioned like `/api/v1`.

use crate::model::{
    CatalogSource, LinkKind, RemoteAlbum, RemoteSong, ResolvedLink, ServerJob, ServerJobStatus,
};
use serde_json::Value;

fn string(obj: &Value, key: &str) -> String {
    match obj.get(key) {
        Some(Value::String(s)) => {
            if s == "null" {
                String::new()
            } else {
                s.clone()
            }
        }
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn number(obj: &Value, key: &str) -> Option<f64> {
    match obj.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => s.parse::<f64>().ok(),
        _ => None,
    }
}

pub fn songs(array: &[Value]) -> Vec<RemoteSong> {
    array.iter().filter_map(song).collect()
}

pub fn song(obj: &Value) -> Option<RemoteSong> {
    if !obj.is_object() {
        return None;
    }
    let url = string(obj, "url");
    let mut id = string(obj, "song_id");
    if id.is_empty() {
        id = url.clone();
    }
    if id.is_empty() {
        return None;
    }
    let mut artists: Vec<String> = obj
        .get("artists")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if artists.is_empty() {
        artists = string(obj, "artist")
            .split(", ")
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
    }
    let mut title = string(obj, "name");
    if title.is_empty() {
        title = string(obj, "title");
    }
    let mut album = string(obj, "album_name");
    if album.is_empty() {
        album = string(obj, "album");
    }
    Some(RemoteSong {
        id,
        title,
        artists,
        album,
        cover_url: string(obj, "cover_url"),
        duration_seconds: number(obj, "duration").unwrap_or(0.0) as i32,
        url,
        source: CatalogSource::of(&string(obj, "source")),
        preview_url: string(obj, "preview_url"),
        year: string(obj, "year"),
        raw: obj.to_string(),
        artist_id: {
            let id = string(obj, "deezer_artist_id");
            if id.is_empty() { string(obj.get("artist").unwrap_or(&Value::Null), "id") } else { id }
        },
        album_id: {
            let id = string(obj, "deezer_album_id");
            if id.is_empty() { string(obj.get("album").unwrap_or(&Value::Null), "id") } else { id }
        },
    })
}

pub fn albums(array: &[Value]) -> Vec<RemoteAlbum> {
    array.iter().filter_map(album).collect()
}

pub fn album(obj: &Value) -> Option<RemoteAlbum> {
    if !obj.is_object() {
        return None;
    }
    let url = string(obj, "url");
    if url.is_empty() {
        return None;
    }
    let mut id = string(obj, "album_id");
    if id.is_empty() {
        id = string(obj, "id");
    }
    if id.is_empty() {
        id = url.clone();
    }
    let mut title = string(obj, "name");
    if title.is_empty() {
        title = string(obj, "title");
    }
    let mut artist = string(obj, "artist");
    if artist.is_empty() {
        artist = obj
            .get("artists")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
    }
    Some(RemoteAlbum {
        id,
        title,
        artist,
        cover_url: string(obj, "cover_url"),
        year: string(obj, "year"),
        url,
        release_type: string(obj, "release_type"),
    })
}

pub fn resolved(url: &str, obj: &Value) -> ResolvedLink {
    let kind = match string(obj, "kind").as_str() {
        "album" => LinkKind::Album,
        "playlist" => LinkKind::Playlist,
        "artist" => LinkKind::Artist,
        _ => LinkKind::Track,
    };
    ResolvedLink {
        url: url.to_string(),
        kind,
        name: string(obj, "name"),
        subtitle: string(obj, "subtitle"),
        cover_url: string(obj, "cover_url"),
        year: string(obj, "year"),
        tracks: obj.get("tracks").and_then(|v| v.as_array()).map(|a| songs(a)).unwrap_or_default(),
        albums: obj.get("albums").and_then(|v| v.as_array()).map(|a| albums(a)).unwrap_or_default(),
    }
}

pub fn jobs(array: &[Value]) -> Vec<ServerJob> {
    array.iter().filter_map(job).collect()
}

pub fn job(obj: &Value) -> Option<ServerJob> {
    let song_obj = obj.get("song")?;
    let remote = song(song_obj)?;
    let artist = remote.artist();
    Some(ServerJob {
        song_id: remote.id,
        title: remote.title,
        artist,
        album: remote.album,
        cover_url: remote.cover_url,
        status: ServerJobStatus::of(&string(obj, "status")),
        progress: (number(obj, "progress").unwrap_or(0.0) as f32).clamp(0.0, 100.0),
        message: string(obj, "message"),
        position: number(obj, "position").map(|n| n as i32).filter(|n| *n > 0),
        provider: string(obj, "provider"),
        filename: string(obj, "filename"),
        raw: song_obj.to_string(),
    })
}

/// `GET /api/discover/chart`: `{ tracks, albums, artists, playlists }`.
pub fn chart(value: &Value) -> crate::model::ChartPage {
    let arr = |key: &str| value.get(key).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let artists = arr("artists")
        .iter()
        .filter_map(|o| {
            let name = string(o, "name");
            if name.is_empty() {
                return None;
            }
            Some(crate::model::ChartArtist {
                id: string(o, "artist_id"),
                name,
                cover_url: string(o, "cover_url"),
            })
        })
        .collect();
    let playlists = arr("playlists")
        .iter()
        .filter_map(|o| {
            let name = string(o, "name");
            if name.is_empty() {
                return None;
            }
            Some(crate::model::ChartPlaylist {
                id: string(o, "playlist_id"),
                name,
                owner: string(o, "owner"),
                cover_url: string(o, "cover_url"),
            })
        })
        .collect();
    crate::model::ChartPage {
        tracks: songs(&arr("tracks")),
        albums: albums(&arr("albums")),
        artists,
        playlists,
    }
}
