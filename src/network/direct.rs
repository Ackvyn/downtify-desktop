//! Direct client-side lookups that skip the Downtify server:
//! * Deezer's public global chart (same data the server proxy returns).
//! * YouTube Music radio-mix tracks for the Similar page (same API logic as the web app).
//!
//! Rows built here use the same JSON shape as the server routes, so the
//! existing play/download/queue code keeps working.

use serde_json::{json, Value};

fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(4)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(8)))
        .timeout_per_read(Some(std::time::Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn get_json(url: &str) -> Result<Value, String> {
    let agent = http_agent();
    let mut resp = agent
        .get(url)
        .header("User-Agent", "Downtify-Desktop")
        .call()
        .map_err(|_| "Could not reach the service.".to_string())?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("The service answered with status {status}."));
    }
    let text = resp.body_mut().read_to_string().map_err(|_| "The answer was cut off.".to_string())?;
    serde_json::from_str(&text).map_err(|_| "The answer was not valid JSON.".to_string())
}

fn ytm_post(endpoint: &str, mut body: Value) -> Result<Value, String> {
    body["context"] = json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261231.01.00",
            "hl": "en"
        },
        "user": {}
    });
    let agent = http_agent();
    let url = format!("https://music.youtube.com/youtubei/v1/{endpoint}?alt=json");
    let mut resp = agent
        .post(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:88.0) Gecko/20100101 Firefox/88.0")
        .header("Accept", "*/*")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .send_json(body)
        .map_err(|_| "Could not reach YouTube Music.".to_string())?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| "The YouTube Music answer was cut off.".to_string())?;
    if !(200..300).contains(&status) {
        return Err(format!("YouTube Music answered with status {status}."));
    }
    serde_json::from_str(&text).map_err(|_| "The YouTube Music answer was not valid JSON.".to_string())
}

fn collect_key<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            if let Some(v) = map.get(key) {
                out.push(v);
            }
            for v in map.values() {
                collect_key(v, key, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_key(v, key, out);
            }
        }
        _ => {}
    }
}

fn run_text(run: &Value) -> String {
    run.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}

fn parse_clock(text: &str) -> i32 {
    let text = text.trim();
    if text.is_empty() || !text.contains(':') || !text.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return 0;
    }
    let mut total = 0i32;
    for part in text.split(':') {
        let Ok(n) = part.parse::<i32>() else { return 0 };
        total = total * 60 + n;
    }
    total
}

fn run_browse_id(run: &Value) -> String {
    run.get("navigationEndpoint")
        .and_then(|v| v.get("browseEndpoint"))
        .and_then(|v| v.get("browseId"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Reads the alternating text runs YouTube Music uses for artists, album and duration.
fn parse_runs(runs: Option<&Value>) -> (Vec<String>, String, i32) {
    let mut artists = Vec::new();
    let mut album = String::new();
    let mut duration = 0;
    let Some(arr) = runs.and_then(|v| v.as_array()) else {
        return (artists, album, duration);
    };
    for run in arr.iter().step_by(2) {
        let text = run_text(run);
        if text.is_empty() {
            continue;
        }
        let id = run_browse_id(run);
        if !id.is_empty() {
            if id.starts_with("MPRE") || id.contains("release_detail") {
                if album.is_empty() {
                    album = text;
                }
            } else if !artists.contains(&text) {
                artists.push(text);
            }
            continue;
        }
        let clock = parse_clock(&text);
        if clock > 0 {
            duration = clock;
        } else if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
            // Release year.
        } else if matches!(text.as_str(), "Song" | "Single" | "EP" | "Album" | "Video") {
            // Type label.
        } else if text.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
            || text.contains(" view")
            || text.contains(" like")
            || text.contains(" play")
            || text.contains(" subscriber")
        {
            // Counts and other metadata, not an artist.
        } else if !artists.contains(&text) {
            artists.push(text);
        }
    }
    (artists, album, duration)
}

fn last_thumbnail(thumbnails: Option<&Value>) -> String {
    thumbnails
        .and_then(|v| v.as_array())
        .and_then(|a| a.last())
        .and_then(|v| v.get("url"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn ytm_thumbnail(item: &Value) -> String {
    item.get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .and_then(|t| t.get("thumbnail"))
        .and_then(|t| t.get("thumbnails"))
        .and_then(|t| t.as_array())
        .and_then(|a| a.last())
        .and_then(|v| v.get("url"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn flex_runs<'a>(item: &'a Value, index: usize) -> Option<&'a Value> {
    item.get("flexColumns")?
        .as_array()?
        .get(index)?
        .get("musicResponsiveListItemFlexColumnRenderer")?
        .get("text")?
        .get("runs")
}

fn flex_text(item: &Value, index: usize) -> String {
    flex_runs(item, index)
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .map(run_text)
        .unwrap_or_default()
}

struct SeedHit {
    video_id: String,
    title: String,
    artists: Vec<String>,
    album: String,
    cover: String,
    duration: i32,
}

fn ytm_search_songs(query: &str) -> Result<Vec<SeedHit>, String> {
    let body = json!({
        "query": query,
        "params": "EgWKAQIIAWoMEA4QChADEAQQCRAF"
    });
    let value = ytm_post("search", body)?;
    let mut items = Vec::new();
    collect_key(&value, "musicResponsiveListItemRenderer", &mut items);
    let mut hits = Vec::new();
    for item in items {
        let mut video_id = item
            .get("playlistItemData")
            .and_then(|v| v.get("videoId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if video_id.is_empty() {
            video_id = flex_runs(item, 0)
                .and_then(|r| r.as_array())
                .and_then(|a| a.first())
                .and_then(|run| run.get("navigationEndpoint"))
                .and_then(|e| e.get("watchEndpoint"))
                .and_then(|w| w.get("videoId"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }
        if video_id.is_empty() || video_id.len() != 11 {
            continue;
        }
        let title = flex_text(item, 0);
        if title.is_empty() {
            continue;
        }
        let (artists, album, duration) = parse_runs(flex_runs(item, 1));
        hits.push(SeedHit {
            video_id,
            title,
            artists,
            album,
            cover: ytm_thumbnail(item),
            duration,
        });
    }
    Ok(hits)
}

fn ytm_radio(seed_id: &str, limit: usize) -> Result<Vec<SeedHit>, String> {
    let body = json!({
        "enablePersistentPlaylistPanel": true,
        "isAudioOnly": true,
        "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        "videoId": seed_id,
        "playlistId": format!("RDAMVM{seed_id}"),
        "params": "wAEB"
    });
    let value = ytm_post("next", body)?;
    let mut entries = Vec::new();
    collect_key(&value, "playlistPanelVideoRenderer", &mut entries);
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(seed_id.to_string());
    for entry in entries {
        if entry.get("unplayableText").is_some() {
            continue;
        }
        let video_id = entry.get("videoId").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if video_id.is_empty() || video_id.len() != 11 || !seen.insert(video_id.clone()) {
            continue;
        }
        let title = entry
            .get("title")
            .and_then(|t| t.get("runs"))
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
            .map(run_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let (mut artists, album, parsed_duration) = parse_runs(entry.get("longBylineText").and_then(|b| b.get("runs")));
        if artists.is_empty() {
            let (fallback, _, _) = parse_runs(entry.get("shortBylineText").and_then(|b| b.get("runs")));
            artists = fallback;
        }
        if artists.is_empty() {
            continue;
        }
        let length_text = entry
            .get("lengthText")
            .and_then(|t| t.get("runs"))
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
            .map(run_text)
            .unwrap_or_default();
        let duration = if parsed_duration > 0 { parsed_duration } else { parse_clock(&length_text) };
        let cover = last_thumbnail(entry.get("thumbnail").and_then(|t| t.get("thumbnails")));
        tracks.push(SeedHit { video_id, title, artists, album, cover, duration });
        if tracks.len() >= limit {
            break;
        }
    }
    Ok(tracks)
}

fn string_of(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn number_of(value: &Value, key: &str) -> f64 {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn best_image(obj: &Value, prefix: &str) -> String {
    // Deezer rows carry several sizes; prefer the largest one present.
    let candidates: [String; 4] = match prefix {
        "cover" => ["cover_xl", "cover_big", "cover_medium", "cover"].map(String::from),
        _ => ["picture_xl", "picture_big", "picture_medium", "picture"].map(String::from),
    };
    for key in candidates {
        let url = string_of(obj, &key);
        if !url.is_empty() && !url.contains("d41d8cd98f00b204e9800998ecf8427e") {
            return url;
        }
    }
    String::new()
}

/// Deezer's public global chart, shaped like `GET /api/discover/chart`.
pub fn deezer_chart_value(limit: u32) -> Result<Value, String> {
    let value = get_json(&format!("https://api.deezer.com/chart?limit={limit}"))?;
    if value.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer refused the request.".into());
    }
    let rows = |key: &str| -> Vec<Value> {
        value
            .get(key)
            .and_then(|v| v.get("data"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
    };
    let mut tracks = Vec::new();
    for row in rows("tracks") {
        let id = string_of(&row, "id");
        let mut name = string_of(&row, "title");
        if name.is_empty() {
            name = string_of(&row, "title_short");
        }
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let artist = row.get("artist").cloned().unwrap_or(Value::Null);
        let album = row.get("album").cloned().unwrap_or(Value::Null);
        let mut artists: Vec<String> = Vec::new();
        let lead = string_of(&artist, "name");
        if !lead.is_empty() {
            artists.push(lead);
        }
        if let Some(list) = row.get("contributors").and_then(|v| v.as_array()) {
            for c in list {
                let n = string_of(c, "name");
                if !n.is_empty() && !artists.contains(&n) {
                    artists.push(n);
                }
            }
        }
        if artists.is_empty() {
            continue;
        }
        let preview = string_of(&row, "preview");
        tracks.push(json!({
            "song_id": format!("deezer-{id}"),
            "name": name,
            "artists": artists,
            "album_name": string_of(&album, "title"),
            "cover_url": best_image(&album, "cover"),
            "duration": number_of(&row, "duration") as i32,
            "url": string_of(&row, "link"),
            "preview_url": if preview.starts_with("https://") { preview } else { String::new() },
            "explicit": row.get("explicit_lyrics").and_then(|v| v.as_bool()).unwrap_or(false),
            "year": "",
            "release_date": "",
            "source": "deezer",
            "deezer_artist_id": string_of(&artist, "id"),
            "deezer_album_id": string_of(&album, "id"),
        }));
    }
    let mut albums = Vec::new();
    for row in rows("albums") {
        let id = string_of(&row, "id");
        let name = string_of(&row, "title");
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let artist = row.get("artist").cloned().unwrap_or(Value::Null);
        albums.push(json!({
            "album_id": id,
            "name": name,
            "artist": string_of(&artist, "name"),
            "cover_url": best_image(&row, "cover"),
            "url": string_of(&row, "link"),
            "source": "deezer",
        }));
    }
    let mut artists = Vec::new();
    for row in rows("artists") {
        let id = string_of(&row, "id");
        let name = string_of(&row, "name");
        if id.is_empty() || name.is_empty() {
            continue;
        }
        artists.push(json!({
            "artist_id": id,
            "name": name,
            "cover_url": best_image(&row, "picture"),
            "url": string_of(&row, "link"),
            "source": "deezer",
        }));
    }
    let mut playlists = Vec::new();
    for row in rows("playlists") {
        let id = string_of(&row, "id");
        let name = string_of(&row, "title");
        if id.is_empty() || name.is_empty() {
            continue;
        }
        let user = row.get("user").cloned().unwrap_or(Value::Null);
        playlists.push(json!({
            "playlist_id": id,
            "name": name,
            "owner": string_of(&user, "name"),
            "cover_url": best_image(&row, "picture"),
            "url": string_of(&row, "link"),
            "source": "deezer",
        }));
    }
    Ok(json!({
        "tracks": tracks,
        "albums": albums,
        "artists": artists,
        "playlists": playlists,
    }))
}

/// Tracks similar to one song, from the YouTube "mix" radio built on this computer.
pub fn youtube_similar(artist: &str, title: &str, limit: usize) -> Result<Vec<crate::model::RemoteSong>, String> {
    let artist = artist.trim();
    let title = title.trim();
    if artist.is_empty() && title.is_empty() {
        return Err("Enter an artist or a song.".into());
    }
    let limit = limit.clamp(1, 50);
    let query = match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} {title}"),
        (false, true) => artist.to_string(),
        (true, false) => title.to_string(),
        _ => String::new(),
    };
    let hits = ytm_search_songs(&query)?;
    if hits.is_empty() {
        return Err(format!("No match on YouTube Music for {query}."));
    }
    let mut seed_id = String::new();
    if !artist.is_empty() && !title.is_empty() {
        let want = artist.to_lowercase();
        for hit in hits.iter().take(5) {
            if hit.artists.iter().any(|name| {
                let n = name.to_lowercase();
                !n.is_empty() && (n.contains(&want) || want.contains(&n))
            }) {
                seed_id = hit.video_id.clone();
                break;
            }
        }
    }
    if seed_id.is_empty() {
        seed_id = hits[0].video_id.clone();
    }
    let tracks = ytm_radio(&seed_id, limit)?;
    let mut values: Vec<Value> = Vec::new();
    for (position, entry) in tracks.into_iter().enumerate() {
        let match_score = (1.0 - position as f64 / limit as f64).max(0.0);
        values.push(json!({
            "song_id": entry.video_id,
            "name": entry.title,
            "artists": entry.artists,
            "album_name": entry.album,
            "cover_url": entry.cover,
            "duration": entry.duration,
            "url": format!("https://music.youtube.com/watch?v={}", entry.video_id),
            "explicit": false,
            "year": "",
            "release_date": "",
            "source": "youtube",
            "match": (match_score * 10000.0).round() / 10000.0,
        }));
    }
    Ok(crate::network::catalog_json::songs(&values))
}

/// Time-synced or plain lyrics from LRCLIB, for any song by artist and title.
/// Works for streamed songs and when the server has no saved lyrics.
pub fn lrclib_lyrics(
    artist: &str,
    title: &str,
    album: &str,
    duration_secs: f64,
) -> Result<crate::model::Lyrics, String> {
    let artist = artist.trim();
    let title = title.trim();
    let cleaned = crate::player::remote::clean_video_title(title);
    if title.is_empty() && artist.is_empty() {
        return Err("No song name for a lyrics search.".into());
    }
    let mut queries: Vec<String> = Vec::new();
    let mut push_query = |track: &str, performer: &str, album_name: &str| {
        let mut parts: Vec<String> = Vec::new();
        if !track.trim().is_empty() {
            parts.push(format!("track_name={}", encoded(track.trim())));
        }
        if !performer.trim().is_empty() {
            parts.push(format!("artist_name={}", encoded(performer.trim())));
        }
        if !album_name.trim().is_empty() {
            parts.push(format!("album_name={}", encoded(album_name.trim())));
        }
        if !parts.is_empty() {
            let q = format!("https://lrclib.net/api/search?{}", parts.join("&"));
            if !queries.contains(&q) {
                queries.push(q);
            }
        }
    };
    push_query(title, artist, album);
    if cleaned != title && !cleaned.is_empty() {
        push_query(&cleaned, artist, album);
    }
    if artist.is_empty() || title.is_empty() {
        let combined = format!("{} {}", artist, title).trim().to_string();
        if !combined.is_empty() {
            queries.push(format!("https://lrclib.net/api/search?q={}", encoded(&combined)));
        }
    }
    let norm = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect()
    };
    let want_title = norm(&cleaned);
    let want_artist = norm(artist);
    let want_album = norm(album);
    let want_raw_title = norm(title);
    let mut best: Option<(f64, crate::model::Lyrics)> = None;
    for url in queries.iter().take(2) {
        let Ok(value) = get_json(url) else { continue };
        let Some(rows) = value.as_array() else { continue };
        for row in rows {
            let synced_text = row
                .get("syncedLyrics")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let plain_text = row
                .get("plainLyrics")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if synced_text.is_empty() && plain_text.is_empty() {
                continue;
            }
            if row.get("instrumental").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let rtitle = row.get("trackName").and_then(|v| v.as_str()).unwrap_or("");
            let rartist = row.get("artistName").and_then(|v| v.as_str()).unwrap_or("");
            let ralbum = row.get("albumName").and_then(|v| v.as_str()).unwrap_or("");
            let rdur = row.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let nt = norm(rtitle);
            let na = norm(rartist);
            let mut score = 0.0f64;
            if !want_title.is_empty() {
                if nt == want_title || (!want_raw_title.is_empty() && nt == want_raw_title) {
                    score += 5.0;
                } else if nt.contains(&want_title) || want_title.contains(&nt) {
                    score += 2.5;
                }
            }
            if !want_artist.is_empty() && !na.is_empty() {
                if na == want_artist {
                    score += 4.0;
                } else if na.contains(&want_artist) || want_artist.contains(&na) {
                    score += 2.0;
                }
            }
            if !want_album.is_empty() && !norm(ralbum).is_empty() && norm(ralbum) == want_album {
                score += 1.0;
            }
            if duration_secs > 0.0 && rdur > 0.0 {
                let diff = (duration_secs - rdur).abs();
                if diff <= 2.0 {
                    score += 3.0;
                } else if diff <= 5.0 {
                    score += 1.0;
                } else if diff > 20.0 {
                    score -= 4.0;
                }
            }
            if !synced_text.is_empty() {
                score += 1.5;
            }
            if score <= 0.0 {
                continue;
            }
            let mut synced = if synced_text.is_empty() {
                Vec::new()
            } else {
                crate::model::LrcParser::parse(synced_text)
            };
            let mut plain = plain_text.to_string();
            if plain.is_empty() && !synced.is_empty() {
                plain = synced
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
            }
            if synced.is_empty() && plain.is_empty() {
                continue;
            }
            if synced.is_empty() {
                synced = Vec::new();
            }
            let lyrics = crate::model::Lyrics { synced, plain };
            let replace = match &best {
                Some((best_score, _)) => score > *best_score,
                None => true,
            };
            if replace {
                best = Some((score, lyrics));
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, lyrics)| lyrics)
        .ok_or_else(|| "No lyrics were found for this song.".to_string())
}

fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

/// Deezer artists matching `query`, for the search page artist cards.
pub fn deezer_search_artists(query: &str, limit: usize) -> Result<Vec<crate::model::ChartArtist>, String> {
    let value = get_json(&format!(
        "https://api.deezer.com/search/artist?q={}&limit={limit}",
        encoded(query.trim())
    ))?;
    if value.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer refused the search.".into());
    }
    let mut rows = Vec::new();
    for row in value.get("data").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let id = string_of(&row, "id");
        let name = string_of(&row, "name");
        if id.is_empty() || name.is_empty() {
            continue;
        }
        rows.push(crate::model::ChartArtist {
            id,
            name,
            cover_url: best_image(&row, "picture"),
        });
        if rows.len() >= limit {
            break;
        }
    }
    Ok(rows)
}

fn upgrade_ytm_thumbnail(url: &str) -> String {
    let url = url.trim();
    if url.is_empty() {
        return String::new();
    }
    if let Some(idx) = url.rfind('=') {
        if url[idx + 1..].starts_with('w') || url[idx + 1..].starts_with('s') {
            return format!("{}=w1000-h1000-l90-rj", &url[..idx]);
        }
    }
    url.to_string()
}

/// Client-side YouTube Music artist search for the photo/banner picker.
fn ytm_search_artists(query: &str, limit: usize) -> Result<Vec<crate::model::ArtistArtCandidate>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let body = json!({
        "query": query,
        "params": "EgWKAQIgAWoMEA4QChADEAQQCRAF"
    });
    let value = ytm_post("search", body)?;
    let mut items = Vec::new();
    collect_key(&value, "musicResponsiveListItemRenderer", &mut items);
    let mut out = Vec::new();
    for item in items {
        let name = flex_text(item, 0);
        if name.is_empty() {
            continue;
        }
        let mut browse_id = flex_runs(item, 0)
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
            .and_then(|run| run.get("navigationEndpoint"))
            .and_then(|e| e.get("browseEndpoint"))
            .and_then(|b| b.get("browseId"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if browse_id.is_empty() {
            let mut ids = Vec::new();
            collect_key(item, "browseId", &mut ids);
            for id in ids {
                if let Some(text) = id.as_str() {
                    if text.starts_with("UC") {
                        browse_id = text.to_string();
                        break;
                    }
                }
            }
        }
        if browse_id.is_empty() {
            continue;
        }
        let mut cover = ytm_thumbnail(item);
        if cover.is_empty() {
            let mut thumbs = Vec::new();
            collect_key(item, "thumbnails", &mut thumbs);
            if let Some(t) = thumbs.first() {
                cover = last_thumbnail(Some(t));
            }
        }
        if cover.is_empty() {
            continue;
        }
        out.push(crate::model::ArtistArtCandidate {
            source: "youtube".into(),
            name,
            image_url: upgrade_ytm_thumbnail(&cover),
        });
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

/// Client-side Deezer artist search for the photo/banner picker.
fn deezer_artist_images(query: &str, limit: usize) -> Result<Vec<crate::model::ArtistArtCandidate>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let value = get_json(&format!(
        "https://api.deezer.com/search/artist?q={}&limit={limit}",
        encoded(query.trim())
    ))?;
    if value.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer refused the search.".into());
    }
    let mut out = Vec::new();
    for row in value.get("data").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let name = string_of(&row, "name").trim().to_string();
        if name.is_empty() || !deezer_has_real_picture(&row) {
            continue;
        }
        let image = best_image(&row, "picture");
        if image.is_empty() {
            continue;
        }
        out.push(crate::model::ArtistArtCandidate {
            source: "deezer".into(),
            name,
            image_url: image,
        });
        if out.len() >= limit {
            break;
        }
    }
    Ok(out)
}

fn deezer_has_real_picture(row: &Value) -> bool {
    for key in ["picture_xl", "picture_big", "picture_medium", "picture_small"] {
        let url = string_of(row, key);
        if !url.is_empty() {
            return !url.contains("d41d8cd98f00b204e9800998ecf8427e");
        }
    }
    false
}

/// Artist photo/banner candidates from YouTube Music and Deezer, looked up
/// directly from this computer, like the web UI's online image search.
pub fn search_artist_images(query: &str) -> Result<Vec<crate::model::ArtistArtCandidate>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut first_error: Option<String> = None;
    match ytm_search_artists(query, 8) {
        Ok(rows) => out.extend(rows),
        Err(e) => first_error = Some(e),
    }
    match deezer_artist_images(query, 8) {
        Ok(rows) => {
            for c in rows {
                if !out.iter().any(|x: &crate::model::ArtistArtCandidate| x.image_url == c.image_url) {
                    out.push(c);
                }
            }
        }
        Err(e) => {
            if first_error.is_none() {
                first_error = Some(e);
            }
        }
    }
    if out.is_empty() {
        if let Some(err) = first_error {
            // A failed provider is not an error when the other one simply
            // found no artist: an empty list shows the normal no-results text.
            if !err.contains("refused") && !err.contains("No match") {
                return Err(err);
            }
        }
    }
    Ok(out)
}

fn release_type(wire: &str) -> String {
    match wire.to_lowercase().as_str() {
        "album" => "Album".into(),
        "single" => "Single".into(),
        "ep" => "EP".into(),
        "compile" | "compilation" => "Compilation".into(),
        other => other.to_string(),
    }
}

fn deezer_remote_album(row: &Value, artist_fallback: &str) -> Option<crate::model::RemoteAlbum> {
    let id = string_of(row, "id");
    let title = string_of(row, "title");
    if id.is_empty() || title.is_empty() {
        return None;
    }
    let artist = row.get("artist").cloned().unwrap_or(Value::Null);
    let mut name = string_of(&artist, "name");
    if name.is_empty() {
        name = artist_fallback.to_string();
    }
    let date = string_of(row, "release_date");
    let year = if date.len() >= 4 { date[..4].to_string() } else { string_of(row, "year") };
    Some(crate::model::RemoteAlbum {
        id: id.clone(),
        title,
        artist: name,
        cover_url: best_image(row, "cover"),
        year,
        url: string_of(row, "link"),
        release_type: release_type(&string_of(row, "record_type")),
    })
}

fn deezer_song_value(row: &Value, album_fallback: Option<(&str, &str)>) -> Option<Value> {
    let id = string_of(row, "id");
    let name = string_of(row, "title");
    if id.is_empty() || name.is_empty() {
        return None;
    }
    let artist = row.get("artist").cloned().unwrap_or(Value::Null);
    let album = row.get("album").cloned().unwrap_or(Value::Null);
    let mut artists: Vec<String> = Vec::new();
    let lead = string_of(&artist, "name");
    if !lead.is_empty() {
        artists.push(lead);
    }
    if let Some(list) = row.get("contributors").and_then(|v| v.as_array()) {
        for c in list {
            let n = string_of(c, "name");
            if !n.is_empty() && !artists.contains(&n) {
                artists.push(n);
            }
        }
    }
    if artists.is_empty() {
        return None;
    }
    let mut album_title = string_of(&album, "title");
    let mut album_cover = best_image(&album, "cover");
    let mut album_id = string_of(&album, "id");
    if let Some((fb_title, fb_cover)) = album_fallback {
        if album_title.is_empty() {
            album_title = fb_title.to_string();
        }
        if album_cover.is_empty() {
            album_cover = fb_cover.to_string();
        }
    }
    if album_id.is_empty() {
        album_id = string_of(row, "album_id");
    }
    let preview = string_of(row, "preview");
    Some(json!({
        "song_id": format!("deezer-{id}"),
        "name": name,
        "artists": artists,
        "album_name": album_title,
        "cover_url": album_cover,
        "duration": number_of(row, "duration") as i32,
        "url": string_of(row, "link"),
        "preview_url": if preview.starts_with("https://") { preview } else { String::new() },
        "explicit": row.get("explicit_lyrics").and_then(|v| v.as_bool()).unwrap_or(false),
        "year": "",
        "release_date": "",
        "source": "deezer",
        "deezer_artist_id": string_of(&artist, "id"),
        "deezer_album_id": album_id,
    }))
}

/// One Deezer artist: info, top songs, albums and related artists, fetched in parallel.
pub fn deezer_artist_page(artist_id: &str) -> Result<crate::model::RemoteArtistPage, String> {
    let base = format!("https://api.deezer.com/artist/{artist_id}");
    let (info, top, albums, related) = std::thread::scope(|scope| {
        let top_handle = scope.spawn(|| get_json(&format!("{base}/top?limit=50")).unwrap_or(Value::Null));
        let albums_handle = scope.spawn(|| get_json(&format!("{base}/albums?limit=100")).unwrap_or(Value::Null));
        let related_handle = scope.spawn(|| get_json(&format!("{base}/related?limit=20")).unwrap_or(Value::Null));
        let info = get_json(&base);
        (info, top_handle.join().unwrap_or(Value::Null), albums_handle.join().unwrap_or(Value::Null), related_handle.join().unwrap_or(Value::Null))
    });
    let payload = info?;
    if payload.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer did not find that artist.".into());
    }
    let name = string_of(&payload, "name");
    let info = crate::model::RemoteArtistInfo {
        id: artist_id.to_string(),
        name: if name.is_empty() { artist_id.to_string() } else { name },
        cover_url: best_image(&payload, "picture"),
        fans: number_of(&payload, "nb_fan") as u64,
        album_count: number_of(&payload, "nb_album") as u32,
        url: string_of(&payload, "link"),
    };
    let top_songs = catalog_values(&top);
    let mut albums_rows: Vec<crate::model::RemoteAlbum> = albums
        .get("data")
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().filter_map(|r| deezer_remote_album(r, &info.name)).collect())
        .unwrap_or_default();
    albums_rows.sort_by(|a, b| b.year.cmp(&a.year));
    // Deezer often lists the same release twice (two release dates for one
    // single, or a single next to its EP). Keep one card per artist + title,
    // preferring the fuller release.
    fn album_norm(text: &str) -> String {
        text.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
    }
    fn release_rank(kind: &str) -> u8 {
        match kind.to_lowercase().as_str() {
            "album" => 3,
            "ep" | "compilation" => 2,
            "single" => 1,
            _ => 1,
        }
    }
    let mut unique_albums: Vec<crate::model::RemoteAlbum> = Vec::new();
    for album in albums_rows {
        let key = format!("{}\t{}", album_norm(&album.artist), album_norm(&album.title));
        if let Some(pos) = unique_albums.iter().position(|a| {
            format!("{}\t{}", album_norm(&a.artist), album_norm(&a.title)) == key
        }) {
            if release_rank(&album.release_type) > release_rank(&unique_albums[pos].release_type) {
                unique_albums[pos] = album;
            }
        } else {
            unique_albums.push(album);
        }
    }
    let albums_rows = unique_albums;
    let related = related
        .get("data")
        .and_then(|v| v.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let id = string_of(r, "id");
                    let name = string_of(r, "name");
                    (!id.is_empty() && !name.is_empty()).then(|| crate::model::ChartArtist {
                        id,
                        name,
                        cover_url: best_image(r, "picture"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(crate::model::RemoteArtistPage { info, top_songs, albums: albums_rows, related })
}

fn catalog_values(value: &Value) -> Vec<crate::model::RemoteSong> {
    let songs: Vec<Value> = value
        .get("data")
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().filter_map(|r| deezer_song_value(r, None)).collect())
        .unwrap_or_default();
    crate::network::catalog_json::songs(&songs)
}

/// Searches Deezer directly from this computer. Used when the Downtify
/// server cannot be reached, so search still works offline.
pub fn search_direct(
    query: &str,
    want_albums: bool,
) -> Result<(Vec<crate::model::RemoteSong>, Vec<crate::model::RemoteAlbum>), String> {
    let q = encoded(query.trim());
    let track_payload = get_json(&format!("https://api.deezer.com/search/track?q={q}&limit=25"))?;
    if track_payload.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer refused the request.".into());
    }
    let songs = catalog_values(&track_payload);
    let mut albums = Vec::new();
    if want_albums {
        if let Ok(album_payload) = get_json(&format!("https://api.deezer.com/search/album?q={q}&limit=10")) {
            albums = album_payload
                .get("data")
                .and_then(|v| v.as_array())
                .map(|rows| rows.iter().filter_map(|r| deezer_remote_album(r, "")).collect())
                .unwrap_or_default();
        }
    }
    Ok((songs, albums))
}

fn deezer_key(text: &str) -> String {
    crate::player::remote::clean_video_title(text)
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn deezer_artist_key(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .trim_end_matches("vevo")
        .trim_end_matches("topic")
        .to_string()
}

fn deezer_artists_match(wanted: &str, got: &[String]) -> bool {
    let wanted = deezer_artist_key(wanted);
    if wanted.is_empty() {
        return true;
    }
    got.iter().any(|name| {
        let name = deezer_artist_key(name);
        !name.is_empty() && (name == wanted || name.contains(&wanted) || wanted.contains(&name))
    })
}

/// Finds one song's full metadata on Deezer, using the same public API as the
/// artist and album pages. Used when a song is streamed or downloaded through
/// YouTube and its own metadata is thin.
pub fn deezer_track_info(artist: &str, title: &str, duration: f64) -> Option<crate::model::RemoteSong> {
    let artist = artist.trim();
    let clean_title = crate::player::remote::clean_video_title(title);
    let title = clean_title.trim();
    if artist.is_empty() && title.is_empty() {
        return None;
    }
    let query = match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} {title}"),
        (false, true) => artist.to_string(),
        (true, false) => title.to_string(),
        _ => String::new(),
    };
    let payload = get_json(&format!(
        "https://api.deezer.com/search/track?q={}&limit=10",
        encoded(&query)
    ))
    .ok()?;
    if payload.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return None;
    }
    let wanted_title = deezer_key(title);
    let mut best: Option<(i32, i32, usize, crate::model::RemoteSong)> = None;
    for (index, song) in catalog_values(&payload).into_iter().enumerate() {
        let got_title = deezer_key(&song.title);
        if wanted_title.is_empty() || got_title.is_empty() {
            continue;
        }
        let exact = got_title == wanted_title;
        let close = !exact
            && wanted_title.chars().count() >= 4
            && (got_title.contains(&wanted_title) || wanted_title.contains(&got_title));
        if !exact && !close {
            continue;
        }
        if !deezer_artists_match(artist, &song.artists) {
            continue;
        }
        let gap = if duration > 0.0 && song.duration_seconds > 0 {
            (song.duration_seconds as f64 - duration).abs() as i32
        } else {
            0
        };
        if duration > 0.0 && song.duration_seconds > 0 && gap > 60 {
            continue;
        }
        let score = if exact { 0 } else { 1 };
        let item = (score, gap, index, song);
        if best.as_ref().map(|(s, g, _, _)| (item.0, item.1) < (*s, *g)).unwrap_or(true) {
            best = Some(item);
        }
    }
    best.map(|(_, _, _, song)| song)
}

/// One Deezer album with its tracks and other albums by the same artist.
pub fn deezer_album_page(album_id: &str) -> Result<crate::model::RemoteAlbumPage, String> {
    let payload = get_json(&format!("https://api.deezer.com/album/{album_id}"))?;
    if payload.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer did not find that album.".into());
    }
    let name = string_of(&payload, "title");
    let artist = payload.get("artist").cloned().unwrap_or(Value::Null);
    let artist_name = string_of(&artist, "name");
    let artist_id = string_of(&artist, "id");
    let cover = best_image(&payload, "cover");
    let release_date = string_of(&payload, "release_date");
    let year = if release_date.len() >= 4 { release_date[..4].to_string() } else { String::new() };
    let album = crate::model::RemoteAlbum {
        id: album_id.to_string(),
        title: if name.is_empty() { album_id.to_string() } else { name.clone() },
        artist: artist_name.clone(),
        cover_url: cover.clone(),
        year: year.clone(),
        url: string_of(&payload, "link"),
        release_type: release_type(&string_of(&payload, "record_type")),
    };
    let genres: Vec<String> = payload
        .get("genres")
        .and_then(|g| g.get("data"))
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().map(|g| string_of(g, "name")).filter(|n| !n.is_empty()).collect())
        .unwrap_or_default();
    let tracks_rows: Vec<Value> = payload
        .get("tracks")
        .and_then(|t| t.get("data"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let track_values: Vec<Value> = tracks_rows
        .iter()
        .filter_map(|r| deezer_song_value(r, Some((&album.title, &cover))))
        .collect();
    let mut tracks = crate::network::catalog_json::songs(&track_values);
    // Every song on an album page must use that album's cover art.
    if !cover.trim().is_empty() {
        for track in &mut tracks {
            track.cover_url = cover.clone();
        }
    }
    let more_values: Vec<Value> = if artist_id.is_empty() {
        Vec::new()
    } else {
        get_json(&format!("https://api.deezer.com/artist/{artist_id}/albums?limit=12"))
            .ok()
            .and_then(|v| v.get("data").and_then(|d| d.as_array()).cloned())
            .unwrap_or_default()
    };
    let more_by: Vec<crate::model::RemoteAlbum> = more_values
        .iter()
        .filter_map(|r| deezer_remote_album(r, &artist_name))
        .filter(|a| a.id != album_id)
        .take(10)
        .collect();
    let detail = crate::model::RemoteAlbumDetail {
        album,
        artist_id,
        release_date,
        label: string_of(&payload, "label"),
        genres,
        duration: number_of(&payload, "duration") as u32,
        track_count: number_of(&payload, "nb_tracks") as u32,
    };
    Ok(crate::model::RemoteAlbumPage { detail, tracks, more_by })
}

/// First Deezer album matching artist and title (for YouTube rows without an album id).
pub fn deezer_search_album(artist: &str, title: &str) -> Result<String, String> {
    let query = format!("{} {}", artist.trim(), title.trim());
    let value = get_json(&format!(
        "https://api.deezer.com/search/album?q={}&limit=1",
        encoded(query.trim())
    ))?;
    value
        .get("data")
        .and_then(|v| v.as_array())
        .and_then(|rows| rows.first())
        .map(|r| string_of(r, "id"))
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "Deezer did not find that album.".to_string())
}


/// Client-side Discover suggestions: related artists and albums for a few
/// library artists, from Deezer's public API on this computer. Returns
/// `(artists, albums, partial)`; `partial` is true when some seeds failed.
pub fn deezer_discover_suggestions(
    seeds: &[String],
    seen_artists: &[String],
    seen_albums: &[(String, String)],
) -> Result<(Vec<crate::model::ChartArtist>, Vec<crate::model::RemoteAlbum>, bool), String> {
    let seen_artists: Vec<String> = seen_artists.iter().map(|s| s.trim().to_lowercase()).collect();
    let seen_albums: Vec<String> = seen_albums
        .iter()
        .map(|(a, t)| format!("{}\t{}", a.trim().to_lowercase(), t.trim().to_lowercase()))
        .collect();
    let seeds: Vec<String> = seeds
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(6)
        .collect();
    if seeds.is_empty() {
        return Ok((Vec::new(), Vec::new(), false));
    }
    let results: Vec<Result<(Vec<crate::model::ChartArtist>, Vec<crate::model::RemoteAlbum>), String>> =
        std::thread::scope(|scope| {
            let handles: Vec<_> = seeds
                .iter()
                .map(|seed| {
                    let seen_artists = &seen_artists;
                    let seen_albums = &seen_albums;
                    scope.spawn(move || -> Result<(Vec<crate::model::ChartArtist>, Vec<crate::model::RemoteAlbum>), String> {
                        let hit = deezer_search_artists(seed, 1)?;
                        let Some(artist) = hit.first() else {
                            return Err("No Deezer artist matched.".into());
                        };
                        let base = format!("https://api.deezer.com/artist/{}", artist.id);
                        let (related, album_payload) = std::thread::scope(|inner| {
                            let rel = inner.spawn(|| get_json(&format!("{base}/related?limit=30")).unwrap_or(Value::Null));
                            let alb = inner.spawn(|| get_json(&format!("{base}/albums?limit=30")).unwrap_or(Value::Null));
                            (rel.join().unwrap_or(Value::Null), alb.join().unwrap_or(Value::Null))
                        });
                        let mut found_artists = Vec::new();
                        let mut found_albums = Vec::new();
                        if let Some(rows) = related.get("data").and_then(|v| v.as_array()) {
                            for row in rows {
                                let id = string_of(row, "id");
                                let name = string_of(row, "name");
                                let key = name.trim().to_lowercase();
                                if id.is_empty() || name.is_empty() || seen_artists.contains(&key) {
                                    continue;
                                }
                                if found_artists.iter().any(|a: &crate::model::ChartArtist| a.name.eq_ignore_ascii_case(&name)) {
                                    continue;
                                }
                                found_artists.push(crate::model::ChartArtist {
                                    id,
                                    name,
                                    cover_url: best_image(row, "picture"),
                                });
                            }
                        }
                        let artist_name = artist.name.clone();
                        if let Some(rows) = album_payload.get("data").and_then(|v| v.as_array()) {
                            for row in rows {
                                let Some(album) = deezer_remote_album(row, &artist_name) else {
                                    continue;
                                };
                                let key = format!(
                                    "{}\t{}",
                                    album.artist.trim().to_lowercase(),
                                    album.title.trim().to_lowercase()
                                );
                                if seen_albums.contains(&key) || found_albums.iter().any(|a: &crate::model::RemoteAlbum| a.id == album.id) {
                                    continue;
                                }
                                found_albums.push(album);
                            }
                        }
                        Ok((found_artists, found_albums))
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_else(|_| Err("A suggestion lookup stopped.".into())))
                .collect()
        });
    let mut artists: Vec<crate::model::ChartArtist> = Vec::new();
    let mut albums: Vec<crate::model::RemoteAlbum> = Vec::new();
    let mut any = false;
    let mut partial = false;
    for result in results {
        match result {
            Ok((new_artists, new_albums)) => {
                any = true;
                for a in new_artists {
                    if !artists.iter().any(|x: &crate::model::ChartArtist| x.name.eq_ignore_ascii_case(&a.name)) {
                        artists.push(a);
                    }
                }
                for a in new_albums {
                    let norm = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect::<String>();
                    let key = format!("{}\t{}", norm(&a.artist), norm(&a.title));
                    if !albums.iter().any(|x: &crate::model::RemoteAlbum| {
                        x.id == a.id || format!("{}\t{}", norm(&x.artist), norm(&x.title)) == key
                    }) {
                        albums.push(a);
                    }
                }
            }
            Err(_) => partial = true,
        }
    }
    if !any {
        return Err("Could not reach Deezer for suggestions.".into());
    }
    artists.truncate(30);
    albums.sort_by(|a, b| b.year.cmp(&a.year));
    albums.truncate(30);
    Ok((artists, albums, partial))
}

/// Just the tracks of one Deezer album, for checking whether the whole album
/// is already in the library.
pub fn deezer_album_tracks(album_id: &str) -> Result<Vec<crate::model::RemoteSong>, String> {
    let payload = get_json(&format!("https://api.deezer.com/album/{album_id}"))?;
    if payload.get("error").map(|e| !e.is_null()).unwrap_or(false) {
        return Err("Deezer did not find that album.".into());
    }
    let title = string_of(&payload, "title");
    let cover = best_image(&payload, "cover");
    let rows: Vec<Value> = payload
        .get("tracks")
        .and_then(|t| t.get("data"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let values: Vec<Value> = rows
        .iter()
        .filter_map(|r| deezer_song_value(r, Some((&title, &cover))))
        .collect();
    Ok(crate::network::catalog_json::songs(&values))
}
