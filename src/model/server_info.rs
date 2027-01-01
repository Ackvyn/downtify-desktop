use serde::{Deserialize, Serialize};

/// `GET /api/server/info`: who a server is and what it can do.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ServerInfo {
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub product: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub api_version: i32,
    #[serde(default)]
    pub require_sign_in: bool,
    #[serde(default)]
    pub capabilities: Capabilities,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Compatibility {
    Ok,
    NotDowntify,
    TooNew,
}

impl ServerInfo {
    pub const PRODUCT: &'static str = "Downtify";
    pub const SUPPORTED_API_VERSION: i32 = 1;

    pub fn compatibility(&self) -> Compatibility {
        if self.product != Self::PRODUCT {
            Compatibility::NotDowntify
        } else if self.api_version > Self::SUPPORTED_API_VERSION {
            Compatibility::TooNew
        } else {
            Compatibility::Ok
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Capabilities {
    #[serde(default)]
    pub transcoding: Transcoding,
    #[serde(default)]
    pub signed_urls: bool,
    #[serde(default)]
    pub pairing: bool,
    #[serde(default)]
    pub podcasts: bool,
    #[serde(default)]
    pub discover: bool,
    #[serde(default)]
    pub lyrics: bool,
    #[serde(default)]
    pub library_sync: bool,
    /// The app may sign in with a username and password.
    #[serde(default)]
    pub password_sign_in: bool,
    #[serde(default)]
    pub charts: bool,
    #[serde(default)]
    pub stats: bool,
    #[serde(default)]
    pub monitor: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Transcoding {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub bitrates: Vec<i32>,
}
