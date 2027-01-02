//! Client-side artist profile and art seeding, used when auto-fetch is on
//! and the server has not saved this artist's profile yet. The desktop shows
//! what it finds here right away while a separate request asks the server to
//! save the same data.

use crate::model::ArtistProfile;
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(4)))
        .timeout_recv_response(Some(Duration::from_secs(timeout)))
        .timeout_per_read(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn get_text(url: &str, timeout: u64) -> Result<String, String> {
    let mut resp = agent(timeout)
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:88.0) Gecko/20100101 Firefox/88.0")
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()
        .map_err(|_| "Could not reach the service.".to_string())?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Status {status}"));
    }
    resp.body_mut()
        .read_to_string()
        .map_err(|_| "The answer was cut off.".to_string())
}

fn get_json(url: &str, headers: &[(&str, &str)], timeout: u64) -> Result<Value, String> {
    let mut req = agent(timeout).get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req.call().map_err(|_| "Could not reach the service.".to_string())?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Status {status}"));
    }
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| "The answer was cut off.".to_string())?;
    serde_json::from_str(&text).map_err(|_| "The answer was not valid JSON.".to_string())
}

fn post_json(url: &str, headers: &[(&str, &str)], body: &Value, timeout: u64) -> Result<Value, String> {
    let mut req = agent(timeout).post(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let mut resp = req
        .send_json(body.clone())
        .map_err(|_| "Could not reach the service.".to_string())?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Status {status}"));
    }
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|_| "The answer was cut off.".to_string())?;
    serde_json::from_str(&text).map_err(|_| "The answer was not valid JSON.".to_string())
}

fn encoded(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

fn name_key(name: &str) -> String {
    let mut cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' {
                c
            } else if c == '/' || c == '*' {
                // AC/DC and *NSYNC keep their letters like on disk.
                '\0'
            } else {
                ' '
            }
        })
        .filter(|c| *c != '\0')
        .collect();
    while cleaned.contains("  ") {
        cleaned = cleaned.replace("  ", " ");
    }
    cleaned.trim().to_lowercase()
}

fn s(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn strip_tags(raw: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for ch in raw.chars() {
        if ch == '<' {
            in_tag = true;
            tag.clear();
        } else if ch == '>' && in_tag {
            in_tag = false;
            let t = tag.trim().to_lowercase();
            if t.starts_with("br") || t.starts_with("/p") || t.starts_with("/div") || t.starts_with("/li") || t.starts_with("li") || t.starts_with("/h") {
                text.push('\n');
            }
            if t.starts_with("li") {
                text.push_str("• ");
            }
        } else if in_tag {
            tag.push(ch);
        } else {
            text.push(ch);
        }
    }
    let text = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    text
}

/// Plain-text biography: paragraphs separated by one blank line, no HTML.
pub fn format_bio(raw: &str) -> String {
    let text = strip_tags(raw);
    if text.trim().is_empty() {
        return String::new();
    }
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for block in text.split("\n\n") {
        let mut current: Vec<String> = Vec::new();
        for raw_line in block.split('\n') {
            let mut line = raw_line.trim().trim_start_matches('•').trim().to_string();
            if line.is_empty() {
                continue;
            }
            let is_bullet = raw_line.trim_start().starts_with('•');
            if is_bullet {
                if !current.is_empty() {
                    blocks.push(std::mem::take(&mut current));
                }
                line = raw_line.trim().trim_start_matches('•').trim().to_string();
            }
            if !line.is_empty() {
                current.push(line);
            }
        }
        if !current.is_empty() {
            blocks.push(current);
        }
    }
    blocks
        .into_iter()
        .map(|lines| lines.join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

const APPLE_TOKEN_PREFIX: &str =
    "eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzI1NiIsImtpZCI6IldlYlBsYXlLaWQifQ";

fn apple_token() -> Option<String> {
    static TOKEN: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    let lock = TOKEN.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some(t) = guard.as_ref() {
            return Some(t.clone());
        }
    }
    let html = get_text("https://music.apple.com/us/browse", 15).ok()?;
    let marker = "src=\"/assets/index~";
    let start = html.find(marker)? + 5;
    let rest = &html[start..];
    let end_rel = rest.find('"')?;
    let bundle_path = &rest[..end_rel];
    let bundle_url = format!("https://music.apple.com{bundle_path}");
    let bundle = get_text(&bundle_url, 30).ok()?;
    let pos = bundle.find(APPLE_TOKEN_PREFIX)?;
    let tail = &bundle[pos..];
    let end = tail
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_'))
        .map(|(i, _)| i)
        .unwrap_or(tail.len());
    let token = tail[..end].to_string();
    if token.matches('.').count() < 2 {
        return None;
    }
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(token.clone());
    }
    Some(token)
}

fn artwork_url(art: &Value) -> String {
    let template = s(art, "url");
    let w = art.get("width").and_then(|v| v.as_u64()).unwrap_or(0);
    let h = art.get("height").and_then(|v| v.as_u64()).unwrap_or(0);
    if template.is_empty() || w == 0 || h == 0 {
        return String::new();
    }
    let mut width = w;
    let mut height = h;
    if width > 3000 {
        height = ((height as f64) * 3000.0 / width as f64).round() as u64;
        width = 3000;
    }
    let crop = s(art, "defaultCropCode");
    let crop = if crop.is_empty() { "bb".to_string() } else { crop };
    template
        .replace("{w}", &width.to_string())
        .replace("{h}", &height.to_string())
        .replace("{c}", &crop)
        .replace("{f}", "jpg")
}

pub struct ClientFetch {
    pub profile: ArtistProfile,
    pub photo_url: String,
    pub banner_url: String,
}

fn fetch_apple(name: &str, profile: &mut ArtistProfile, photo_url: &mut String, banner_url: &mut String) -> bool {
    let url = format!(
        "https://itunes.apple.com/search?term={}&entity=musicArtist&limit=25",
        encoded(name)
    );
    let Ok(found) = get_json(&url, &[], 8) else {
        return false;
    };
    let wanted = name_key(name);
    let Some(rows) = found.get("results").and_then(|v| v.as_array()) else {
        return false;
    };
    let Some(row) = rows.iter().find(|r| {
        let n = s(r, "artistName");
        !n.is_empty() && name_key(&n) == wanted
    }) else {
        return false;
    };
    let artist_id = row
        .get("artistId")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    if artist_id.is_empty() {
        return false;
    }
    let slug_id = s(row, "artistLinkUrl")
        .split("/artist/")
        .nth(1)
        .map(|p| p.split(['/', '?']).take(2).collect::<Vec<_>>().join("/"))
        .unwrap_or_default();
    if !slug_id.is_empty() {
        profile.platforms_id.insert("applemusic".into(), slug_id);
    }
    let Some(token) = apple_token() else {
        return false;
    };
    let auth = format!("Bearer {token}");
    let url = format!(
        "https://amp-api.music.apple.com/v1/catalog/us/artists/{artist_id}?extend=artistBio,bornOrFormed,origin,isGroup,hero,editorialArtwork&l=en-US"
    );
    let Ok(payload) = get_json(
        &url,
        &[
            ("Authorization", auth.as_str()),
            ("Origin", "https://music.apple.com"),
            ("Referer", "https://music.apple.com/"),
        ],
        10,
    ) else {
        return false;
    };
    let Some(attrs) = payload
        .get("data")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|r| r.get("attributes"))
    else {
        return false;
    };
    let bio_html = s(attrs, "artistBio");
    if !bio_html.is_empty() {
        profile.bio = format_bio(&bio_html);
    }
    profile.origin = s(attrs, "origin");
    profile.born_or_formed = s(attrs, "bornOrFormed");
    profile.genre = attrs
        .get("genreNames")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if let Some(group) = attrs.get("isGroup").and_then(|v| v.as_bool()) {
        profile.is_group = Some(group);
    }
    if let Some(hero) = attrs.get("hero").and_then(|v| v.as_array()).and_then(|a| a.first()) {
        if let Some(art) = hero
            .get("content")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.get("artwork"))
        {
            profile.banner_bg_color = s(art, "bgColor");
        }
    }
    if let Some(art) = attrs.get("artwork") {
        let photo = artwork_url(art);
        if !photo.is_empty() {
            *photo_url = photo;
        }
    }
    if let Some(editorial) = attrs.get("editorialArtwork") {
        for key in ["centeredFullscreenBackground", "bannerUber"] {
            if let Some(art) = editorial.get(key) {
                let banner = artwork_url(art);
                if !banner.is_empty() {
                    *banner_url = banner;
                    break;
                }
            }
        }
    }
    true
}

const DEEZER_QUERY: &str = r#"query ArtistFull($artistId: String!, $relatedArtistFirst: Int!, $liveEventsFirst: Int!) {
  artist(artistId: $artistId) {
    ...ArtistMasthead
    relatedArtists: relatedArtist(first: $relatedArtistFirst) {
      edges {
        cursor
        node {
          ...ArtistBase
          __typename
        }
        __typename
      }
      pageInfo {
        hasNextPage
        hasPreviousPage
        startCursor
        endCursor
        __typename
      }
      __typename
    }
    liveEvents(
      first: $liveEventsFirst
      types: [CONCERT, FESTIVAL]
      statuses: [PENDING]
    ) {
      edges {
        node {
          id
          __typename
        }
        __typename
      }
      pageInfo {
        endCursor
        hasNextPage
        __typename
      }
      __typename
    }
    __typename
  }
  me {
    userFavorites {
      byArtist(artistId: $artistId) {
        estimatedTracksCount
        __typename
      }
      __typename
    }
    __typename
  }
}

fragment ArtistMasthead on Artist {
  ...ArtistBase
  ...ArtistBio
  ...ArtistSocial
  onTour
  status
  __typename
}

fragment ArtistBase on Artist {
  id
  name
  fansCount
  hasSmartRadio
  isFavorite
  picture {
    ...PictureSmall
    ...PictureMedium
    ...PictureLarge
    __typename
  }
  __typename
}

fragment PictureSmall on Picture {
  id
  small: urls(pictureRequest: {height: 100, width: 100})
  explicitStatus
  __typename
}

fragment PictureMedium on Picture {
  id
  medium: urls(pictureRequest: {width: 264, height: 264})
  explicitStatus
  __typename
}

fragment PictureLarge on Picture {
  id
  large: urls(pictureRequest: {width: 500, height: 500})
  explicitStatus
  __typename
}

fragment ArtistBio on Artist {
  bio {
    full
    __typename
  }
  __typename
}

fragment ArtistSocial on Artist {
  social {
    twitter
    facebook
    website
    instagram
    __typename
  }
  __typename
}"#;

fn fetch_deezer(name: &str, profile: &mut ArtistProfile, photo_url: &mut String, banner_url: &mut String) -> bool {
    let url = format!(
        "https://api.deezer.com/search/artist?q={}&limit=25",
        encoded(name)
    );
    let Ok(found) = get_json(&url, &[], 8) else {
        return false;
    };
    let wanted = name_key(name);
    let rows = found.get("data").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let best = rows
        .into_iter()
        .filter(|r| {
            let n = s(r, "name");
            !n.is_empty() && name_key(&n) == wanted
        })
        .max_by(|a, b| {
            let fa = a.get("nb_fan").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let fb = b.get("nb_fan").and_then(|v| v.as_f64()).unwrap_or(0.0);
            fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal)
        });
    let Some(row) = best else {
        return false;
    };
    let id = row
        .get("id")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    if id.is_empty() {
        return false;
    }
    profile.platforms_id.insert("deezer".into(), id.clone());
    let picture = ["picture_xl", "picture_big", "picture_medium"]
        .iter()
        .map(|k| s(&row, k))
        .find(|u| !u.is_empty() && !u.contains("d41d8cd98f00b204e9800998ecf8427e"))
        .unwrap_or_default();
    if photo_url.is_empty() && !picture.is_empty() {
        *photo_url = picture;
    }
    let mut got = false;
    if let Ok(auth) = get_json("https://auth.deezer.com/login/anonymous?jo=p&rto=c&i=c", &[], 8) {
        if let Some(jwt) = auth.get("jwt").and_then(|v| v.as_str()) {
            let bearer = format!("Bearer {jwt}");
            let body = json!({
                "operationName": "ArtistFull",
                "variables": {
                    "artistId": id,
                    "relatedArtistFirst": 10,
                    "liveEventsFirst": 1
                },
                "query": DEEZER_QUERY
            });
            if let Ok(payload) = post_json(
                "https://pipe.deezer.com/api",
                &[
                    ("Authorization", bearer.as_str()),
                    ("Accept-Language", "en"),
                    ("Referer", "https://www.deezer.com/"),
                    ("Content-Type", "application/json"),
                ],
                &body,
                10,
            ) {
                if let Some(artist) = payload.get("data").and_then(|d| d.get("artist")).filter(|v| v.is_object()) {
                    let bio_html = artist
                        .get("bio")
                        .and_then(|b| b.get("full"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if profile.bio.trim().is_empty() && !bio_html.is_empty() {
                        profile.bio = format_bio(bio_html);
                    }
                    if let Some(social) = artist.get("social") {
                        for key in ["twitter", "facebook", "website", "instagram"] {
                            let value = s(social, key);
                            if !value.is_empty() {
                                profile.social.entry(key.to_string()).or_insert(value);
                            }
                        }
                    }
                    if let Some(edges) = artist
                        .get("relatedArtists")
                        .and_then(|r| r.get("edges"))
                        .and_then(|v| v.as_array())
                    {
                        for edge in edges {
                            if let Some(n) = edge
                                .get("node")
                                .and_then(|n| n.get("name"))
                                .and_then(|v| v.as_str())
                            {
                                let n = n.trim();
                                if !n.is_empty() && !profile.related_artists.iter().any(|x| x == n) {
                                    profile.related_artists.push(n.to_string());
                                }
                            }
                        }
                    }
                    got = true;
                }
            }
        }
    }
    let _ = banner_url;
    got
}


const SPOTIFY_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const SPOTIFY_SEARCH_HASH: &str = "b50ebd72524415b132ddaca04158fd7aca529da28be322c9924643c0633df5bd";
const SPOTIFY_OVERVIEW_HASH: &str = "9f8134ef565e78621f1e1793555bd6633c5ac144ae0f89604ed3ae3f80b3c8e6";

fn spotify_embed(kind: &str, id: &str) -> Option<Value> {
    let url = format!("https://open.spotify.com/embed/{kind}/{id}");
    let mut resp = agent(12)
        .get(&url)
        .header("User-Agent", SPOTIFY_UA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()
        .ok()?;
    if !(200..300).contains(&resp.status().as_u16()) {
        return None;
    }
    let html = resp.body_mut().read_to_string().ok()?;
    let marker = html.find("id=\"__NEXT_DATA__\"")?;
    let gt = html[marker..].find('>')? + marker + 1;
    let end = html[gt..].find("</script>")? + gt;
    serde_json::from_str(html[gt..end].trim()).ok()
}

fn spotify_token() -> Option<String> {
    static TOKEN: OnceLock<Mutex<Option<(String, std::time::Instant)>>> = OnceLock::new();
    let lock = TOKEN.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((token, at)) = guard.as_ref() {
            if at.elapsed() < Duration::from_secs(280) {
                return Some(token.clone());
            }
        }
    }
    let payload = spotify_embed("artist", "6XyY86QOPPrYVGvF9ch6wz")?;
    let token = payload
        .get("props")?
        .get("pageProps")?
        .get("state")?
        .get("settings")?
        .get("session")?
        .get("accessToken")?
        .as_str()?
        .to_string();
    if token.is_empty() {
        return None;
    }
    if let Ok(mut guard) = lock.lock() {
        *guard = Some((token.clone(), std::time::Instant::now()));
    }
    Some(token)
}

fn spotify_persisted_query(
    operation: &str,
    variables: Value,
    hash: &str,
    token: &str,
) -> Result<Value, String> {
    let variables = serde_json::to_string(&variables).map_err(|_| "Bad variables.".to_string())?;
    let extensions = json!({
        "persistedQuery": {
            "version": 1,
            "sha256Hash": hash
        }
    })
    .to_string();
    let url = format!(
        "https://api-partner.spotify.com/pathfinder/v1/query?operationName={}&variables={}&extensions={}",
        encoded(operation),
        encoded(&variables),
        encoded(&extensions)
    );
    let auth = format!("Bearer {token}");
    get_json(
        &url,
        &[
            ("Authorization", auth.as_str()),
            ("User-Agent", SPOTIFY_UA),
            ("app-platform", "WebPlayer"),
        ],
        12,
    )
}

fn spotify_artist_banner(name: &str, profile: &mut ArtistProfile, banner_url: &mut String) -> bool {
    let Some(token) = spotify_token() else {
        return false;
    };
    let wanted = name_key(name);
    let search = spotify_persisted_query(
        "searchSuggestions",
        json!({
            "query": name,
            "limit": 20,
            "numberOfTopResults": 20,
            "offset": 0,
            "includeAuthors": false
        }),
        SPOTIFY_SEARCH_HASH,
        &token,
    );
    let items = search
        .ok()
        .and_then(|d| d.get("data")?.get("searchV2")?.get("topResultsV2")?.get("itemsV2")?.as_array().cloned())
        .unwrap_or_default();
    let mut artist_id = String::new();
    for entry in items {
        let Some(item) = entry.get("item") else { continue };
        if item.get("__typename").and_then(|v| v.as_str()) != Some("ArtistResponseWrapper") {
            continue;
        }
        let Some(data) = item.get("data") else { continue };
        let found_name = data
            .get("profile")
            .and_then(|p| p.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if found_name.is_empty() || name_key(found_name) != wanted {
            continue;
        }
        let uri = data.get("uri").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(id) = uri.rsplit(':').next() {
            if !id.is_empty() {
                artist_id = id.to_string();
                break;
            }
        }
    }
    if artist_id.is_empty() {
        return false;
    }
    profile.platforms_id.insert("spotify".into(), artist_id.clone());
    if !banner_url.trim().is_empty() {
        return true;
    }
    let overview = spotify_persisted_query(
        "queryArtistOverview",
        json!({
            "uri": format!("spotify:artist:{artist_id}"),
            "locale": "",
            "preReleaseV2": false
        }),
        SPOTIFY_OVERVIEW_HASH,
        &token,
    );
    let Ok(payload) = overview else {
        return true;
    };
    let Some(artist) = payload.get("data").and_then(|d| d.get("artistUnion")) else {
        return true;
    };
    if artist.get("__typename").and_then(|v| v.as_str()) != Some("Artist") {
        return true;
    }
    let header = artist.get("headerImage").and_then(|h| h.get("data"));
    if let Some(header) = header {
        if header.get("__typename").and_then(|v| v.as_str()) == Some("ImageV2") {
            if let Some(sources) = header.get("sources").and_then(|s| s.as_array()) {
                if let Some(best) = sources
                    .iter()
                    .filter_map(|s| s.get("url").and_then(|u| u.as_str()))
                    .filter(|u| !u.trim().is_empty())
                    .max_by_key(|u| {
                        sources
                            .iter()
                            .find(|s| s.get("url").and_then(|x| x.as_str()) == Some(*u))
                            .map(|s| {
                                s.get("width")
                                    .or_else(|| s.get("maxWidth"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(0)
                            })
                            .unwrap_or(0)
                    })
                {
                    *banner_url = best.to_string();
                }
            }
        }
    }
    true
}

/// Fetch the artist's bio, facts, photo and banner directly from Apple Music
/// and Deezer. Best effort: every field is optional when a service fails.
pub fn fetch_artist_client(name: &str, lang: &str) -> Option<ClientFetch> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut profile = ArtistProfile {
        name: name.to_string(),
        ..ArtistProfile::default()
    };
    let mut photo_url = String::new();
    let mut banner_url = String::new();
    let mut got = false;
    if fetch_apple(name, &mut profile, &mut photo_url, &mut banner_url) {
        got = true;
    }
    if fetch_deezer(name, &mut profile, &mut photo_url, &mut banner_url) {
        got = true;
    }
    if banner_url.trim().is_empty() && spotify_artist_banner(name, &mut profile, &mut banner_url) {
        got = true;
    }
    let _ = lang;
    let useful = got
        || !profile.bio.trim().is_empty()
        || !photo_url.trim().is_empty()
        || !banner_url.trim().is_empty();
    useful.then_some(ClientFetch {
        profile,
        photo_url,
        banner_url,
    })
}


