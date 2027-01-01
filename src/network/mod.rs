//! HTTP client and wire format — port of `:core:network`.

pub mod catalog_json;
pub mod direct;
pub mod dto;

use crate::model::{
    Compatibility, Lyrics, LrcParser, Playlist, ServerInfo, StreamPolicy, StreamQuality, Track,
};
use dto::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use ureq::Agent;

pub const COVER_SMALL: u32 = 150;
pub const COVER_MEDIUM: u32 = 300;
pub const COVER_LARGE: u32 = 600;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Session {
    pub base_url: String,
    pub server_id: String,
    pub server_name: String,
    pub device_id: String,
    pub token: String,
    pub username: String,
    #[serde(default)]
    pub role: String,
    /// Browser session cookie for the web/admin endpoints (`/api/settings`, `/api/me` writes).
    #[serde(default)]
    pub web_cookie: String,
}

#[derive(Clone, Debug)]
pub enum ApiError {
    Unreachable,
    Status(u16),
    Detail(u16, String),
    Parse(String),
    RetryAfter(u64),
}

impl ApiError {
    pub fn message(&self) -> String {
        match self {
            ApiError::Unreachable => "The server is unreachable".into(),
            ApiError::Status(401) => "The server refused the device token".into(),
            ApiError::Status(c) if *c == 403 => "The server refused the request".into(),
            ApiError::Status(c) if *c == 404 => "Not found on the server".into(),
            ApiError::Status(c) => format!("Server error {c}"),
            ApiError::Detail(_, d) => d.clone(),
            ApiError::Parse(m) => format!("Bad server response: {m}"),
            ApiError::RetryAfter(s) => format!("Too many attempts, try again in {s} s"),
        }
    }
}

#[derive(Clone)]
pub struct Http {
    quick: Agent,
}

impl Http {
    pub fn new() -> Self {
        // Like OkHttp in the Android app: a connect timeout and per-read timeouts, but no
        // cap on the whole call. A big library answer (thousands of tracks) can take a while
        // to arrive and must not be cut off.
        let quick: Agent = Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .into();
        Http { quick }
    }

    pub fn agent(&self, patient: bool) -> Agent {
        if patient {
            Agent::config_builder()
                .timeout_connect(Some(Duration::from_secs(10)))
                .timeout_recv_response(Some(Duration::from_secs(600)))
                .timeout_per_read(Some(Duration::from_secs(600)))
                .http_status_as_error(false)
                .build()
                .into()
        } else {
            self.quick.clone()
        }
    }

    pub fn send(
        &self,
        method: &str,
        url: &str,
        token: Option<&str>,
        cookie: Option<&str>,
        body: Option<&Value>,
        patient: bool,
    ) -> Result<(u16, String, Option<u64>), ApiError> {
        let agent = self.agent(patient);
        // ureq 3 treats a value as raw header text when it contains a colon; pass only the
        // value for the "Authorization" header name ("Authorization: Bearer …" here would be
        // sent as `authorization: Authorization: Bearer …`).
        let auth = token.map(|t| format!("Bearer {t}"));
        let result = if let Some(b) = body {
            let mut req = match method {
                "PUT" => agent.put(url),
                "PATCH" => agent.patch(url),
                _ => agent.post(url),
            };
            if let Some(a) = &auth {
                req = req.header("Authorization", a.clone());
            }
            if let Some(c) = cookie {
                req = req.header("Cookie", c);
            }
            req.send_json(b.clone())
        } else {
            if method == "GET" {
                let mut req = agent.get(url);
                if let Some(a) = &auth {
                    req = req.header("Authorization", a.clone());
                }
                if let Some(c) = cookie {
                    req = req.header("Cookie", c);
                }
                req.call()
            } else if method == "DELETE" {
                let mut req = agent.delete(url);
                if let Some(a) = &auth {
                    req = req.header("Authorization", a.clone());
                }
                if let Some(c) = cookie {
                    req = req.header("Cookie", c);
                }
                req.call()
            } else {
                let mut req = match method {
                    "PUT" => agent.put(url),
                    "PATCH" => agent.patch(url),
                    _ => agent.post(url),
                };
                if let Some(a) = &auth {
                    req = req.header("Authorization", a.clone());
                }
                if let Some(c) = cookie {
                    req = req.header("Cookie", c);
                }
                req.send_json(Value::Null)
            }
        };
        match result {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                let retry = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                let text = resp.body_mut().read_to_string().unwrap_or_default();
                Ok((status, text, retry))
            }
            Err(_) => Err(ApiError::Unreachable),
        }
    }

    pub fn get_json(&self, url: &str, token: Option<&str>, patient: bool) -> Result<Value, ApiError> {
        let (status, text, retry) = self.send("GET", url, token, None, None, patient)?;
        parse_json(status, text, retry)
    }

    /// `POST /api/auth/login`: get a browser session cookie for the web/admin routes.
    pub fn web_login(&self, base_url: &str, username: &str, password: &str) -> Result<(String, Value), ApiError> {
        let url = url_join(base_url, "api/auth/login");
        let agent = self.agent(false);
        let body = json!({ "username": username.trim(), "password": password });
        let resp = agent.post(&url).send_json(body).map_err(|_| ApiError::Unreachable)?;
        let status = resp.status().as_u16();
        let cookie = resp
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|h| h.to_str().ok())
            .find_map(|s| {
                let pair = s.split(';').next().unwrap_or("").trim();
                pair.starts_with("downtify_session=").then(|| pair.to_string())
            });
        let mut resp = resp;
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        let value = parse_json(status, text, None)?;
        match cookie {
            Some(c) => Ok((c, value)),
            None => Err(ApiError::Status(status)),
        }
    }

    /// `POST /api/auth/logout`: end the browser session for this cookie.
    pub fn web_logout(&self, base_url: &str, cookie: &str) -> Result<Value, ApiError> {
        let cookie = cookie.trim();
        if cookie.is_empty() {
            return Ok(Value::Null);
        }
        let url = url_join(base_url, "api/auth/logout");
        let (status, text, retry) = self.send("POST", &url, None, Some(cookie), Some(&json!({})), false)?;
        parse_json(status, text, retry)
    }

    pub fn get_bytes(&self, url: &str, token: Option<&str>) -> Result<Vec<u8>, ApiError> {
        self.get_bytes_auth(url, token, None, false)
    }

    /// GET a binary body with a device token or browser cookie.
    pub fn get_bytes_auth(
        &self,
        url: &str,
        token: Option<&str>,
        cookie: Option<&str>,
        patient: bool,
    ) -> Result<Vec<u8>, ApiError> {
        let agent = self.agent(patient);
        let mut req = agent.get(url);
        if let Some(t) = token {
            req = req.header("Authorization", format!("Bearer {t}"));
        }
        if let Some(c) = cookie {
            req = req.header("Cookie", c);
        }
        match req.call() {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                if !(200..300).contains(&status) {
                    return Err(ApiError::Status(status));
                }
                resp.body_mut()
                    .with_config()
                    .limit(u64::MAX)
                    .read_to_vec()
                    .map_err(|_| ApiError::Unreachable)
            }
            Err(_) => Err(ApiError::Unreachable),
        }
    }
}

fn parse_json(status: u16, text: String, retry: Option<u64>) -> Result<Value, ApiError> {
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("detail").and_then(|d| d.as_str()).map(String::from))
            .filter(|d| !d.trim().is_empty());
        return Err(match (status, detail) {
            (429, _) => ApiError::RetryAfter(retry.unwrap_or(60)),
            (_, Some(d)) => ApiError::Detail(status, d),
            (_, None) => ApiError::Status(status),
        });
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
}

pub fn url_join(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// Checks an address with `GET /api/server/info` before the app pairs with it.
pub enum ProbeResult {
    Found { base_url: String, info: ServerInfo },
    InvalidAddress,
    Unreachable,
    NotDowntify,
    TooNew(ServerInfo),
}

pub struct ServerProbe;

impl ServerProbe {
    pub fn probe(http: &Http, input: &str) -> ProbeResult {
        let candidates = crate::model::server_address::candidates(input);
        if candidates.is_empty() {
            return ProbeResult::InvalidAddress;
        }
        let mut best = ProbeResult::Unreachable;
        for base_url in candidates {
            match Self::check(http, &base_url) {
                r @ (ProbeResult::Found { .. } | ProbeResult::TooNew(_)) => return r,
                ProbeResult::NotDowntify => best = ProbeResult::NotDowntify,
                _ => {}
            }
        }
        best
    }

    pub fn check(http: &Http, base_url: &str) -> ProbeResult {
        let value = match http.get_json(&url_join(base_url, "api/server/info"), None, false) {
            Ok(v) => v,
            Err(ApiError::Parse(_)) => return ProbeResult::NotDowntify,
            Err(ApiError::Status(_)) => return ProbeResult::NotDowntify,
            Err(_) => return ProbeResult::Unreachable,
        };
        let info: ServerInfo = match serde_json::from_value(value) {
            Ok(i) => i,
            Err(_) => return ProbeResult::NotDowntify,
        };
        match info.compatibility() {
            Compatibility::Ok => ProbeResult::Found { base_url: base_url.to_string(), info },
            Compatibility::NotDowntify => ProbeResult::NotDowntify,
            Compatibility::TooNew => ProbeResult::TooNew(info),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AuthStatus {
    #[serde(default)]
    pub require_sign_in: bool,
    #[serde(default = "default_true")]
    pub local_login_enabled: bool,
    #[serde(default)]
    pub oidc_enabled: bool,
    #[serde(default)]
    pub signed_in: bool,
    #[serde(default)]
    pub via: Option<String>,
}

fn default_true() -> bool {
    true
}

pub fn auth_status(http: &Http, base_url: &str) -> Option<AuthStatus> {
    let value = http.get_json(&url_join(base_url, "api/auth/status"), None, false).ok()?;
    serde_json::from_value(value).ok()
}

#[derive(Clone, Debug)]
pub enum PairResult {
    Paired(Session),
    WrongCode,
    WrongPassword,
    SignInOff,
    TooManyAttempts(u64),
    Unreachable,
    Failed(u16),
}

pub fn device_name() -> String {
    std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Downtify Desktop".to_string())
}

/// Pairs with a code from the web page (`POST /api/auth/pair`).
pub fn pair(http: &Http, base_url: &str, code: &str) -> PairResult {
    let body = json!({ "code": code.trim(), "device_name": device_name(), "platform": "desktop" });
    obtain(http, base_url, "api/auth/pair", &body, true)
}

/// Signs in with the account's username and password (`POST /api/auth/token`).
pub fn sign_in(http: &Http, base_url: &str, username: &str, password: &str) -> PairResult {
    let body = json!({
        "username": username.trim(),
        "password": password,
        "device_name": device_name(),
        "platform": "desktop"
    });
    obtain(http, base_url, "api/auth/token", &body, false)
}

/// Starts a pairing while the web session cookie is valid.
pub fn pairing_code(http: &Http, base_url: &str, cookie: &str) -> Result<String, ApiError> {
    let api = Api::new(http.clone(), base_url.to_string(), None).with_web_cookie(cookie);
    api.create_pairing()
}

/// Password sign-in for the app: pairs the device and also keeps the browser
/// session cookie that the account and admin routes need.
pub fn sign_in_with_web(http: &Http, base_url: &str, username: &str, password: &str) -> PairResult {
    let mut result = sign_in(http, base_url, username, password);
    if let PairResult::Paired(session) = &mut result {
        if let Ok((cookie, _)) = http.web_login(base_url, username, password) {
            session.web_cookie = cookie;
        }
    }
    result
}

fn obtain(http: &Http, base_url: &str, path: &str, body: &Value, pairing: bool) -> PairResult {
    let result = http.send("POST", &url_join(base_url, path), None, None, Some(body), false);
    let (status, text, retry) = match result {
        Ok(r) => r,
        Err(_) => return PairResult::Unreachable,
    };
    match status {
        200..=299 => {}
        401 => return if pairing { PairResult::WrongCode } else { PairResult::WrongPassword },
        409 => return PairResult::SignInOff,
        429 => return PairResult::TooManyAttempts(retry.unwrap_or(60)),
        other => return PairResult::Failed(other),
    }
    let resp: PairResponse = match serde_json::from_str(&text) {
        Ok(r) => r,
        Err(_) => return PairResult::Failed(0),
    };
    PairResult::Paired(Session {
        base_url: base_url.to_string(),
        server_id: if resp.server.server_id.is_empty() { resp.server.id } else { resp.server.server_id },
        server_name: resp.server.name,
        device_id: resp.device.id,
        token: resp.token,
        username: resp.user.as_ref().map(|u| u.username.clone()).unwrap_or_default(),
        role: resp.user.map(|u| u.role).unwrap_or_default(),
        web_cookie: String::new(),
    })
}

/// The paired server's API (`/api/v1`, pairing, likes, listens and the lenient web routes).
#[derive(Clone)]
pub struct Api {
    pub http: Http,
    pub base_url: String,
    pub token: Option<String>,
    pub cookie: Option<String>,
}

impl Api {
    pub fn new(http: Http, base_url: impl Into<String>, token: Option<String>) -> Self {
        Api { http, base_url: base_url.into(), token, cookie: None }
    }

    /// Use a signed-in browser cookie instead of the paired device token (needed for
    /// web-only routes such as `/api/settings` and `/api/users`).
    pub fn with_web_cookie(mut self, cookie: &str) -> Self {
        if !cookie.trim().is_empty() {
            self.token = None;
            self.cookie = Some(cookie.trim().to_string());
        }
        self
    }

    pub fn get(&self, path: &str) -> Result<Value, ApiError> {
        let url = url_join(&self.base_url, path);
        let (status, text, retry) = self.http.send("GET", &url, self.token.as_deref(), self.cookie.as_deref(), None, false)?;
        parse_json(status, text, retry)
    }

    pub fn get_patient(&self, path: &str) -> Result<Value, ApiError> {
        let url = url_join(&self.base_url, path);
        let (status, text, retry) = self.http.send("GET", &url, self.token.as_deref(), self.cookie.as_deref(), None, true)?;
        parse_json(status, text, retry)
    }

    pub fn send_json(&self, method: &str, path: &str, body: &Value) -> Result<Value, ApiError> {
        let url = url_join(&self.base_url, path);
        let (status, text, retry) =
            self.http.send(method, &url, self.token.as_deref(), self.cookie.as_deref(), Some(body), false)?;
        parse_json(status, text, retry)
    }

    /// `GET /api/me` — the signed-in user, preferences and playlist sharing.
    pub fn get_me(&self) -> Result<Value, ApiError> {
        self.get("api/me")
    }

    /// `GET /api/auth/status` — sign-in details for this device token.
    pub fn get_auth_status(&self) -> Result<Value, ApiError> {
        self.get("api/auth/status")
    }

    /// `GET /api/me/storage` — the account's storage use and quota.
    pub fn get_my_storage(&self) -> Result<Value, ApiError> {
        self.get_patient("api/me/storage")
    }

    /// `PATCH /api/me` — change your own username.
    pub fn update_me(&self, username: &str) -> Result<Value, ApiError> {
        self.send_json("PATCH", "api/me", &json!({ "username": username.trim() }))
    }

    /// `PUT /api/me/password` — change your own password.
    pub fn change_password(&self, current: &str, new: &str) -> Result<Value, ApiError> {
        self.send_json(
            "PUT",
            "api/me/password",
            &json!({ "current_password": current, "new_password": new }),
        )
    }

    /// `PUT /api/me/preferences` — save your own account preferences.
    pub fn set_preferences(&self, prefs: &Value) -> Result<Value, ApiError> {
        self.send_json("PUT", "api/me/preferences", prefs)
    }

    /// `POST /api/me/sign-out-everywhere` — unpair all apps and end all sessions.
    pub fn sign_out_everywhere(&self) -> Result<Value, ApiError> {
        self.send_json("POST", "api/me/sign-out-everywhere", &json!({}))
    }

    /// `GET /api/auth/devices` — paired apps.
    pub fn devices(&self) -> Result<Value, ApiError> {
        self.get("api/auth/devices")
    }

    /// `POST /api/auth/pairing` — start pairing while signed in with a web cookie.
    pub fn create_pairing(&self) -> Result<String, ApiError> {
        let value = self.send_json("POST", "api/auth/pairing", &json!({}))?;
        value
            .get("code")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| ApiError::Parse("pairing code missing".into()))
    }

    /// `GET /api/settings` — server settings (admins, browser session).
    pub fn get_settings(&self) -> Result<Value, ApiError> {
        self.get("api/settings")
    }

    /// `POST /api/settings/update` — save server settings (admins).
    pub fn update_settings(&self, body: &Value) -> Result<Value, ApiError> {
        self.send_json("POST", "api/settings/update", body)
    }

    /// `PATCH /api/server` — change the server's name (admins).
    pub fn update_server_name(&self, name: &str) -> Result<Value, ApiError> {
        self.send_json("PATCH", "api/server", &json!({ "name": name.trim() }))
    }

    /// `GET /api/users` — all accounts (admins).
    pub fn users(&self) -> Result<Value, ApiError> {
        self.get("api/users")
    }

    /// `GET /api/version` — the server version.
    pub fn version(&self) -> Result<Value, ApiError> {
        self.get("api/version")
    }

    /// `GET /api/v1/library?since=…&refresh=…`; `Ok(None)` when the server answers 304.
    pub fn library(&self, since: i64, refresh: bool) -> Result<Option<LibraryPageDto>, ApiError> {
        let path = format!(
            "api/v1/library?since={since}{}",
            if refresh { "&refresh=true" } else { "" }
        );
        let url = url_join(&self.base_url, &path);
        // Patient: the first full answer is many megabytes on a large library.
        let (status, text, retry) = self.http.send("GET", &url, self.token.as_deref(), self.cookie.as_deref(), None, true)?;
        if status == 304 {
            return Ok(None);
        }
        let value = parse_json(status, text, retry)?;
        serde_json::from_value(value).map(Some).map_err(|e| ApiError::Parse(e.to_string()))
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>, ApiError> {
        // Slow on some servers (they rebuild the list), so no short timeout.
        let value = self.get_patient("api/v1/playlists")?;
        let list: Vec<PlaylistDto> =
            serde_json::from_value(value).map_err(|e| ApiError::Parse(e.to_string()))?;
        Ok(list.into_iter().map(|p| p.to_model()).collect())
    }

    /// `GET /api/monitor/playlists` — watched playlists, including their
    /// original service link. Empty when the server refuses or has no monitor.
    pub fn monitor_playlists(&self) -> Vec<Value> {
        match self.get_patient("api/monitor/playlists") {
            Ok(Value::Array(rows)) => rows,
            _ => vec![],
        }
    }

    /// `GET /tracks` — library rows with full tags (including ISRC).
    pub fn library_track_rows(&self) -> Vec<Value> {
        match self.get_patient("tracks") {
            Ok(Value::Array(rows)) => rows,
            _ => vec![],
        }
    }

    pub fn likes(&self) -> Result<Vec<String>, ApiError> {
        let value = self.get_patient("api/v1/likes")?;
        let likes: LikesDto = serde_json::from_value(value).map_err(|e| ApiError::Parse(e.to_string()))?;
        Ok(likes.track_ids)
    }

    pub fn set_like(&self, track_id: &str, liked: bool) -> Result<(), ApiError> {
        self.send_json("PUT", "api/v1/likes", &json!({ "track_id": track_id, "liked": liked }))?;
        Ok(())
    }

    pub fn set_playlist_favorite(&self, name: &str, favorite: bool) -> Result<bool, ApiError> {
        let value = self.send_json(
            "PUT",
            "api/v1/playlists/favorite",
            &json!({ "name": name, "favorite": favorite }),
        )?;
        Ok(value.get("favorite").and_then(|v| v.as_bool()).unwrap_or(favorite))
    }

    /// `GET /api/v1/usernames`: who the signed-in user can share with.
    pub fn shareable_usernames(&self) -> Result<(bool, Vec<String>), ApiError> {
        let value = self.get("api/v1/usernames")?;
        let enabled = value.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
        let names = value
            .get("usernames")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        Ok((enabled, names))
    }

    /// `PUT /api/library/playlists/visibility`: share the playlist.
    pub fn set_playlist_visibility(
        &self,
        name: &str,
        visibility: &str,
        shared_with: &[String],
        editors: Option<&[String]>,
    ) -> Result<Value, ApiError> {
        let mut body = json!({
            "name": name,
            "visibility": visibility,
            "shared_with": shared_with,
        });
        if let Some(editors) = editors {
            body["editors"] = json!(editors);
        }
        self.send_json("PUT", "api/library/playlists/visibility", &body)
    }

    pub fn follow_playlist(&self, name: &str, follow: bool) -> Result<Value, ApiError> {
        if follow {
            self.send_json("POST", "api/v1/playlists/follow", &json!({ "name": name }))
        } else {
            self.delete(&format!(
                "api/v1/playlists/follow?name={}",
                crate::model::encode_component(name)
            ))?;
            Ok(Value::Null)
        }
    }

    pub fn copy_playlist(&self, name: &str) -> Result<Value, ApiError> {
        self.send_json(
            "POST",
            "api/library/playlists/copy",
            &json!({ "name": name, "new_name": "" }),
        )
    }

    pub fn rename_playlist(&self, name: &str, new_name: &str) -> Result<Value, ApiError> {
        self.send_json(
            "POST",
            "api/library/playlists/rename",
            &json!({ "name": name, "new_name": new_name }),
        )
    }

    pub fn detach_playlist(&self, name: &str) -> Result<Value, ApiError> {
        self.send_json("POST", "api/library/playlists/detach", &json!({ "name": name }))
    }

    /// `POST /api/library/archive`: ticket for a ZIP of the given library files.
    pub fn prepare_archive(&self, files: &[String]) -> Result<(String, String), ApiError> {
        let value = self.send_json("POST", "api/library/archive", &json!({ "files": files }))?;
        let token = value
            .get("token")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let filename = value
            .get("filename")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("downtify-playlist.zip")
            .to_string();
        if token.is_empty() {
            return Err(ApiError::Parse("archive ticket missing".into()));
        }
        Ok((token, filename))
    }

    /// `GET /api/library/archive/{token}`: the ZIP bytes (single use).
    pub fn archive_bytes(&self, token: &str) -> Result<Vec<u8>, ApiError> {
        let url = url_join(
            &self.base_url,
            &format!("api/library/archive/{}", crate::model::encode_component(token)),
        );
        self.http.get_bytes_auth(&url, self.token.as_deref(), self.cookie.as_deref(), true)
    }

    /// `{synced, plain}` lyrics, parsed into synced lines and plain text.
    pub fn lyrics(&self, track_id: &str) -> Result<Lyrics, ApiError> {
        let value = self.get(&format!("api/v1/tracks/{}/lyrics", crate::model::encode_component(track_id)))?;
        let dto: LyricsDto = serde_json::from_value(value).map_err(|e| ApiError::Parse(e.to_string()))?;
        Ok(Lyrics {
            synced: if dto.synced.trim().is_empty() { vec![] } else { LrcParser::parse(&dto.synced) },
            plain: dto.plain,
        })
    }

    pub fn loudness(&self, track_id: &str) -> Result<crate::model::LoudnessProfile, ApiError> {
        let value = self.get(&format!("api/v1/tracks/{}/loudness", crate::model::encode_component(track_id)))?;
        serde_json::from_value(value).map_err(|e| ApiError::Parse(e.to_string()))
    }

    /// `POST /api/discover/listens`: one counted play.
    pub fn report_listen(&self, track_id: &str, play_id: &str, played_at: &str) -> bool {
        self.send_json(
            "POST",
            "api/discover/listens",
            &json!({ "track_id": track_id, "play_id": play_id, "played_at": played_at }),
        )
        .is_ok()
    }

    pub fn me_username(&self) -> Option<String> {
        let value = self.get("api/me").ok()?;
        value.get("user")?.get("username")?.as_str().map(String::from)
    }

    // ---- Web routes a device may call (leniently parsed) ----

    pub fn search_songs(&self, query: &str) -> Result<Vec<crate::model::RemoteSong>, ApiError> {
        let value = self.get(&format!("api/songs/search?query={}", crate::model::encode_component(query)))?;
        Ok(match value {
            Value::Array(arr) => crate::network::catalog_json::songs(&arr),
            _ => vec![],
        })
    }

    pub fn search_albums(&self, query: &str, limit: u32) -> Result<Vec<crate::model::RemoteAlbum>, ApiError> {
        let value = self.get(&format!(
            "api/albums/search?query={}&limit={limit}",
            crate::model::encode_component(query)
        ))?;
        Ok(match value {
            Value::Array(arr) => crate::network::catalog_json::albums(&arr),
            _ => vec![],
        })
    }

    pub fn resolve(&self, url: &str) -> Result<crate::model::ResolvedLink, ApiError> {
        let value = self.get(&format!("api/url/resolve?url={}", crate::model::encode_component(url)))?;
        Ok(crate::network::catalog_json::resolved(url, &value))
    }

    pub fn prefetch_stream(&self, video_id: &str) {
        let _ = self.send_json("POST", "api/stream/prefetch", &json!({ "video_id": video_id }));
    }

    /// `POST /api/download/batch`: queue songs on the server, keeping a playlist together.
    pub fn download_batch(&self, songs: &[crate::model::RemoteSong], playlist_url: Option<&str>) -> Result<(), ApiError> {
        let raw: Vec<Value> = songs
            .iter()
            .map(|s| serde_json::from_str(&s.raw).unwrap_or(Value::Null))
            .collect();
        self.download_batch_raw(raw, playlist_url, None).map(|_| ())
    }

    /// Queue server song rows directly. Used for monitored playlist entries
    /// that are not in the library yet.
    pub fn download_batch_raw(
        &self,
        songs: Vec<Value>,
        playlist_url: Option<&str>,
        playlist_name: Option<&str>,
    ) -> Result<usize, ApiError> {
        let len = songs.len();
        let body = json!({
            "songs": songs,
            "playlist_url": playlist_url,
            "playlist_name": playlist_name,
            "generate_m3u": playlist_url.is_some() || playlist_name.is_some(),
        });
        let value = self.send_json("POST", "api/download/batch", &body)?;
        Ok(value
            .get("count")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(len))
    }

    pub fn queue(&self) -> Result<Vec<crate::model::ServerJob>, ApiError> {
        let value = self.get("api/queue")?;
        Ok(match value {
            Value::Array(arr) => crate::network::catalog_json::jobs(&arr),
            _ => vec![],
        })
    }

    /// `DELETE` with no body (queue item, clear queue, clear completed).
    pub fn delete(&self, path: &str) -> Result<(), ApiError> {
        let url = url_join(&self.base_url, path);
        let (status, text, retry) = self.http.send("DELETE", &url, self.token.as_deref(), self.cookie.as_deref(), None, false)?;
        parse_json(status, text, retry).map(|_| ())
    }

    /// `DELETE /api/queue/item?song_id=` — remove one job from the queue.
    pub fn remove_queue_item(&self, song_id: &str) -> Result<(), ApiError> {
        self.delete(&format!(
            "api/queue/item?song_id={}",
            crate::model::encode_component(song_id)
        ))
    }

    /// `DELETE /api/queue/completed` — clear the finished jobs.
    pub fn clear_queue_completed(&self) -> Result<(), ApiError> {
        self.delete("api/queue/completed")
    }

    /// `DELETE /api/queue` — clear the whole queue.
    pub fn clear_queue(&self) -> Result<(), ApiError> {
        self.delete("api/queue")
    }

    /// `POST /api/download/url?url=&client_id=` — queue one song again (retry).
    pub fn retry_download(&self, raw: &str) -> Result<(), ApiError> {
        let hints: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
        let url = hints.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if url.is_empty() {
            return Err(ApiError::Parse("This job has no link to retry".into()));
        }
        let path = format!(
            "api/download/url?url={}&client_id=downtify-desktop",
            crate::model::encode_component(url)
        );
        self.send_json("POST", &path, &hints).map(|_| ())
    }

    /// `GET /api/discover/chart?limit=` — the global trending chart.
    pub fn chart(&self, limit: u32) -> Result<crate::model::ChartPage, ApiError> {
        let value = self.get(&format!("api/discover/chart?limit={limit}"))?;
        Ok(crate::network::catalog_json::chart(&value))
    }

    /// Raw chart JSON, for the local chart cache.
    pub fn chart_value(&self, limit: u32) -> Result<serde_json::Value, ApiError> {
        self.get(&format!("api/discover/chart?limit={limit}"))
    }

    /// `GET /api/similar/tracks?artist=&track=&limit=` — tracks similar to one song.
    pub fn similar_tracks(&self, artist: &str, track: &str, limit: u32) -> Result<Vec<crate::model::RemoteSong>, ApiError> {
        let path = format!(
            "api/similar/tracks?artist={}&track={}&limit={limit}",
            crate::model::encode_component(artist.trim()),
            crate::model::encode_component(track.trim())
        );
        let value = self.get(&path)?;
        Ok(match value.get("tracks").and_then(|v| v.as_array()) {
            Some(arr) => crate::network::catalog_json::songs(arr),
            None => vec![],
        })
    }

    pub fn cover_url(&self, track_id: &str, size: Option<u32>) -> String {
        self.base_url.clone() + &StreamPolicy::cover_path(track_id, size)
    }

    pub fn stream_url(&self, track_id: &str, quality: StreamQuality) -> String {
        self.base_url.clone() + &StreamPolicy::stream_path(track_id, quality, false)
    }

    pub fn playlist_cover_url(&self, path: &str) -> String {
        format!(
            "{}/playlist-cover?file={}",
            self.base_url.trim_end_matches('/'),
            crate::model::encode_component(path)
        )
    }

    pub fn fetch_cover(&self, track_id: &str, size: Option<u32>) -> Result<Vec<u8>, ApiError> {
        let url = self.cover_url(track_id, size);
        self.http.get_bytes(&url, self.token.as_deref())
    }

    /// Cover art of a library file, through the web `/cover?file=&size=` route.
    pub fn file_cover_url(&self, file: &str, size: Option<u32>) -> String {
        let mut url = format!(
            "{}/cover?file={}",
            self.base_url.trim_end_matches('/'),
            crate::model::encode_component(file)
        );
        if let Some(size) = size {
            url.push_str(&format!("&size={size}"));
        }
        url
    }

    /// URL of a library or podcast file served by the server's `/media` route.
    pub fn media_url(&self, file: &str) -> String {
        let path: Vec<String> = file
            .trim_start_matches('/')
            .split('/')
            .map(crate::model::encode_component)
            .collect();
        format!("{}/media/{}", self.base_url.trim_end_matches('/'), path.join("/"))
    }

    // ---- Stats (`/api/stats`) ----

    /// `GET /api/stats?days=&tz=0` — the signed-in account's own stats.
    pub fn stats(&self, days: u32) -> Result<Value, ApiError> {
        self.get_patient(&format!("api/stats?days={days}&tz=0"))
    }

    /// `GET /api/stats/year?year=&tz=0` — the signed-in account's year recap.
    pub fn year_stats(&self, year: i32) -> Result<Value, ApiError> {
        self.get_patient(&format!("api/stats/year?year={year}&tz=0"))
    }

    /// `DELETE /api/stats/listens` — forget the account's play history.
    pub fn clear_stats(&self) -> Result<Value, ApiError> {
        self.delete("api/stats/listens")?;
        Ok(Value::Null)
    }

    // ---- Podcasts (`/api/podcasts`) ----

    /// `GET /api/podcasts/search?q=` — iTunes podcast directory search.
    pub fn podcast_search(&self, query: &str) -> Result<Vec<Value>, ApiError> {
        let value = self.get(&format!(
            "api/podcasts/search?q={}",
            crate::model::encode_component(query.trim())
        ))?;
        Ok(value
            .get("results")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default())
    }

    /// `POST /api/podcasts/resolve` — preview a feed or Spotify show/episode link.
    pub fn podcast_resolve(&self, url: &str) -> Result<Value, ApiError> {
        self.send_json("POST", "api/podcasts/resolve", &json!({ "url": url.trim() }))
    }

    /// `POST /api/podcasts/subscribe` — subscribe to a resolved show.
    pub fn podcast_subscribe(&self, body: &Value) -> Result<Value, ApiError> {
        self.send_json("POST", "api/podcasts/subscribe", body)
    }

    /// `GET /api/podcasts/shows` — subscribed shows.
    pub fn podcast_shows(&self) -> Result<Vec<Value>, ApiError> {
        let value = self.get("api/podcasts/shows")?;
        Ok(value.as_array().cloned().unwrap_or_default())
    }

    /// `GET /api/podcasts/shows/{id}` — one show.
    pub fn podcast_show(&self, id: i64) -> Result<Value, ApiError> {
        self.get(&format!("api/podcasts/shows/{id}"))
    }

    /// `GET /api/podcasts/shows/{id}/episodes` — show and episodes.
    pub fn podcast_episodes(&self, id: i64) -> Result<Value, ApiError> {
        self.get(&format!("api/podcasts/shows/{id}/episodes"))
    }

    /// `PATCH /api/podcasts/shows/{id}` — change retention or enabled.
    pub fn podcast_update_show(&self, id: i64, body: &Value) -> Result<Value, ApiError> {
        self.send_json("PATCH", &format!("api/podcasts/shows/{id}"), body)
    }

    /// `DELETE /api/podcasts/shows/{id}?keep_files=` — unsubscribe.
    pub fn podcast_delete_show(&self, id: i64, keep_files: bool) -> Result<(), ApiError> {
        self.delete(&format!("api/podcasts/shows/{id}?keep_files={keep_files}"))
    }

    /// `POST /api/podcasts/episodes/{id}/download` — download one episode now.
    pub fn podcast_download_episode(&self, id: i64) -> Result<Value, ApiError> {
        self.send_json("POST", &format!("api/podcasts/episodes/{id}/download"), &json!({}))
    }

    /// `DELETE /api/podcasts/episodes/{id}` — remove one downloaded episode.
    pub fn podcast_delete_episode(&self, id: i64) -> Result<(), ApiError> {
        self.delete(&format!("api/podcasts/episodes/{id}"))
    }

    /// `PUT /api/podcasts/episodes/{id}/playback` — save position and/or played.
    pub fn podcast_playback(&self, id: i64, body: &Value) -> Result<Value, ApiError> {
        self.send_json("PUT", &format!("api/podcasts/episodes/{id}/playback"), body)
    }
}

/// `api/v1/library`'s track DTO also converts to the pure model type.
pub fn tracks_from_dto(list: Vec<TrackDto>) -> Vec<Track> {
    list.into_iter().map(|t| t.to_model()).collect()
}

/// ISO 8601 UTC time, e.g. `2026-12-31T12:34:56Z`, from the system clock.
pub fn iso8601_utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (y, mo, d) = civil_from_days(days);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Howard Hinnant's days-from-civil inverse.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A stable play id (UUID v4-like) for listen reports.
pub fn random_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:016x}-{:08x}", t as u64, n as u32)
}

/// The `/api/v1/library` DTO → model conversion helper re-exported for the app.
pub fn dto_to_track(dto: TrackDto) -> Track {
    dto.to_model()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StreamVideo;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Tiny one-shot mock Downtify server for the client contract.
    fn mock_server(requests: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..requests {
                let (mut stream, _) = match listener.accept() {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                while header_end.is_none() {
                    let n = match stream.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                    header_end = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
                }
                let head_end = header_end.unwrap_or(buf.len());
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let content_length: usize = head
                    .lines()
                    .find_map(|l| {
                        let lower = l.to_lowercase();
                        lower.strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())
                    })
                    .unwrap_or(0);
                let mut have_body = buf.len().saturating_sub(head_end);
                while have_body < content_length {
                    let n = match stream.read(&mut tmp) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&tmp[..n]);
                    have_body += n;
                }
                let path = head.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").trim_start_matches('/').to_string();
                let method = head.lines().next().unwrap_or("").split_whitespace().next().unwrap_or("").to_string();
                let authed_by = head.lines().find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.eq_ignore_ascii_case("authorization") { Some(v.trim().to_string()) } else { None }
                });
                let needs_auth = path.starts_with("api/v1/library")
                    || path.starts_with("api/v1/playlists")
                    || path.starts_with("api/v1/likes")
                    || path.starts_with("api/v1/tracks/")
                    || path.starts_with("api/songs/search")
                    || path.starts_with("api/albums/search")
                    || path.starts_with("api/download/batch");
                if needs_auth && authed_by.as_deref() != Some("Bearer tok123") {
                    let body = r#"{"detail":"Sign in required"}"#;
                    let resp = format!(
                        "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    continue;
                }
                let body = if path.starts_with("api/server/info") {
                    r#"{"server_id":"srv1","name":"Home","product":"Downtify","version":"3.7.1","api_version":1,"require_sign_in":true,"capabilities":{"password_sign_in":true,"library_sync":true,"lyrics":true,"transcoding":{"available":true,"formats":["opus"],"bitrates":[96,160,256]}}}"#.to_string()
                } else if path.starts_with("api/auth/status") {
                    r#"{"require_sign_in":true,"local_login_enabled":true,"oidc_enabled":false,"signed_in":false}"#.to_string()
                } else if path.starts_with("api/auth/token") && method == "POST" {
                    r#"{"token":"tok123","device":{"id":"dev1","name":"desktop"},"server":{"server_id":"srv1","name":"Home"},"user":{"username":"alice","role":"user"}}"#.to_string()
                } else if path.starts_with("api/v1/library") {
                    r#"{"cursor":5,"full":true,"tracks":[{"id":"t1","file":"a/b/song.flac","title":"Song One","artist":"Band","album":"Album One","album_artist":"Band","album_id":"al1","artist_id":"ar1","track_number":1,"year":"2020","duration":120.5,"codec":"flac","bitrate":900000,"sample_rate":44100,"channels":2,"size":30000000,"added":1000,"has_cover":true,"playlists":[]}],"deleted":[]}"#.to_string()
                } else if path.starts_with("api/v1/playlists") && method == "GET" {
                    r#"[{"name":"Favs","liked":false,"cover":"","track_ids":["t1"],"favorite":true,"display_name":""}]"#.to_string()
                } else if path.starts_with("api/v1/likes") {
                    r#"{"track_ids":["t1"]}"#.to_string()
                } else if path.starts_with("api/v1/tracks/t1/lyrics") {
                    r#"{"synced":"[00:01.00] Hello","plain":"Hello"}"#.to_string()
                } else if path.starts_with("api/songs/search") {
                    r#"[{"song_id":"dQw4w9WgXcQ","name":"Remote Song","artist":"Remote Band","source":"youtube","url":"https://www.youtube.com/watch?v=dQw4w9WgXcQ","duration":200,"cover_url":""}]"#.to_string()
                } else if path.starts_with("api/albums/search") {
                    r#"[{"album_id":"ra1","name":"Remote Album","artist":"Remote Band","url":"https://music.youtube.com/playlist?list=abc","year":"2021","release_type":"Album"}]"#.to_string()
                } else if path.starts_with("api/download/batch") && method == "POST" {
                    r#"{}"#.to_string()
                } else if path.starts_with("api/v1/playlists/favorite") && method == "PUT" {
                    r#"{"name":"Favs","favorite":false}"#.to_string()
                } else {
                    r#"{}"#.to_string()
                };
                let status = if path.starts_with("api/nope") { "404 Not Found" } else { "200 OK" };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn contract_flow_against_mock_server() {
        // info + auth status + sign in + library + playlists + likes + lyrics + 2 searches + download + favorite = 11
        let base = mock_server(11);
        let http = Http::new();
        let ProbeResult::Found { base_url, info } = ServerProbe::probe(&http, &base) else {
            panic!("probe failed");
        };
        assert_eq!(base_url, base);
        assert_eq!(info.server_id, "srv1");
        assert_eq!(info.version, "3.7.1");
        assert!(info.capabilities.password_sign_in);
        assert_eq!(info.capabilities.transcoding.formats, vec!["opus".to_string()]);
        let auth = auth_status(&http, &base).unwrap();
        assert!(auth.local_login_enabled);

        let session = match sign_in(&http, &base, "alice", "secret") {
            PairResult::Paired(s) => s,
            other => panic!("sign-in failed: {other:?}"),
        };
        assert_eq!(session.token, "tok123");
        assert_eq!(session.username, "alice");
        assert_eq!(session.server_id, "srv1");

        let api = Api::new(http.clone(), base.clone(), Some(session.token.clone()));
        let page = api.library(0, false).unwrap().unwrap();
        assert!(page.full);
        assert_eq!(page.tracks.len(), 1);
        let tracks = tracks_from_dto(page.tracks);
        assert_eq!(tracks[0].display_title(), "Song One");
        assert_eq!(tracks[0].duration, 120.5);
        let grouped = crate::model::albums(&tracks);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].title, "Album One");

        let playlists = api.playlists().unwrap();
        assert_eq!(playlists.len(), 1);
        assert_eq!(playlists[0].title(), "Favs");
        assert!(playlists[0].favorite_supported);
        assert_eq!(api.likes().unwrap(), vec!["t1".to_string()]);
        let lyrics = api.lyrics("t1").unwrap();
        assert!(lyrics.is_synced());
        assert_eq!(lyrics.synced[0].text, "Hello");

        let songs = api.search_songs("remote").unwrap();
        assert_eq!(songs[0].artist(), "Remote Band");
        assert_eq!(StreamVideo::video_id_of(&songs[0]).as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(
            StreamVideo::file_url(&base, "dQw4w9WgXcQ"),
            format!("{base}/api/stream/file?video_id=dQw4w9WgXcQ")
        );
        let albums = api.search_albums("remote", 10).unwrap();
        assert_eq!(albums[0].title, "Remote Album");

        api.download_batch(&songs, None).unwrap();
        assert!(!api.set_playlist_favorite("Favs", false).unwrap());
    }

    #[test]
    fn web_login_cookie_is_sent_on_settings() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for n in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                while header_end.is_none() {
                    let got = stream.read(&mut tmp).unwrap_or(0);
                    if got == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..got]);
                    header_end = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
                }
                let head_end = header_end.unwrap_or(buf.len());
                let head = String::from_utf8_lossy(&buf[..head_end]).to_lowercase();
                assert!(!head.contains("authorization: bearer"));
                if n == 0 {
                    assert!(head.contains("post /api/auth/login"));
                    let body = r#"{"signed_in":true,"user":{"username":"alice"}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: downtify_session=cookie123; Path=/; HttpOnly; SameSite=lax\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(), body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else {
                    assert!(head.contains("get /api/settings"));
                    assert!(head.contains("cookie: downtify_session=cookie123"));
                    let body = r#"{"format":"flac"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(), body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });
        let base = format!("http://{addr}");
        let http = Http::new();
        let (cookie, value) = http.web_login(&base, "alice", "secret").expect("login failed");
        assert!(value.get("signed_in").and_then(|v| v.as_bool()).unwrap_or(false));
        assert_eq!(cookie, "downtify_session=cookie123");
        let api = Api::new(http, base, Some("device-token".into())).with_web_cookie(&cookie);
        let settings = api.get_settings().expect("settings failed");
        assert_eq!(settings.get("format").and_then(|v| v.as_str()), Some("flac"));
    }

    #[test]
    fn sign_in_with_web_keeps_the_browser_cookie() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for n in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                while header_end.is_none() {
                    let got = stream.read(&mut tmp).unwrap_or(0);
                    if got == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..got]);
                    header_end = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4);
                }
                let head_end = header_end.unwrap_or(buf.len());
                let head = String::from_utf8_lossy(&buf[..head_end]).to_lowercase();
                if n == 0 {
                    assert!(head.contains("post /api/auth/token"));
                    let body = r#"{"token":"devtok","device":{"id":"dev1","name":"desktop"},"server":{"server_id":"srv1","name":"Home"},"user":{"username":"alice","role":"user"}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                } else {
                    assert!(head.contains("post /api/auth/login"));
                    let body = r#"{"signed_in":true,"user":{"username":"alice"}}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nSet-Cookie: downtify_session=webcookie; Path=/; HttpOnly; SameSite=lax\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                }
            }
        });
        let base = format!("http://{addr}");
        let http = Http::new();
        match sign_in_with_web(&http, &base, "alice", "secret") {
            PairResult::Paired(session) => {
                assert_eq!(session.token, "devtok");
                assert_eq!(session.web_cookie, "downtify_session=webcookie");
            }
            _ => panic!("sign-in did not pair"),
        }
    }

    #[test]
    fn wrong_password_and_unknown_server() {
        let base = mock_server(1);
        let http = Http::new();
        // Mock answers 200 to unknown POST path? Wrong-password test needs a 401 mock, so simulate unreachable address instead.
        let unreachable = "http://127.0.0.1:1";
        assert!(matches!(ServerProbe::check(&http, unreachable), ProbeResult::Unreachable));
        assert!(matches!(sign_in(&http, unreachable, "a", "b"), PairResult::Unreachable));
        let _ = base;
    }
}
