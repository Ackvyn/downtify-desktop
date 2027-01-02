use crate::model::collections::{Album, Artist};
use crate::model::track::Track;
use std::cmp::Ordering;
use std::collections::HashMap;

/// Albums and artists from a flat track list, grouped like the web app.
pub fn albums(tracks: &[Track]) -> Vec<Album> {
    let mut groups: HashMap<String, Vec<Track>> = HashMap::new();
    for t in tracks.iter().filter(|t| !t.album_id.is_empty()) {
        groups.entry(t.album_id.clone()).or_default().push(t.clone());
    }
    let mut result: Vec<Album> = groups.into_iter().map(|(id, group)| album_of(&id, group)).collect();
    result.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    result
}

pub fn artists(tracks: &[Track]) -> Vec<Artist> {
    let all: Vec<Track> = tracks.iter().filter(|t| !t.artist_id.is_empty()).cloned().collect();
    let all_albums = albums(&all);
    let mut albums_by_artist: HashMap<String, Vec<Album>> = HashMap::new();
    for a in all_albums {
        albums_by_artist.entry(a.artist_id.clone()).or_default().push(a);
    }
    let mut groups: HashMap<String, Vec<Track>> = HashMap::new();
    for t in &all {
        groups.entry(t.artist_id.clone()).or_default().push(t.clone());
    }
    let mut result: Vec<Artist> = groups
        .into_iter()
        .map(|(id, mut group)| {
            let name = most_common(group.iter().map(|t| t.album_artist.clone()));
            let mut albums = albums_by_artist.remove(&id).unwrap_or_default();
            albums.sort_by(|a, b| b.year.cmp(&a.year).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));
            group.sort_by(|a, b| a.display_title().to_lowercase().cmp(&b.display_title().to_lowercase()));
            Artist { id, name, albums, tracks: group }
        })
        .collect();
    result.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    result
}

pub fn album_of(id: &str, group: Vec<Track>) -> Album {
    // Pick the album cover in library order, before sorting by track number,
    // so every song on the album uses the same cover.
    let cover_id = group
        .iter()
        .find(|t| t.has_cover && !t.id.is_empty())
        .map(|t| t.id.clone());
    let mut sorted = group;
    sorted.sort_by(|a, b| {
        let ka = if a.track_number > 0 { a.track_number } else { i32::MAX };
        let kb = if b.track_number > 0 { b.track_number } else { i32::MAX };
        ka.cmp(&kb).then_with(|| a.display_title().to_lowercase().cmp(&b.display_title().to_lowercase()))
    });
    Album {
        id: id.to_string(),
        title: most_common(sorted.iter().map(|t| t.album.clone())),
        artist: most_common(sorted.iter().map(|t| t.album_artist.clone())),
        artist_id: sorted.first().map(|t| t.artist_id.clone()).unwrap_or_default(),
        year: most_common(sorted.iter().map(|t| t.year.clone())),
        tracks: sorted.clone(),
        cover_id,
        added: sorted.iter().map(|t| t.added).max().unwrap_or(0),
    }
}

/// The most frequent non-blank value (first seen wins a tie), or blank.
fn most_common(values: impl Iterator<Item = String>) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for v in values.filter(|v| !v.trim().is_empty()) {
        match counts.iter_mut().find(|(k, _)| *k == v) {
            Some((_, n)) => *n += 1,
            None => counts.push((v, 1)),
        }
    }
    let mut best: Option<(String, usize)> = None;
    for (v, n) in counts {
        let better = match &best {
            None => true,
            Some((_, bn)) => n > *bn,
        };
        if better {
            best = Some((v, n));
        }
    }
    best.map(|(v, _)| v).unwrap_or_default()
}

#[allow(dead_code)]
pub fn cmp_ignore_case(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}
