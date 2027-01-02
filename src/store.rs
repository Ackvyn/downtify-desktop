//! Persisted app state: session, settings, cached library and recent contexts.
//! Port of Android's SessionStore (SharedPreferences + Keystore), DataStore and Room library tables.

use crate::model::{
    AppFont, ChartArtist, LibraryPage, NormalizationLevel, PlaybackContext, PlaybackContextType, Playlist,
    RecentContext, RemoteAlbum, RemoteSong, ServerInfo, StreamQuality, Track,
};
use crate::network::Session;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Grey,
    Light,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "Follow system",
            ThemeMode::Dark => "Dark",
            ThemeMode::Grey => "Grey",
            ThemeMode::Light => "Light",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibrarySort {
    #[default]
    RecentlyAdded,
    Alphabetical,
    Artist,
    LocalOnly,
}

impl LibrarySort {
    pub fn label(self) -> &'static str {
        match self {
            LibrarySort::RecentlyAdded => "Recently added",
            LibrarySort::Alphabetical => "Alphabetical",
            LibrarySort::Artist => "Artist",
            LibrarySort::LocalOnly => "Local only",
        }
    }
    pub fn descending_by_default(self) -> bool {
        matches!(self, LibrarySort::RecentlyAdded | LibrarySort::LocalOnly)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub theme: ThemeMode,
    pub amoled: bool,
    pub font: AppFont,
    pub wifi_quality: String,
    pub mobile_quality: String,
    pub normalize_volume: bool,
    pub normalization_level: NormalizationLevel,
    pub library_sort: LibrarySort,
    pub library_sort_descending: bool,
    pub volume: f32,
    /// How many upcoming songs are downloaded in the background.
    #[serde(default = "default_preload_songs")]
    pub preload_songs: u32,
    /// Account preferences, kept in sync with the server when it allows it.
    #[serde(default = "default_true")]
    pub show_lyrics: bool,
    #[serde(default = "default_true")]
    pub play_videos: bool,
    /// Show the Up next column beside the lyrics on wide screens.
    #[serde(default = "default_true")]
    pub show_up_next: bool,
    /// Show the small Up next pill above the player on every page.
    #[serde(default = "default_true")]
    pub show_up_next_float: bool,
    /// Add suggested songs to the queue automatically when a playlist plays
    /// or the queue runs low.
    #[serde(default = "default_true")]
    pub auto_fill_queue: bool,
    #[serde(default = "default_true")]
    pub search_albums: bool,
    #[serde(default = "default_true")]
    pub show_public_playlists: bool,
    /// Local music folder. Empty means local downloads are off until set.
    #[serde(default)]
    pub local_music_folder: String,
    /// Local cache limit in megabytes for covers and stream audio.
    #[serde(default = "default_cache_limit_mb")]
    pub cache_limit_mb: u32,
    /// How many streamed YouTube songs stay in the stream cache.
    #[serde(default = "default_stream_cache_songs")]
    pub stream_cache_songs: u32,
    /// Check the server again on a schedule and retry while offline.
    #[serde(default = "default_true")]
    pub auto_sync: bool,
    /// Developer option: block server access and act as if the server is down.
    #[serde(default)]
    pub simulate_server_down: bool,
    /// Set once the old 512 MB default has been moved to the 4 GB default.
    #[serde(default)]
    pub cache_default_4gb: bool,
    /// Check GitHub Releases daily and tell the user about a newer version.
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// Unix time of the last successful update check.
    #[serde(default)]
    pub last_update_check: i64,
    /// Last release tag the user was told about, so the notice shows once.
    #[serde(default)]
    pub notified_update_tag: String,
    /// Local MCP server that lets an assistant inspect and control the app.
    #[serde(default)]
    pub mcp_server_enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub mcp_server_port: u16,
    /// Show the sidebar as icons only.
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// Accent colour as `#rrggbb`. Empty uses the default green.
    #[serde(default)]
    pub accent_color: String,
    /// Show the album column in song tables.
    #[serde(default = "default_true")]
    pub show_album_column: bool,
    /// Show the audio format column in song tables.
    #[serde(default = "default_true")]
    pub show_format_column: bool,
    /// Fetch an artist's bio, photo and banner when their page opens.
    #[serde(default = "default_true")]
    pub auto_fetch_artist_profile: bool,
    /// Graphic equalizer settings, saved with the other player settings.
    #[serde(default)]
    pub equalizer: crate::player::equalizer::EqualizerSettings,
}

fn default_cache_limit_mb() -> u32 {
    4096
}

fn default_true() -> bool {
    true
}

fn default_preload_songs() -> u32 {
    3
}

fn default_stream_cache_songs() -> u32 {
    100
}

fn default_mcp_port() -> u16 {
    8765
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeMode::System,
            amoled: false,
            font: AppFont::GoogleSansFlex,
            wifi_quality: StreamQuality::ORIGINAL.encode(),
            mobile_quality: StreamQuality::MOBILE_DEFAULT.encode(),
            normalize_volume: false,
            normalization_level: NormalizationLevel::Normal,
            library_sort: LibrarySort::RecentlyAdded,
            library_sort_descending: true,
            volume: 0.8,
            preload_songs: default_preload_songs(),
            show_lyrics: true,
            play_videos: true,
            show_up_next: true,
            show_up_next_float: true,
            auto_fill_queue: true,
            search_albums: true,
            show_public_playlists: true,
            local_music_folder: String::new(),
            cache_limit_mb: default_cache_limit_mb(),
            stream_cache_songs: default_stream_cache_songs(),
            auto_sync: true,
            simulate_server_down: false,
            cache_default_4gb: true,
            auto_check_updates: true,
            last_update_check: 0,
            notified_update_tag: String::new(),
            mcp_server_enabled: false,
            mcp_server_port: default_mcp_port(),
            sidebar_collapsed: false,
            accent_color: String::new(),
            show_album_column: true,
            show_format_column: true,
            auto_fetch_artist_profile: true,
            equalizer: crate::player::equalizer::EqualizerSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoredLibrary {
    pub server_id: String,
    pub cursor: i64,
    pub tracks: Vec<Track>,
}


/// Cached Discover finder results for one query.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CachedDiscoverSearch {
    #[serde(default)]
    pub songs: Vec<RemoteSong>,
    #[serde(default)]
    pub albums: Vec<RemoteAlbum>,
    #[serde(default)]
    pub artists: Vec<ChartArtist>,
    #[serde(default)]
    pub saved_at: i64,
}

/// Saved Discover page data, so the page shows at once and refreshes in the background.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CachedDiscover {
    #[serde(default)]
    pub suggested_artists: Vec<ChartArtist>,
    #[serde(default)]
    pub suggested_albums: Vec<RemoteAlbum>,
    #[serde(default)]
    pub partial: bool,
    #[serde(default)]
    pub saved_at: i64,
    #[serde(default)]
    pub searches: std::collections::HashMap<String, CachedDiscoverSearch>,
}

/// Everything saved between launches.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub session: Option<Session>,
    #[serde(default)]
    pub server_info: Option<ServerInfo>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub library: Option<StoredLibrary>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub likes: Vec<String>,
    #[serde(default)]
    pub recents: Vec<RecentContext>,
    /// Recent Search page queries, newest first (like the web app's local storage list).
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// Recent Discover finder queries, newest first.
    #[serde(default)]
    pub discover_searches: Vec<String>,
    /// Saved Discover suggestions and search results.
    #[serde(default)]
    pub discover_cache: Option<CachedDiscover>,
    #[serde(default)]
    pub lyrics_offsets: std::collections::HashMap<String, i64>,
    /// Local music files last found in the local music folder.
    #[serde(default)]
    pub local_tracks: Vec<crate::local::LocalTrack>,
    /// Local folder that `local_tracks` came from.
    #[serde(default)]
    pub local_folder: String,
    /// YouTube video ids found for library songs, by track id.
    #[serde(default)]
    pub youtube_links: std::collections::HashMap<String, String>,
    /// Library songs where a YouTube search was tried and found no match.
    #[serde(default)]
    pub youtube_misses: std::collections::HashSet<String>,
}

fn write_lock() -> &'static std::sync::Mutex<()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    &LOCK
}

fn next_save_seq() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_SEQ: AtomicU64 = AtomicU64::new(0);
    NEXT_SEQ.fetch_add(1, Ordering::SeqCst) + 1
}

fn done_save_seq() -> &'static std::sync::atomic::AtomicU64 {
    static DONE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    &DONE_SEQ
}

impl Store {
    pub fn path() -> PathBuf {
        let dir = directories::ProjectDirs::from("", "", "Downtify")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        dir.join("downtify-desktop.json")
    }

    pub fn load() -> Store {
        let path = Self::path();
        let mut store: Store = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !store.settings.cache_default_4gb {
            if store.settings.cache_limit_mb == 512 {
                store.settings.cache_limit_mb = default_cache_limit_mb();
            }
            store.settings.cache_default_4gb = true;
        }
        store
    }

    /// Writes the store on a worker thread, so the UI never waits for a large library file.
    pub fn save(&self) {
        use std::sync::atomic::Ordering;
        let snapshot = self.clone();
        let seq = next_save_seq();
        std::thread::spawn(move || {
            let _guard = write_lock().lock().unwrap_or_else(|e| e.into_inner());
            // Several saves can run at once. Never let an older snapshot
            // overwrite a newer one with its older cache or library data.
            if seq < done_save_seq().load(Ordering::SeqCst) {
                return;
            }
            snapshot.write_to_disk();
            done_save_seq().fetch_max(seq, Ordering::SeqCst);
        });
    }

    /// Writes the store now. Writes are serialised so the last snapshot wins.
    pub fn save_blocking(&self) {
        use std::sync::atomic::Ordering;
        let seq = next_save_seq();
        let _guard = write_lock().lock().unwrap_or_else(|e| e.into_inner());
        if seq < done_save_seq().load(Ordering::SeqCst) {
            return;
        }
        self.write_to_disk();
        done_save_seq().fetch_max(seq, Ordering::SeqCst);
    }

    fn write_to_disk(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
}

impl StoredLibrary {
    /// Apply one `/api/v1/library` page to the local library (port of the sync rules).
    pub fn apply(&mut self, page: LibraryPage) {
        if page.full {
            self.tracks = page.tracks.into_iter().map(|t| t.to_model()).collect();
        } else {
            for t in page.tracks {
                let model = t.to_model();
                match self.tracks.iter_mut().find(|x| x.id == model.id) {
                    Some(existing) => *existing = model,
                    None => self.tracks.push(model),
                }
            }
            self.tracks.retain(|t| !page.deleted.contains(&t.id));
        }
        self.cursor = page.cursor;
    }
}

/// Record a played context for Home's "Jump back in" (most recent first, deduplicated).
pub fn record_recent(recents: &mut Vec<RecentContext>, context: &PlaybackContext, cover_track_id: Option<String>, now: i64) {
    if context.kind == PlaybackContextType::Songs && context.ref_id.is_empty() {
        return;
    }
    let key = format!("{:?}:{}", context.kind, context.ref_id);
    recents.retain(|r| r.key() != key);
    recents.insert(
        0,
        RecentContext {
            kind: context.kind,
            ref_id: context.ref_id.clone(),
            title: context.title.clone(),
            cover_track_id,
            played_at: now,
        },
    );
    recents.truncate(12);
}
