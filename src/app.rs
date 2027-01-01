//! Application state, background tasks and actions — the Rust port of the ViewModels,
//! repositories and `PlayerController` wiring from the Android app.

use crate::model::*;
use crate::network::{self, Api, AuthStatus, Http, PairResult, ProbeResult, ServerProbe, Session};
use crate::player::{AudioBackend, Player, QueueItem, TickEvent};
use crate::cache::CacheStats;
use crate::local::LocalTrack;
use crate::store::{record_recent, Store, StoredLibrary, ThemeMode};
use crate::theme;
use crate::update::{self, ReleaseInfo};
use eframe::egui::{self, ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use serde_json::Value;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Home,
    Search,
    Library,
    Settings,
    About,
    Album(String),
    Artist(String),
    Playlist(String),
    Liked,
    Queue,
    Lyrics,
    NowPlaying,
    Downloads,
    Charts,
    Similar,
    Discover,
    Stats,
    StatsYear(i32),
    Podcasts,
    PodcastShow(i64),
    /// A Deezer artist page. The key is a Deezer id or `name:<artist name>`.
    RemoteArtist(String),
    /// A Deezer album page. The key is a Deezer id, `url:<link>` or `search:<artist>\t<title>`.
    RemoteAlbum(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Desktop,
    Account,
    Server,
    Developer,
    Updates,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NowPlayingTab {
    Lyrics,
    Karaoke,
    Queue,
    Details,
}

impl NowPlayingTab {
    pub const ALL: [NowPlayingTab; 4] = [NowPlayingTab::Lyrics, NowPlayingTab::Karaoke, NowPlayingTab::Queue, NowPlayingTab::Details];
    pub fn label(self) -> &'static str {
        match self {
            NowPlayingTab::Lyrics => "Lyrics",
            NowPlayingTab::Karaoke => "Karaoke",
            NowPlayingTab::Queue => "Up next",
            NowPlayingTab::Details => "Details",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            NowPlayingTab::Lyrics => "lyrics",
            NowPlayingTab::Karaoke => "mic-vocal",
            NowPlayingTab::Queue => "queue_music",
            NowPlayingTab::Details => "info",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl LibraryTab {
    pub const ALL: [LibraryTab; 4] = [LibraryTab::Songs, LibraryTab::Albums, LibraryTab::Artists, LibraryTab::Playlists];
    pub fn label(self) -> &'static str {
        match self {
            LibraryTab::Songs => "Songs",
            LibraryTab::Albums => "Albums",
            LibraryTab::Artists => "Artists",
            LibraryTab::Playlists => "Playlists",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFilter {
    All,
    Songs,
    Albums,
    Artists,
    Playlists,
}

impl SearchFilter {
    pub const ALL: [SearchFilter; 5] =
        [SearchFilter::All, SearchFilter::Songs, SearchFilter::Albums, SearchFilter::Artists, SearchFilter::Playlists];
    pub fn label(self) -> &'static str {
        match self {
            SearchFilter::All => "All",
            SearchFilter::Songs => "Songs",
            SearchFilter::Albums => "Albums",
            SearchFilter::Artists => "Artists",
            SearchFilter::Playlists => "Playlists",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectStep {
    Address,
    SignIn,
    Pair,
}

pub struct ConnectState {
    pub step: ConnectStep,
    pub address: String,
    pub code: String,
    pub username: String,
    pub password: String,
    pub busy: bool,
    pub error: Option<String>,
    pub warning: bool,
    pub info: Option<ServerInfo>,
    pub base_url: String,
    pub oidc_enabled: bool,
    pub local_login_enabled: bool,
    pub oidc_busy: bool,
    pub retry_after: Option<u64>,
}

impl Default for ConnectState {
    fn default() -> Self {
        ConnectState {
            step: ConnectStep::Address,
            address: String::new(),
            code: String::new(),
            username: String::new(),
            password: String::new(),
            busy: false,
            error: None,
            warning: false,
            info: None,
            base_url: String::new(),
            oidc_enabled: false,
            local_login_enabled: true,
            oidc_busy: false,
            retry_after: None,
        }
    }
}

impl ConnectState {
    pub fn can_connect(&self) -> bool {
        !self.address.trim().is_empty() && !self.busy
    }
    pub fn can_sign_in(&self) -> bool {
        !self.username.trim().is_empty()
            && !self.password.is_empty()
            && !self.busy
            && !self.oidc_busy
            && self.retry_after.is_none()
    }
    pub fn can_pair(&self) -> bool {
        self.code.chars().filter(|c| c.is_alphanumeric()).count() >= 8 && !self.busy && self.retry_after.is_none()
    }
}

#[derive(Clone)]
pub struct ServerCatalog {
    pub songs: Vec<RemoteSong>,
    pub albums: Vec<RemoteAlbum>,
    pub artists: Vec<ChartArtist>,
}

/// In-memory state of the open remote artist page. Only one is kept; it is
/// dropped when another page opens and refreshed after ten minutes.
pub struct RemoteArtistView {
    pub key: String,
    pub loading: bool,
    pub error: Option<String>,
    pub data: Option<Arc<RemoteArtistPage>>,
    pub tab: usize,
    pub loaded_at: Option<Instant>,
}

pub struct RemoteAlbumView {
    pub key: String,
    pub loading: bool,
    pub error: Option<String>,
    pub data: Option<Arc<RemoteAlbumPage>>,
    pub loaded_at: Option<Instant>,
}

/// Update page state: latest check result, release history and open dialogs.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Available(ReleaseInfo),
    Downloading { release: ReleaseInfo, progress: f32 },
    Installed(ReleaseInfo),
    Error(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReleaseHistoryState {
    Idle,
    Loading,
    Loaded(Vec<ReleaseInfo>),
    Error(String),
}

pub struct UpdateState {
    pub status: UpdateStatus,
    pub history: ReleaseHistoryState,
    pub update_dialog: bool,
    pub history_dialog: bool,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            status: UpdateStatus::Idle,
            history: ReleaseHistoryState::Idle,
            update_dialog: false,
            history_dialog: false,
        }
    }
}

/// Stats page state: the selected period, the current answer and the cached copy.
pub struct StatsState {
    pub days: u32,
    pub data: Option<Value>,
    pub loading: bool,
    pub error: Option<String>,
    pub from_cache: bool,
    pub clearing: bool,
    pub confirm_clear: bool,
}

impl Default for StatsState {
    fn default() -> Self {
        StatsState {
            days: 30,
            data: None,
            loading: false,
            error: None,
            from_cache: false,
            clearing: false,
            confirm_clear: false,
        }
    }
}

/// Year recap ("Your year in music") state: cached answer, share image and art.
pub struct YearRecapState {
    pub year: Option<i32>,
    pub data: Option<Value>,
    pub loading: bool,
    pub error: Option<String>,
    pub from_cache: bool,
    pub share_open: bool,
    pub share_format: usize,
    pub share_png: Option<Vec<u8>>,
    pub share_tex: Option<TextureHandle>,
    pub share_key: Option<(i32, usize, bool)>,
    pub share_failed_key: Option<(i32, usize, bool)>,
    pub share_art: Option<Vec<u8>>,
    pub share_art_for: Option<(i32, String)>,
    pub share_art_loading: bool,
}

impl Default for YearRecapState {
    fn default() -> Self {
        YearRecapState {
            year: None,
            data: None,
            loading: false,
            error: None,
            from_cache: false,
            share_open: false,
            share_format: 0,
            share_png: None,
            share_tex: None,
            share_key: None,
            share_failed_key: None,
            share_art: None,
            share_art_for: None,
            share_art_loading: false,
        }
    }
}

/// Discover hub state: client-side finder search and suggestions from the library.
pub struct DiscoverState {
    pub input: String,
    pub active: String,
    pub filter: usize,
    pub loading: bool,
    pub error: Option<String>,
    pub songs: Vec<RemoteSong>,
    pub albums: Vec<RemoteAlbum>,
    pub artists: Vec<ChartArtist>,
    pub suggestions_loading: bool,
    pub suggestions_error: Option<String>,
    pub suggested_artists: Vec<ChartArtist>,
    pub suggested_albums: Vec<RemoteAlbum>,
    pub suggestions_partial: bool,
    pub suggestions_for: Option<u64>,
    pub suggestions_loaded_at: Option<Instant>,
    pub suggestions_generation: u64,
}

impl Default for DiscoverState {
    fn default() -> Self {
        DiscoverState {
            input: String::new(),
            active: String::new(),
            filter: 0,
            loading: false,
            error: None,
            songs: Vec::new(),
            albums: Vec::new(),
            artists: Vec::new(),
            suggestions_loading: false,
            suggestions_error: None,
            suggested_artists: Vec::new(),
            suggested_albums: Vec::new(),
            suggestions_partial: false,
            suggestions_for: None,
            suggestions_loaded_at: None,
            suggestions_generation: 0,
        }
    }
}

/// Podcasts page and show page state.
pub struct PodcastsState {
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub shows: Vec<Value>,
    pub query: String,
    pub searching: bool,
    pub search_error: Option<String>,
    pub results: Vec<Value>,
    pub resolved: Option<Value>,
    pub resolving: bool,
    pub resolve_error: Option<String>,
    pub retention: i64,
    pub interval: i64,
    pub subscribing: bool,
    pub detail_id: Option<i64>,
    pub show_detail: Option<Value>,
    pub episodes: Vec<Value>,
    pub detail_loading: bool,
    pub detail_error: Option<String>,
    pub episode_busy: HashSet<i64>,
    pub show_busy: bool,
    pub playing_episode: Option<i64>,
    pub confirm_episode: Option<i64>,
    pub confirm_unsubscribe: bool,
}

impl Default for PodcastsState {
    fn default() -> Self {
        PodcastsState {
            loaded: false,
            loading: false,
            error: None,
            shows: Vec::new(),
            query: String::new(),
            searching: false,
            search_error: None,
            results: Vec::new(),
            resolved: None,
            resolving: false,
            resolve_error: None,
            retention: 0,
            interval: 360,
            subscribing: false,
            detail_id: None,
            show_detail: None,
            episodes: Vec::new(),
            detail_loading: false,
            detail_error: None,
            episode_busy: HashSet::new(),
            show_busy: false,
            playing_episode: None,
            confirm_episode: None,
            confirm_unsubscribe: false,
        }
    }
}

pub struct SearchState {
    pub query: String,
    pub filter: SearchFilter,
    pub server_query: String,
    pub server_pending: bool,
    pub server_generation: u64,
    pub server_result: Option<Result<Arc<ServerCatalog>, String>>,
    pub link_result: Option<Result<ResolvedLink, String>>,
    pub is_link: bool,
    pub loading: bool,
}

/// Local library matches for the current search box text, cached so the list
/// is not filtered and cloned again on every painted frame.
/// Normalized text for every local song, album, artist and playlist, rebuilt
/// only when the library changes. Searching then scans plain strings.
pub struct SearchIndex {
    pub songs: Vec<(usize, String)>,
    pub albums: Vec<(usize, String)>,
    pub artists: Vec<(usize, String)>,
    pub playlists: Vec<(usize, String)>,
}

/// Normalized keys of the local library, used to mark remote rows that are
/// already in the library. Rebuilt only when the library changes.
#[derive(Clone, Default)]
pub struct LibraryKeys {
    songs: HashMap<String, Vec<String>>,
    albums: HashMap<String, Vec<String>>,
    artists: HashSet<String>,
}

impl LibraryKeys {
    /// Normalized artist names, split on the separators the library and the
    /// remote services use (`;`, `,`, `·`, `&`, `feat.`).
    pub fn split_artists(text: &str) -> Vec<String> {
        let mut parts = Vec::new();
        for chunk in text.split(|c: char| c == ';' || c == ',' || c == '·' || c == '&' || c == '|') {
            let lower = chunk.to_lowercase();
            let mut cut = chunk;
            for marker in [" feat. ", " ft. ", " featuring "] {
                if let Some(i) = lower.find(marker) {
                    cut = &chunk[..i];
                    let rest = &chunk[i + marker.len()..];
                    let r = TextSearch::normalize(rest);
                    if !r.is_empty() && !parts.contains(&r) {
                        parts.push(r);
                    }
                    break;
                }
            }
            let n = TextSearch::normalize(cut);
            if !n.is_empty() && !parts.contains(&n) {
                parts.push(n);
            }
        }
        parts
    }

    fn artist_names_match(stored: &[String], remote: &[String]) -> bool {
        remote.iter().any(|r| stored.iter().any(|l| l == r))
    }

    /// True when the song is already in the library.
    pub fn has_song(&self, song: &RemoteSong) -> bool {
        let title = TextSearch::normalize(&song.title);
        let mut remote = vec![TextSearch::normalize(&song.artist())];
        for a in &song.artists {
            for part in Self::split_artists(a) {
                if !part.is_empty() && !remote.contains(&part) {
                    remote.push(part);
                }
            }
        }
        self.songs
            .get(&title)
            .map(|stored| Self::artist_names_match(stored, &remote))
            .unwrap_or(false)
    }

    /// True when the artist name is already in the library.
    pub fn has_artist(&self, name: &str) -> bool {
        let parts = Self::split_artists(name);
        parts.iter().any(|p| self.artists.contains(p))
    }

    /// True when the library has at least one song with this album title.
    pub fn has_album_title(&self, title: &str) -> bool {
        self.albums.contains_key(&TextSearch::normalize(title))
    }

    /// True when the library has this album with the same artist.
    pub fn has_album(&self, title: &str, artist: &str) -> bool {
        let key = TextSearch::normalize(title);
        let mut remote = vec![TextSearch::normalize(artist)];
        for part in Self::split_artists(artist) {
            if !part.is_empty() && !remote.contains(&part) {
                remote.push(part);
            }
        }
        self.albums
            .get(&key)
            .map(|stored| Self::artist_names_match(stored, &remote))
            .unwrap_or(false)
    }
}

pub struct LocalSearchResults {
    pub songs: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
}

impl Default for SearchState {
    fn default() -> Self {
        SearchState {
            query: String::new(),
            filter: SearchFilter::All,
            server_query: String::new(),
            server_pending: false,
            server_generation: 0,
            server_result: None,
            link_result: None,
            is_link: false,
            loading: false,
        }
    }
}

pub enum CoverState {
    Loading,
    Ready(TextureHandle),
    Failed,
}

pub enum Msg {
    AccountLoaded(Result<Value, String>),
    AccountStorage(Result<Value, String>),
    AccountAction { what: &'static str, result: Result<Value, String> },
    WebLogin(Result<String, String>),
    ServerSettingsLoaded(Result<Value, String>),
    ServerSettingsSaved(Result<Value, String>),
    ServerNameSaved(Result<Value, String>),
    UsersLoaded(Result<Value, String>),
    ShareUsernames { name: String, result: Result<(bool, Vec<String>), String> },
    ShareSaved { name: String, visibility: String, result: Result<Vec<Playlist>, String> },
    PlaylistChanged { ok: String, what: &'static str, result: Result<Vec<Playlist>, String> },
    RenameSaved { result: Result<Vec<Playlist>, String> },
    PlaylistLocalDone { id: u64, title: String, result: Result<(Vec<LocalTrack>, String), String> },
    LocalOrganized(Result<String, String>),
    ConnectProbe(Result<ConnectProbe, ProbErr>),
    Paired { signing_in: bool, result: PairResult },
    OidcDone(Result<PairResult, String>),
    PairLinkDone(Result<PairResult, ProbErr>),
    ConnectError(String),
    Synced {
        library: Option<StoredLibrary>,
        albums: Vec<Album>,
        artists: Vec<Artist>,
        playlists: Vec<Playlist>,
        likes: Vec<String>,
        server_info: Option<ServerInfo>,
        error: Option<String>,
    },
    LikesUpdated(Vec<String>),
    ServerSearch { query: String, generation: u64, result: Result<Arc<ServerCatalog>, String> },
    LinkResolved { url: String, generation: u64, result: Result<ResolvedLink, String> },
    Lyrics { track_id: String, lyrics: Lyrics },
    Cover { key: String, result: Result<(Vec<u8>, u32, u32), ()> },
    CoverUpgraded { track_id: String, url: String },
    DownloadQueued(Result<(), String>),
    ServerQueue(Result<Vec<ServerJob>, String>),
    ServerTracksQueued { keys: Vec<String>, title: String, result: Result<usize, String> },
    Chart(Result<ChartPage, String>),
    Similar { artist: String, title: String, result: Result<Vec<RemoteSong>, String> },
    RemoteArtist { key: String, result: Result<RemoteArtistPage, String> },
    RemoteAlbum { key: String, result: Result<RemoteAlbumPage, String> },
    AlbumChecked { key: String, complete: bool },
    QueueAction(Result<String, String>),
    StreamReady { track_id: String, video_id: String, candidate: Option<crate::player::remote::YoutubeCandidate> },
    StreamFailed { track_id: String, error: String },
    YoutubePlaylist { name: String, url: String, result: Result<crate::player::remote::YoutubePlaylist, String> },
    LocalScanned { folder: String, result: Result<Vec<LocalTrack>, String> },
    LocalJobStarted(u64),
    LocalJobProgress { id: u64, done: usize, total: usize, current: String, track_id: String },
    LocalJobDone { id: u64, result: Result<LocalTrack, String> },
    CacheStats(Result<CacheStats, String>),
    CacheCleared(Result<String, String>),
    Username(String),
    ServerInfo(ServerInfo),
    Stats { days: u32, result: Result<Value, String> },
    StatsYear { year: i32, result: Result<Value, String> },
    RecapArt { year: i32, file: String, result: Option<Vec<u8>> },
    StatsCleared(Result<(), String>),
    DiscoverSearch { query: String, result: Result<(Vec<RemoteSong>, Vec<RemoteAlbum>, Vec<ChartArtist>), String> },
    DiscoverSuggestions { generation: u64, result: Result<(Vec<ChartArtist>, Vec<RemoteAlbum>, bool), String> },
    Podcasts(Result<Vec<Value>, String>),
    PodcastSearch(Result<Vec<Value>, String>),
    PodcastResolve(Result<Value, String>),
    PodcastSubscribed(Result<Value, String>),
    PodcastShow { id: i64, result: Result<Value, String> },
    PodcastEpisodeAction { show_id: i64, id: i64, what: &'static str, result: Result<Value, String> },
    PodcastShowUpdated { id: i64, result: Result<Value, String> },
    PodcastUnsubscribed { id: i64, result: Result<(), String> },
    UpdateCheck { manual: bool, result: Result<Option<ReleaseInfo>, String> },
    UpdateHistory(Result<Vec<ReleaseInfo>, String>),
    UpdateProgress(f32),
    UpdateDownloaded(Result<ReleaseInfo, String>),
    Logout,
}

pub struct ConnectProbe {
    pub base_url: String,
    pub info: ServerInfo,
    pub auth: AuthStatus,
}

#[derive(Debug)]
pub enum ProbErr {
    InvalidAddress,
    Unreachable,
    NotDowntify,
    TooNew(String),
}

impl ProbErr {
    pub fn message(&self) -> String {
        match self {
            ProbErr::InvalidAddress => "Enter a server address, like 192.168.1.20:8000".into(),
            ProbErr::Unreachable => "The server didn't answer. Check the address and the network.".into(),
            ProbErr::NotDowntify => "That address is not a Downtify server.".into(),
            ProbErr::TooNew(v) => format!("This server runs Downtify {v}, newer than this app understands. Update the app."),
        }
    }
}

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Lists derived from the library and likes. Rebuilt only when the data or the sort changes,
/// never on every frame.
#[derive(Default)]
pub struct Derived {
    pub version: u64,
    pub sort: Option<(crate::store::LibrarySort, bool)>,
    pub sorted_tracks: Vec<Track>,
    pub sorted_albums: Vec<Album>,
    pub sorted_artists: Vec<Artist>,
    pub newest_albums: Vec<Album>,
    pub liked_tracks: Vec<Track>,
}

#[derive(Default)]
pub struct AccountState {
    pub loaded: bool,
    pub loading: bool,
    pub role: String,
    pub user_id: Option<i64>,
    pub default_password: bool,
    pub min_password_length: usize,
    pub preferences: Value,
    pub storage: Option<Value>,
    pub storage_loading: bool,
    pub devices: Value,
    pub devices_requested: bool,
    pub devices_error: Option<String>,
    pub error: Option<String>,
    pub busy: bool,
    pub message: Option<(String, bool)>,
    /// False when the server admin turned playlist sharing off.
    pub playlist_sharing: bool,
}

/// The Share dialog on a playlist page.
pub struct ShareDialogState {
    pub name: String,
    pub title: String,
    pub visibility: String,
    pub shared_with: Vec<String>,
    pub editors: Vec<String>,
    pub usernames: Vec<String>,
    pub loading: bool,
    pub saving: bool,
    pub manual: bool,
    pub error: Option<String>,
}

/// The Rename dialog on a playlist page.
pub struct RenameDialogState {
    pub name: String,
    pub title: String,
    pub value: String,
    pub saving: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalJobStatus {
    Queued,
    Downloading,
    Done,
    Error,
}

#[derive(Clone, Debug)]
pub struct LocalJob {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub status: LocalJobStatus,
    pub message: String,
    /// Library track this job downloads, when there is one.
    pub track_id: String,
    /// Playlist name when this job downloads a whole playlist.
    pub playlist: Option<String>,
    /// Completed and total songs for playlist jobs.
    pub progress: Option<(usize, usize)>,
    /// Song in progress, shown in the queue.
    pub current: String,
}

/// Local download state of a playlist on its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistLocalState {
    NotDownloaded,
    Downloading,
    Downloaded,
    NeedsUpdate { missing: usize },
}

/// Fresh songs and cover of a playlist that is linked to a YouTube playlist.
pub struct LinkedPlaylistState {
    pub url: String,
    pub loading: bool,
    pub loaded_at: Option<Instant>,
    pub error: Option<String>,
    pub error_at: Option<Instant>,
    pub cover_url: String,
    pub entries: Vec<crate::player::remote::YoutubePlaylistEntry>,
}

#[derive(Default)]
pub struct ServerSettingsState {
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub data: Value,
    pub draft: Value,
    pub save_busy: bool,
    pub message: Option<(String, bool)>,
    pub users: Value,
    pub users_loading: bool,
    pub users_error: Option<String>,
    pub name_busy: bool,
    pub server_name: String,
    pub login_busy: bool,
    pub login_error: Option<String>,
}

pub struct App {
    pub store: Store,
    pub http: Http,
    pub session: Option<Session>,
    pub server_info: Option<ServerInfo>,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub playlists: Vec<Playlist>,
    pub likes: Vec<String>,
    pub player: Player,
    pub audio: AudioBackend,
    pub route: Route,
    pub stack: Vec<Route>,
    pub connect: ConnectState,
    pub search: SearchState,
    pub library_tab: LibraryTab,
    pub covers: HashMap<String, CoverState>,
    pub liked_cover_tex: Option<TextureHandle>,
    pub toast: Option<(String, Instant)>,
    pub syncing: bool,
    pub syncing_initial: bool,
    pub lyrics: Option<(String, Lyrics)>,
    pub lyrics_loading: bool,
    pub queue_jobs: Vec<ServerJob>,
    pub last_frame: Instant,
    pub last_audio_token: u64,
    pub applied_theme: Option<(bool, bool, crate::model::AppFont)>,
    pub tx: Sender<Msg>,
    pub rx: Receiver<Msg>,
    pub last_server_search_input: Instant,
    pub last_synced_at: Option<Instant>,
    pub last_sync_attempt: Instant,
    pub remote_resolving: Vec<String>,
    pub youtube_pending_play: HashMap<String, PlaybackContext>,
    pub app_ctx: Option<Context>,
    pub track_index: HashMap<String, usize>,
    pub derived: Derived,
    pub data_version: u64,
    pub playlist_view: Option<(String, u64, Vec<Track>)>,
    pub logo: Option<TextureHandle>,
    pub now_playing_tab: NowPlayingTab,
    pub lyrics_adjust: bool,
    pub focus_search: bool,
    pub queue_loading: bool,
    pub queue_loaded: bool,
    pub last_queue_poll: Option<Instant>,
    pub chart: Option<ChartPage>,
    pub chart_loading: bool,
    pub chart_error: Option<String>,
    pub chart_tab: usize,
    pub stats: StatsState,
    pub recap: YearRecapState,
    pub update: UpdateState,
    pub discover: DiscoverState,
    pub podcasts: PodcastsState,
    pub podcast_play_started_ms: i64,
    pub similar_artist: String,
    pub similar_title: String,
    pub similar_result: Option<Vec<RemoteSong>>,
    pub similar_loading: bool,
    pub similar_error: Option<String>,
    pub similar_for: String,
    /// Track id whose audio was last started, so a remote song can start at 0
    /// on its first start and seek on later starts.
    pub audio_started_item: Option<String>,
    pub search_cache: Option<(String, SearchFilter, u64, Arc<LocalSearchResults>)>,
    pub search_index: Option<(u64, SearchIndex)>,
    pub settings_section: SettingsSection,
    pub account: AccountState,
    pub server_settings: ServerSettingsState,
    pub remote_artist: Option<RemoteArtistView>,
    pub remote_album: Option<RemoteAlbumView>,
    pub library_keys: Option<(u64, LibraryKeys)>,
    pub album_checks: HashMap<String, bool>,
    pub album_checks_pending: HashSet<String>,
    pub local_tracks: Vec<LocalTrack>,
    pub local_scanning: bool,
    pub local_scan_error: Option<String>,
    pub local_organizing: bool,
    pub local_organize_message: Option<(String, bool)>,
    pub local_jobs: Vec<LocalJob>,
    pub next_local_job: u64,
    /// Remote playlist tracks whose server download request is in flight.
    pub server_track_pending: HashSet<String>,
    /// Remote playlist tracks already queued for download on the server.
    pub server_track_queued: HashSet<String>,
    pub server_offline: bool,
    pub cache_stats: Option<CacheStats>,
    pub cache_busy: bool,
    pub cache_message: Option<String>,
    pub youtube_links: HashMap<String, String>,
    pub youtube_misses: HashSet<String>,
    pub cover_upgrades: HashSet<String>,
    pub linked_playlists: HashMap<String, LinkedPlaylistState>,
    pub share_dialog: Option<ShareDialogState>,
    pub rename_dialog: Option<RenameDialogState>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        let store = Store::load();
        let session = store.session.clone();
        let server_info = store.server_info.clone();
        let tracks = store.library.as_ref().map(|l| l.tracks.clone()).unwrap_or_default();
        let albums = albums(&tracks);
        let artists = artists(&tracks);
        let (tx, rx) = channel();
        let mut player = Player::default();
        player.volume = store.settings.volume;
        let syncing_initial = session.is_some();
        let track_index: HashMap<String, usize> = tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        let mut app = App {
            http: Http::new(),
            session,
            server_info,
            tracks,
            albums,
            artists,
            playlists: store.playlists.clone(),
            likes: store.likes.clone(),
            player,
            audio: AudioBackend::new(),
            route: Route::Home,
            stack: vec![Route::Home],
            connect: ConnectState::default(),
            search: SearchState::default(),
            library_tab: LibraryTab::Songs,
            covers: HashMap::new(),
            liked_cover_tex: None,
            toast: None,
            syncing: false,
            syncing_initial,
            lyrics: None,
            lyrics_loading: false,
            queue_jobs: vec![],
            last_frame: Instant::now(),
            last_audio_token: 0,
            applied_theme: None,
            tx,
            rx,
            last_server_search_input: Instant::now(),
            last_synced_at: None,
            last_sync_attempt: Instant::now(),
            remote_resolving: vec![],
            youtube_pending_play: HashMap::new(),
            app_ctx: None,
            track_index,
            derived: Derived::default(),
            data_version: 1,
            playlist_view: None,
            logo: None,
            now_playing_tab: NowPlayingTab::Lyrics,
            lyrics_adjust: false,
            focus_search: false,
            queue_loading: false,
            queue_loaded: false,
            last_queue_poll: None,
            chart: None,
            chart_loading: false,
            chart_error: None,
            chart_tab: 0,
            stats: StatsState::default(),
            recap: YearRecapState::default(),
            update: UpdateState::default(),
            discover: DiscoverState::default(),
            podcasts: PodcastsState::default(),
            podcast_play_started_ms: 0,
            similar_artist: String::new(),
            similar_title: String::new(),
            similar_result: None,
            similar_loading: false,
            similar_error: None,
            similar_for: String::new(),
            audio_started_item: None,
            search_cache: None,
            search_index: None,
            settings_section: SettingsSection::General,
            account: AccountState { playlist_sharing: true, ..Default::default() },
            server_settings: ServerSettingsState::default(),
            remote_artist: None,
            remote_album: None,
            library_keys: None,
            album_checks: HashMap::new(),
            album_checks_pending: HashSet::new(),
            local_tracks: store.local_tracks.clone(),
            local_scanning: false,
            local_scan_error: None,
            local_organizing: false,
            local_organize_message: None,
            local_jobs: Vec::new(),
            next_local_job: 1,
            server_track_pending: HashSet::new(),
            server_track_queued: HashSet::new(),
            server_offline: store.settings.simulate_server_down,
            cache_stats: None,
            cache_busy: false,
            cache_message: None,
            youtube_links: store.youtube_links.clone(),
            youtube_misses: store.youtube_misses.clone(),
            cover_upgrades: HashSet::new(),
            linked_playlists: HashMap::new(),
            share_dialog: None,
            rename_dialog: None,
            store,
        };
        app.app_ctx = Some(cc.egui_ctx.clone());
        app.apply_local_tracks();
        app.rebuild_derived();
        // Material Symbols icons and Roboto from the Material 3 theme crate.
        egui_material3::fonts::install(&cc.egui_ctx);
        // The Downtify logo, rasterised from the Android app's ic_downtify_logo.xml.
        if let Ok(img) = image::load_from_memory(include_bytes!("../assets/logo.png")) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
            app.logo = Some(cc.egui_ctx.load_texture("downtify-logo", image, TextureOptions::LINEAR));
        }
        app.apply_theme_if_needed(&cc.egui_ctx);
        if app.session.is_some() {
            app.refresh_cache_stats(&cc.egui_ctx);
            if !app.store.settings.local_music_folder.trim().is_empty() {
                app.scan_local(&cc.egui_ctx);
            }
            if app.store.settings.simulate_server_down {
                app.server_offline = true;
            } else {
                app.start_sync(&cc.egui_ctx, false);
                app.refresh_queue(&cc.egui_ctx, false);
                app.refresh_username(&cc.egui_ctx);
                app.load_chart(&cc.egui_ctx);
                app.load_stats(&cc.egui_ctx, app.stats.days, false);
                if app.server_info.is_none() {
                    app.refresh_server_info(&cc.egui_ctx);
                }
            }
        }
        app.refresh_linked_playlists();
        app.maybe_check_updates(&cc.egui_ctx);
        app
    }

    // ---------- navigation ----------

    pub fn go_top(&mut self, route: Route) {
        self.stack = vec![route.clone()];
        self.route = route;
    }

    pub fn push(&mut self, route: Route) {
        // Now Playing is one page with tabs, like the web app's overlay.
        if matches!(route, Route::NowPlaying | Route::Queue | Route::Lyrics) {
            match route {
                Route::Queue => self.now_playing_tab = NowPlayingTab::Queue,
                Route::Lyrics => self.now_playing_tab = NowPlayingTab::Lyrics,
                _ => {}
            }
            if self.route != Route::NowPlaying {
                self.stack.push(Route::NowPlaying);
                self.route = Route::NowPlaying;
            }
            return;
        }
        self.stack.push(route.clone());
        self.route = route;
    }

    pub fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
            self.route = self.stack.last().cloned().unwrap_or(Route::Home);
        }
    }

    pub fn can_go_back(&self) -> bool {
        self.stack.len() > 1
    }

    // ---------- theme ----------

    pub fn is_dark(&self, ctx: &Context) -> bool {
        match self.store.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true),
        }
    }

    pub fn apply_theme_if_needed(&mut self, ctx: &Context) {
        let dark = match self.store.settings.theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => {
                // Follow the OS preference: egui's dark_mode from the system theme.
                ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true)
            }
        };
        let amoled = self.store.settings.amoled && dark;
        let font = self.store.settings.font;
        if self.applied_theme != Some((dark, amoled, font)) {
            theme::apply(ctx, dark, amoled, font);
            self.applied_theme = Some((dark, amoled, font));
        }
    }

    pub fn save(&mut self) {
        self.store.session = self.session.clone();
        self.store.server_info = self.server_info.clone();
        self.store.playlists = self.playlists.clone();
        self.store.likes = self.likes.clone();
        self.store.local_tracks = self.local_tracks.clone();
        self.store.youtube_links = self.youtube_links.clone();
        self.store.youtube_misses = self.youtube_misses.clone();
        self.store.settings.volume = self.player.volume;
        self.store.save();
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    // ---------- updates from GitHub Releases ----------

    pub fn maybe_check_updates(&mut self, ctx: &Context) {
        if !self.store.settings.auto_check_updates {
            return;
        }
        let now = now_unix();
        let last = self.store.settings.last_update_check;
        if last > 0 && now.saturating_sub(last) < 24 * 60 * 60 {
            return;
        }
        self.check_updates(ctx, false);
    }

    pub fn check_updates(&mut self, ctx: &Context, manual: bool) {
        if matches!(self.update.status, UpdateStatus::Checking | UpdateStatus::Downloading { .. }) {
            return;
        }
        self.update.status = UpdateStatus::Checking;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = update::fetch_available_release(update::CURRENT_VERSION);
            let _ = tx.send(Msg::UpdateCheck { manual, result });
            ctx.request_repaint();
        });
    }

    pub fn load_update_history(&mut self, ctx: &Context) {
        if self.update.history == ReleaseHistoryState::Loading {
            return;
        }
        self.update.history = ReleaseHistoryState::Loading;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = update::fetch_releases();
            let _ = tx.send(Msg::UpdateHistory(result));
            ctx.request_repaint();
        });
    }

    pub fn start_update_download(&mut self, ctx: &Context) {
        let release = match &self.update.status {
            UpdateStatus::Available(release) => release.clone(),
            _ => return,
        };
        let Some(target) = update::running_appimage() else {
            self.toast("Auto-update works only in the Linux AppImage build. Open the release page instead.");
            self.update.update_dialog = false;
            return;
        };
        self.update.status = UpdateStatus::Downloading {
            release: release.clone(),
            progress: 0.0,
        };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = update::download_and_install_appimage(&release, &target, |progress| {
                let _ = tx.send(Msg::UpdateProgress(progress));
                ctx.request_repaint();
            });
            let _ = tx.send(Msg::UpdateDownloaded(result.map(|_| release)));
            ctx.request_repaint();
        });
    }

    pub fn restart_for_update(&mut self, ctx: &Context) {
        if let Some(path) = update::running_appimage() {
            match update::restart_appimage(&path) {
                Ok(()) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => self.toast(e),
            }
        } else {
            self.toast("Close and open Downtify again to use the new version.");
        }
    }

    // ---------- local music folder, offline state and cache ----------

    /// Matches local files with library songs and shows unmatched files as
    /// local-only rows in the library.
    pub fn apply_local_tracks(&mut self) {
        crate::local::rematch(&mut self.local_tracks, &self.tracks);
        self.tracks.retain(|t| !t.id.starts_with("local:"));
        let locals = self.local_tracks.clone();
        for track in self.tracks.iter_mut() {
            if track.id.starts_with("local:") || track.id.starts_with("remote:") {
                continue;
            }
            if let Some(local) = locals.iter().find(|l| l.matched_id == track.id) {
                if local.has_cover {
                    track.has_cover = true;
                }
                if track.isrc.trim().is_empty() && !local.isrc.trim().is_empty() {
                    track.isrc = local.isrc.clone();
                }
                if track.year.trim().is_empty() && !local.year.trim().is_empty() {
                    track.year = local.year.clone();
                }
                if track.genre.trim().is_empty() && !local.genre.trim().is_empty() {
                    track.genre = local.genre.clone();
                }
                if track.album_artist.trim().is_empty() && !local.album_artist.trim().is_empty() {
                    track.album_artist = local.album_artist.clone();
                }
                if track.track_number == 0 && local.track_number > 0 {
                    track.track_number = local.track_number;
                }
            }
        }
        let local_rows: Vec<Track> = self
            .local_tracks
            .iter()
            .filter(|l| l.matched_id.is_empty())
            .map(|l| l.to_track())
            .collect();
        self.tracks.extend(local_rows);
        self.albums = albums(&self.tracks);
        self.artists = artists(&self.tracks);
        self.track_index = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        self.store.local_tracks = self.local_tracks.clone();
        self.store.local_folder = self.store.settings.local_music_folder.clone();
    }

    pub fn local_for_track(&self, track_id: &str) -> Option<&LocalTrack> {
        self.local_tracks.iter().find(|l| !l.matched_id.is_empty() && l.matched_id == track_id)
    }

    pub fn local_path_for_track(&self, track_id: &str) -> Option<PathBuf> {
        if let Some(id) = track_id.strip_prefix("local:") {
            return self
                .local_tracks
                .iter()
                .find(|l| l.id == id)
                .map(|l| PathBuf::from(&l.path))
                .filter(|p| p.is_file());
        }
        if let Some(path) = self
            .local_for_track(track_id)
            .map(|l| PathBuf::from(&l.path))
            .filter(|p| p.is_file())
        {
            return Some(path);
        }
        // A YouTube-only playlist row has no server track id, so match the
        // local download by artist and title instead.
        if track_id.starts_with("remote:") {
            let track = self
                .playlist_view
                .as_ref()
                .and_then(|(_, _, tracks)| tracks.iter().find(|t| t.id == track_id))
                .or_else(|| self.tracks.iter().find(|t| t.id == track_id));
            if let Some(track) = track {
                if let Some(local) = crate::local::find_local_for_track(&self.local_tracks, track) {
                    let path = PathBuf::from(&local.path);
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
        None
    }

    pub fn has_local(&self, track: &Track) -> bool {
        self.local_path_for_track(&track.id).is_some()
    }

    pub fn is_local_only(track: &Track) -> bool {
        track.id.starts_with("local:")
    }

    /// True when a song has an external code that can look it up on YouTube
    /// directly: a YouTube id, ISRC or Spotify id from the server or a local file.
    pub fn track_has_media_code(&self, track: &Track) -> bool {
        if !track.isrc.trim().is_empty()
            || !track.youtube_id.trim().is_empty()
            || !track.spotify_id.trim().is_empty()
        {
            return true;
        }
        self.local_tracks
            .iter()
            .any(|l| l.matched_id == track.id && !l.isrc.trim().is_empty())
    }

    /// A library song needs the server unless a local file is present.
    /// Remote search songs use the local audio helper instead. Songs with an
    /// external code can be resolved and streamed from YouTube directly.
    pub fn track_available(&self, track: &Track) -> bool {
        if Self::is_local_only(track) {
            return self.has_local(track);
        }
        if self.has_local(track) || track.id.starts_with("remote:") {
            return true;
        }
        if self.youtube_links.contains_key(&track.id) {
            return true;
        }
        if self.server_offline && self.track_has_media_code(track) {
            return true;
        }
        !self.server_offline
    }

    /// True while a local YouTube search is running for this track.
    pub fn is_youtube_searching(&self, track_id: &str) -> bool {
        self.remote_resolving.iter().any(|id| id == track_id)
    }

    /// True after a search was tried and found no YouTube match.
    pub fn track_search_failed(&self, track_id: &str) -> bool {
        self.youtube_misses.contains(track_id)
    }

    /// A song with a known YouTube link, ISRC or local match can play offline.
    pub fn track_has_youtube_fallback(&self, track: &Track) -> bool {
        self.track_has_media_code(track) || self.youtube_links.contains_key(&track.id)
    }

    pub fn set_local_folder(&mut self, ctx: &Context, folder: String) {
        let folder = folder.trim().to_string();
        if self.store.settings.local_music_folder == folder {
            return;
        }
        self.store.settings.local_music_folder = folder.clone();
        self.local_scan_error = None;
        self.local_organize_message = None;
        if folder.is_empty() {
            self.local_tracks.clear();
            self.apply_local_tracks();
            self.data_version = self.data_version.wrapping_add(1);
            self.rebuild_derived();
            self.save();
            self.toast("Local music folder cleared. Local downloads are off.");
        } else {
            self.save();
            self.scan_local(ctx);
        }
    }

    /// Sets the detected default music folder, or reports that none exists.
    pub fn use_default_local_folder(&mut self, ctx: &Context) {
        match crate::local::default_music_folder() {
            Some(p) => self.set_local_folder(ctx, p.to_string_lossy().to_string()),
            None => self.toast("No default music folder was found. Set a folder by hand."),
        }
    }

    pub fn scan_local(&mut self, ctx: &Context) {
        let folder = self.store.settings.local_music_folder.trim().to_string();
        if folder.is_empty() {
            return;
        }
        if !std::path::Path::new(&folder).is_dir() {
            self.local_scan_error = Some("The local music folder does not exist.".into());
            self.toast("The local music folder does not exist. Check the path in Settings.");
            return;
        }
        if self.local_scanning {
            return;
        }
        self.local_scanning = true;
        self.local_scan_error = None;
        let tracks: Vec<Track> = self.tracks.iter().filter(|t| !t.id.starts_with("local:")).cloned().collect();
        let previous = self.local_tracks.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let folder_owned = folder.clone();
        std::thread::spawn(move || {
            let result = crate::local::scan_folder_with_previous(std::path::Path::new(&folder_owned), &tracks, &previous);
            let _ = tx.send(Msg::LocalScanned { folder: folder_owned, result });
            ctx.request_repaint();
        });
    }

    pub fn refresh_cache_stats(&mut self, ctx: &Context) {
        if self.cache_busy {
            return;
        }
        self.cache_busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::CacheStats(Ok(crate::cache::stats())));
            ctx.request_repaint();
        });
    }

    pub fn set_cache_limit(&mut self, ctx: &Context, limit_mb: u32) {
        let limit_mb = limit_mb.max(64);
        self.store.settings.cache_limit_mb = limit_mb;
        self.save();
        if self.cache_busy {
            return;
        }
        self.cache_busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let songs = self.store.settings.stream_cache_songs;
        std::thread::spawn(move || {
            let stats = crate::cache::enforce_limits(limit_mb, songs);
            let _ = tx.send(Msg::CacheStats(Ok(stats)));
            ctx.request_repaint();
        });
    }

    pub fn set_stream_cache_songs(&mut self, ctx: &Context, songs: u32) {
        let songs = songs.clamp(1, 2000);
        self.store.settings.stream_cache_songs = songs;
        self.save();
        if self.cache_busy {
            return;
        }
        self.cache_busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let limit = self.store.settings.cache_limit_mb;
        std::thread::spawn(move || {
            let stats = crate::cache::enforce_limits(limit, songs);
            let _ = tx.send(Msg::CacheStats(Ok(stats)));
            ctx.request_repaint();
        });
    }

    pub fn clear_cache(&mut self, ctx: &Context, covers: bool, stream: bool) {
        if self.cache_busy {
            return;
        }
        self.cache_busy = true;
        self.cache_message = None;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut freed = 0u64;
            if covers {
                freed += crate::cache::clear_covers();
            }
            if stream {
                freed += crate::cache::clear_stream();
            }
            let size = format_bytes(freed as i64);
            let msg = if covers && !stream {
                format!("Cleared cover cache ({size}).")
            } else if stream && !covers {
                format!("Cleared stream cache ({size}).")
            } else {
                format!("Cleared the local cache ({size}).")
            };
            let _ = tx.send(Msg::CacheCleared(Ok(msg)));
            let _ = tx.send(Msg::CacheStats(Ok(crate::cache::stats())));
            ctx.request_repaint();
        });
    }

    fn push_local_job(&mut self, title: String, artist: String) -> u64 {
        let id = self.next_local_job;
        self.next_local_job = self.next_local_job.wrapping_add(1);
        self.local_jobs.push(LocalJob {
            id,
            title,
            artist,
            status: LocalJobStatus::Queued,
            message: String::new(),
            track_id: String::new(),
            playlist: None,
            progress: None,
            current: String::new(),
        });
        id
    }

    pub fn local_job_active(job: &LocalJob) -> bool {
        matches!(job.status, LocalJobStatus::Queued | LocalJobStatus::Downloading)
    }

    /// True while a local download for this library track is in progress.
    pub fn is_local_downloading(&self, track_id: &str) -> bool {
        !track_id.is_empty()
            && self
                .local_jobs
                .iter()
                .any(|j| Self::local_job_active(j) && j.track_id == track_id)
    }

    /// Local state of a playlist on its page: downloaded, downloading, or
    /// missing songs that the playlist file does not have yet.
    pub fn playlist_local_state(&self, playlist: &Playlist, tracks: &[Track]) -> PlaylistLocalState {
        if self.local_jobs.iter().any(|j| {
            Self::local_job_active(j) && j.playlist.as_deref() == Some(playlist.name.as_str())
        }) {
            return PlaylistLocalState::Downloading;
        }
        if tracks.is_empty() || !self.local_folder_ready() {
            return PlaylistLocalState::NotDownloaded;
        }
        let folder = PathBuf::from(self.store.settings.local_music_folder.trim());
        let m3u = crate::local::playlist_m3u_file(&folder, &playlist.title());
        let m3u_exists = m3u.is_file();
        let m3u_current = m3u_exists && crate::local::m3u_entry_count(&m3u) == tracks.len();
        let missing = tracks
            .iter()
            .filter(|t| crate::local::find_local_for_track(&self.local_tracks, t).is_none())
            .count();
        if m3u_current && missing == 0 {
            PlaylistLocalState::Downloaded
        } else if m3u_exists || missing < tracks.len() {
            PlaylistLocalState::NeedsUpdate { missing }
        } else {
            PlaylistLocalState::NotDownloaded
        }
    }

    pub fn local_folder_ready(&self) -> bool {
        let folder = self.store.settings.local_music_folder.trim();
        !folder.is_empty() && std::path::Path::new(folder).is_dir()
    }

    /// Downloads a remote search song straight into the local music folder.
    /// This works when the Downtify server is not reachable.
    pub fn queue_local_download(&mut self, ctx: &Context, song: RemoteSong) {
        if !self.local_folder_ready() {
            self.toast("Set a local music folder in Settings > Desktop first.");
            return;
        }
        let title = song.title.clone();
        let artist = song.artist();
        let library_track_id = self
            .tracks
            .iter()
            .find(|t| crate::local::match_key(&t.display_artist(), &t.display_title()) == crate::local::match_key(&artist, &title))
            .map(|t| t.id.clone())
            .unwrap_or_default();
        if self.in_library_song(&song) {
            if !library_track_id.is_empty() && self.local_for_track(&library_track_id).is_some() {
                self.toast("This song is already in your local music folder.");
                return;
            }
        }
        let id = self.push_local_job(title.clone(), artist.clone());
        if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
            job.track_id = library_track_id;
        }
        let folder = PathBuf::from(self.store.settings.local_music_folder.trim());
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::LocalJobStarted(id));
            ctx.request_repaint();
            let result = (|| -> Result<LocalTrack, String> {
                let video = match StreamVideo::video_id_of(&song) {
                    Some(v) => v,
                    None => {
                        let query = format!("{} {}", song.artist(), song.title);
                        crate::player::remote::search_video(&query)?
                    }
                };
                let base = crate::local::file_base(&song.artist(), &song.title);
                let dir = crate::local::organized_dir(&folder, &song.artist(), "", &song.album);
                std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the artist folder: {e}"))?;
                let path = crate::player::remote::download_audio_to(&video, &dir, &base)?;
                let mut cover_url = song.cover_url.clone();
                if cover_url.trim().is_empty() && StreamVideo::is_video_id(&video) {
                    cover_url = format!("https://i.ytimg.com/vi/{video}/hqdefault.jpg");
                }
                if !cover_url.trim().is_empty() {
                    if let Ok(bytes) = http.get_bytes(&cover_url, None) {
                        crate::local::save_cover_sidecar(&path, &bytes);
                    }
                }
                Ok(crate::local::local_row_from_song(&path, &song, ""))
            })();
            let _ = tx.send(Msg::LocalJobDone { id, result });
            ctx.request_repaint();
        });
        self.toast(format!("Downloading {title} to this computer…"));
    }

    /// Downloads a library track into the local folder. It uses the server
    /// stream when it is reachable, and otherwise builds the file on this
    /// computer from YouTube with the library metadata and a cover image.
    pub fn queue_local_track_download(&mut self, ctx: &Context, track: Track) {
        if !self.local_folder_ready() {
            self.toast("Set a local music folder in Settings > Desktop first.");
            return;
        }
        if Self::is_local_only(&track) || self.has_local(&track) {
            self.toast("This song is already on this computer.");
            return;
        }
        if self.is_local_downloading(&track.id) {
            self.toast("This song is already downloading.");
            return;
        }
        let use_server = self.session.is_some() && !self.server_offline;
        let session = self.session.clone();
        let explicit = self.video_hint_for_track(&track);
        let queries = self.youtube_queries_for_track(&track);
        let quality = self.current_quality();
        let job_title = track.display_title();
        let id = self.push_local_job(job_title.clone(), track.display_artist());
        if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
            job.track_id = track.id.clone();
        }
        let folder = PathBuf::from(self.store.settings.local_music_folder.trim());
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::LocalJobStarted(id));
            ctx.request_repaint();
            let result = (|| -> Result<LocalTrack, String> {
                if use_server {
                    if let Some(session) = session.as_ref() {
                        if let Ok(row) = download_local_track_from_server(&http, session, &track, quality, &folder) {
                            return Ok(row);
                        }
                    }
                }
                download_local_track_on_demand(&http, &folder, &track, explicit, &queries)
            })();
            let _ = tx.send(Msg::LocalJobDone { id, result });
            ctx.request_repaint();
        });
        self.toast(format!("Downloading {job_title} to this computer…"));
    }

    /// Queues YouTube-only playlist tracks for download on the server.
    /// Returns how many songs were sent.
    pub fn queue_server_tracks(
        &mut self,
        ctx: &Context,
        playlist_title: Option<&str>,
        playlist_url: Option<String>,
        tracks: &[Track],
    ) -> usize {
        let Some(session) = self.session.clone() else {
            self.toast("Sign in to queue songs on the server.");
            return 0;
        };
        if self.server_offline {
            self.toast("The server is offline. Connect to queue songs on Downtify.");
            return 0;
        }
        let mut keys: Vec<String> = Vec::new();
        let mut rows: Vec<Value> = Vec::new();
        for (index, track) in tracks.iter().enumerate() {
            if !track.id.starts_with("remote:") {
                continue;
            }
            if self.server_track_pending.contains(&track.id) || self.server_track_queued.contains(&track.id) {
                continue;
            }
            if let Some(row) = server_song_row_for_track(track, index) {
                keys.push(track.id.clone());
                rows.push(row);
            }
        }
        if rows.is_empty() {
            return 0;
        }
        for key in &keys {
            self.server_track_pending.insert(key.clone());
        }
        let sent = rows.len();
        let title_owned = playlist_title.unwrap_or("").to_string();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone()))
                .with_web_cookie(&session.web_cookie);
            let name = if title_owned.is_empty() { None } else { Some(title_owned.as_str()) };
            let result = api
                .download_batch_raw(rows, playlist_url.as_deref(), name)
                .map_err(|e| e.message());
            let _ = tx.send(Msg::ServerTracksQueued { keys, title: title_owned, result });
            ctx.request_repaint();
        });
        sent
    }

    /// Queues one YouTube-only playlist track for download on the server.
    pub fn queue_track_on_server(&mut self, ctx: &Context, context: &PlaybackContext, track: &Track) {
        if !track.id.starts_with("remote:") {
            self.toast("This song is already on the server.");
            return;
        }
        if self.server_track_pending.contains(&track.id) {
            self.toast("This song is already being queued on the server.");
            return;
        }
        if self.server_track_queued.contains(&track.id) {
            self.toast("This song is already queued on the server.");
            return;
        }
        let (title, url) = if context.kind == PlaybackContextType::Playlist {
            self.playlists
                .iter()
                .find(|p| p.name == context.ref_id)
                .map(|p| {
                    (
                        p.title(),
                        p.youtube_url().or_else(|| {
                            let u = p.source_url.trim();
                            (!u.is_empty()).then(|| u.to_string())
                        }),
                    )
                })
                .unwrap_or((context.title.clone(), None))
        } else {
            (String::new(), None)
        };
        let started = self.queue_server_tracks(
            ctx,
            if title.is_empty() { None } else { Some(title.as_str()) },
            url,
            std::slice::from_ref(track),
        );
        if started > 0 {
            self.toast(format!("Queueing {} on the server…", track.display_title()));
        }
    }

    // ---------- connect / auth ----------

    pub fn connect_clicked(&mut self, ctx: &Context) {
        let input = self.connect.address.trim().to_string();
        self.connect.error = None;
        if input.is_empty() {
            return;
        }
        if let Some(payload) = PairingPayload::parse(&input) {
            self.connect.address = payload.base_url.clone();
            self.connect.code = payload.code.clone();
            self.connect.busy = true;
            let http = self.http.clone();
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = match ServerProbe::check(&http, &payload.base_url) {
                    ProbeResult::Found { info, .. } => {
                        if info.server_id != payload.server_id && !payload.server_id.is_empty() {
                            Err(ProbErr::NotDowntify)
                        } else {
                            Ok(network::pair(&http, &payload.base_url, &payload.code))
                        }
                    }
                    ProbeResult::TooNew(info) => Err(ProbErr::TooNew(info.version)),
                    ProbeResult::NotDowntify => Err(ProbErr::NotDowntify),
                    ProbeResult::InvalidAddress => Err(ProbErr::InvalidAddress),
                    ProbeResult::Unreachable => Err(ProbErr::Unreachable),
                };
                let _ = tx.send(Msg::PairLinkDone(result));
                ctx.request_repaint();
            });
            return;
        }
        let ok = crate::model::server_address::normalize(&input);
        self.connect.warning = ok.map(|u| is_cleartext_beyond_lan(&u)).unwrap_or(false);
        self.connect.busy = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match ServerProbe::probe(&http, &input) {
                ProbeResult::Found { base_url, info } => {
                    let auth = network::auth_status(&http, &base_url).unwrap_or_default();
                    Ok(ConnectProbe { base_url, info, auth })
                }
                ProbeResult::InvalidAddress => Err(ProbErr::InvalidAddress),
                ProbeResult::Unreachable => Err(ProbErr::Unreachable),
                ProbeResult::NotDowntify => Err(ProbErr::NotDowntify),
                ProbeResult::TooNew(info) => Err(ProbErr::TooNew(info.version)),
            };
            let _ = tx.send(Msg::ConnectProbe(result));
            ctx.request_repaint();
        });
    }

    pub fn sign_in_clicked(&mut self, ctx: &Context) {
        if !self.connect.can_sign_in() {
            return;
        }
        let base_url = self.connect.base_url.clone();
        let username = self.connect.username.clone();
        let password = std::mem::take(&mut self.connect.password);
        self.connect.busy = true;
        self.connect.error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = network::sign_in_with_web(&http, &base_url, &username, &password);
            let _ = tx.send(Msg::Paired { signing_in: true, result });
            ctx.request_repaint();
        });
    }

    /// Opens the server's OIDC sign-in in an in-app webview window. When the
    /// provider finishes, the window's session cookie is traded for a device
    /// token, so the app is fully signed in (including web-only settings).
    pub fn oidc_clicked(&mut self, ctx: &Context) {
        if self.connect.oidc_busy || self.connect.busy || self.connect.base_url.is_empty() {
            return;
        }
        self.connect.oidc_busy = true;
        self.connect.error = None;
        let base_url = self.connect.base_url.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<PairResult, String> {
                let cookie = crate::oidc::start_web_sign_in(&base_url)?;
                let code = network::pairing_code(&http, &base_url, &cookie).map_err(|e| e.message())?;
                let mut paired = network::pair(&http, &base_url, &code);
                if let PairResult::Paired(session) = &mut paired {
                    session.web_cookie = cookie;
                }
                Ok(paired)
            })();
            let _ = tx.send(Msg::OidcDone(result));
            ctx.request_repaint();
        });
    }

    pub fn pair_clicked(&mut self, ctx: &Context) {
        if !self.connect.can_pair() {
            return;
        }
        let base_url = self.connect.base_url.clone();
        let code = self.connect.code.clone();
        self.connect.busy = true;
        self.connect.error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = network::pair(&http, &base_url, &code);
            let _ = tx.send(Msg::Paired { signing_in: false, result });
            ctx.request_repaint();
        });
    }

    pub fn use_pairing_code(&mut self) {
        self.connect.step = ConnectStep::Pair;
        self.connect.code.clear();
        self.connect.error = None;
    }

    pub fn use_password(&mut self) {
        if let Some(info) = &self.connect.info {
            if info.capabilities.password_sign_in {
                self.connect.step = ConnectStep::SignIn;
                self.connect.error = None;
            }
        }
    }

    pub fn back_to_address(&mut self) {
        self.connect.step = ConnectStep::Address;
        self.connect.code.clear();
        self.connect.password.clear();
        self.connect.error = None;
    }

    pub fn sign_out(&mut self, ctx: &Context) {
        if let Some(session) = self.session.take() {
            if !session.web_cookie.trim().is_empty() {
                let http = self.http.clone();
                std::thread::spawn(move || {
                    let _ = http.web_logout(&session.base_url, &session.web_cookie);
                });
            }
            self.player.pause();
            self.audio.stop();
            self.store.session = None;
            self.store.save();
            self.server_settings = ServerSettingsState::default();
            self.account = AccountState::default();
            self.connect = ConnectState::default();
            self.toast("Signed out. The server still lists this device until you unpair it there.");
            self.route = Route::Home;
            self.stack = vec![Route::Home];
            ctx.request_repaint();
        }
    }

    // ---------- library sync ----------

    pub fn start_sync(&mut self, ctx: &Context, refresh: bool) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.store.settings.simulate_server_down {
            self.server_offline = true;
            self.syncing = false;
            return;
        }
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.last_sync_attempt = Instant::now();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let stored = self
            .store
            .library
            .clone()
            .filter(|l| l.server_id == session.server_id);
        std::thread::spawn(move || {
            // Read the server info with every sync so a renamed server shows
            // its new name as soon as the sync completes.
            let fresh_info = match ServerProbe::check(&http, &session.base_url) {
                ProbeResult::Found { info, .. } | ProbeResult::TooNew(info) => Some(info),
                _ => None,
            };
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let mut library = stored.unwrap_or(StoredLibrary { server_id: session.server_id.clone(), cursor: 0, tracks: vec![] });
            library.server_id = session.server_id.clone();
            let mut error: Option<String> = None;

            let mut since = if refresh { 0 } else { library.cursor };
            loop {
                let mut guard = 0;
                match api.library(since, refresh && guard == 0) {
                    Ok(Some(page)) => {
                        let cursor_before = library.cursor;
                        let had_changes = !page.tracks.is_empty() || !page.deleted.is_empty();
                        let page_cursor = page.cursor;
                        let full = page.full;
                        let page = LibraryPage {
                            cursor: page_cursor,
                            full,
                            tracks: page.tracks,
                            deleted: page.deleted,
                        };
                        library.apply(page);
                        guard += 1;
                        if !had_changes || page_cursor == cursor_before || full || guard > 500 {
                            break;
                        }
                        since = page_cursor;
                    }
                    Ok(None) => break,
                    Err(e) => {
                        error = Some(e.message());
                        break;
                    }
                }
            }
            // The mobile sync row leaves out tags such as ISRC. Read the web
            // library /tracks rows once and keep each song's code so it can be
            // found directly on YouTube while the server is offline.
            let extra_rows = api.library_track_rows();
            if !extra_rows.is_empty() {
                let mut codes: HashMap<String, (String, String, String)> = HashMap::new();
                for row in &extra_rows {
                    let file = row.get("file").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if file.is_empty() {
                        continue;
                    }
                    let isrc = row.get("isrc").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let spotify = row.get("spotify_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let youtube = row.get("youtube_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if !isrc.is_empty() || !spotify.is_empty() || !youtube.is_empty() {
                        codes.insert(file, (isrc, spotify, youtube));
                    }
                }
                for t in library.tracks.iter_mut() {
                    if let Some((isrc, spotify, youtube)) = codes.get(&t.file) {
                        if t.isrc.trim().is_empty() {
                            t.isrc = isrc.clone();
                        }
                        if t.spotify_id.trim().is_empty() {
                            t.spotify_id = spotify.clone();
                        }
                        if t.youtube_id.trim().is_empty() {
                            t.youtube_id = youtube.clone();
                        }
                    }
                }
            }
            let mut playlists = api.playlists().unwrap_or_default();
            let likes = api.likes().unwrap_or_default();
            // The monitor API knows the original link of watched playlists. Use
            // it to link downloaded playlists to their YouTube source when a
            // watch exists for the same playlist name.
            let norm_name = |s: &str| -> String {
                s.chars()
                    .filter(|c| c.is_alphanumeric())
                    .flat_map(|c| c.to_lowercase())
                    .collect()
            };
            let watches = api.monitor_playlists();
            for pl in playlists.iter_mut() {
                let names = [norm_name(&pl.name), norm_name(&pl.display_name), norm_name(&pl.title())];
                for w in &watches {
                    let kind = w.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                    if kind != "playlist" {
                        continue;
                    }
                    let url = w.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    let source = w.get("source").and_then(|v| v.as_str()).unwrap_or("");
                    let is_yt = source.contains("youtube") || url.contains("youtube.com") || url.contains("youtu.be");
                    if !is_yt {
                        continue;
                    }
                    let wname = w.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let wn = norm_name(wname);
                    if wn.is_empty() || !names.iter().any(|n| !n.is_empty() && *n == wn) {
                        continue;
                    }
                    pl.source_url = url.to_string();
                    pl.source = if source.is_empty() { "youtube_music".into() } else { source.to_string() };
                    pl.youtube_id = w
                        .get("spotify_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    break;
                }
            }
            // Grouping the library is CPU work: do it here, not on the UI thread.
            let albums_v = albums(&library.tracks);
            let artists_v = artists(&library.tracks);
            let _ = tx.send(Msg::Synced {
                library: Some(library),
                albums: albums_v,
                artists: artists_v,
                playlists,
                likes,
                server_info: fresh_info,
                error,
            });
            ctx.request_repaint();
        });
    }

    // ---------- account, server settings and admin endpoints ----------

    /// Sign in with the server username and password to get the browser session
    /// cookie that the web-only routes need (settings, users, account changes).
    pub fn web_sign_in(&mut self, ctx: &Context, username: String, password: String) {
        let Some(session) = self.session.clone() else { return };
        self.server_settings.login_busy = true;
        self.server_settings.login_error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = http
                .web_login(&session.base_url, &username, &password)
                .map(|(cookie, _)| cookie)
                .map_err(|e| e.message());
            let _ = tx.send(Msg::WebLogin(result));
            ctx.request_repaint();
        });
    }

    pub fn ensure_account(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            if !self.account.loaded {
                self.account.loaded = true;
                self.account.error = Some("Server down mode is on. Turn it off in Developer settings to load the account.".into());
            }
            return;
        }
        if self.account.loaded || self.account.loading {
            return;
        }
        self.load_account(ctx);
    }

    pub fn load_account(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        self.account.loading = true;
        self.account.error = None;
        if self.server_settings.server_name.is_empty() {
            self.server_settings.server_name = self
                .session
                .as_ref()
                .map(|s| s.server_name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_default();
        }
        let http = self.http.clone();
        let tx = self.tx.clone();
        let thread_ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.get_me().map_err(|e| e.message());
            let _ = tx.send(Msg::AccountLoaded(result));
            thread_ctx.request_repaint();
        });
        self.load_account_storage(ctx);
    }

    pub fn load_account_storage(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else { return };
        self.account.storage_loading = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.get_my_storage().map_err(|e| e.message());
            let _ = tx.send(Msg::AccountStorage(result));
            ctx.request_repaint();
        });
    }

    pub fn load_account_devices(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else { return };
        self.account.devices_requested = true;
        self.account.devices_error = None;
        self.account.busy = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.devices().map_err(|e| e.message());
            let _ = tx.send(Msg::AccountAction { what: "devices", result });
            ctx.request_repaint();
        });
    }

    pub fn account_update_username(&mut self, ctx: &Context, username: String) {
        let Some(session) = self.session.clone() else { return };
        self.account.busy = true;
        self.account.message = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.update_me(&username).map_err(|e| e.message());
            let _ = tx.send(Msg::AccountAction { what: "username", result });
            ctx.request_repaint();
        });
    }

    pub fn account_change_password(&mut self, ctx: &Context, current: String, new: String) {
        let Some(session) = self.session.clone() else { return };
        self.account.busy = true;
        self.account.message = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.change_password(&current, &new).map_err(|e| e.message());
            let _ = tx.send(Msg::AccountAction { what: "password", result });
            ctx.request_repaint();
        });
    }

    pub fn account_save_preferences(&mut self, ctx: &Context, prefs: Value) {
        let Some(session) = self.session.clone() else { return };
        self.account.message = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.set_preferences(&prefs).map_err(|e| e.message());
            let _ = tx.send(Msg::AccountAction { what: "preferences", result });
            ctx.request_repaint();
        });
    }

    pub fn account_sign_out_everywhere(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else { return };
        self.account.busy = true;
        self.account.message = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.sign_out_everywhere().map_err(|e| e.message());
            let _ = tx.send(Msg::AccountAction { what: "sign-out-everywhere", result });
            ctx.request_repaint();
        });
    }

    pub fn ensure_server_settings(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            return;
        }
        if self.server_settings.loaded || self.server_settings.loading {
            return;
        }
        self.load_server_settings(ctx);
    }

    pub fn load_server_settings(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        self.server_settings.loading = true;
        self.server_settings.error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let thread_ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.get_settings().map_err(|e| e.message());
            let _ = tx.send(Msg::ServerSettingsLoaded(result));
            thread_ctx.request_repaint();
        });
        self.load_users(ctx);
    }

    pub fn load_users(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else { return };
        self.server_settings.users_loading = true;
        self.server_settings.users_error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.users().map_err(|e| e.message());
            let _ = tx.send(Msg::UsersLoaded(result));
            ctx.request_repaint();
        });
    }

    pub fn save_server_settings(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else { return };
        if !self.server_settings.draft.is_object() {
            return;
        }
        self.server_settings.save_busy = true;
        self.server_settings.message = None;
        let body = self.server_settings.draft.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.update_settings(&body).map_err(|e| e.message());
            let _ = tx.send(Msg::ServerSettingsSaved(result));
            ctx.request_repaint();
        });
    }

    pub fn save_server_name(&mut self, ctx: &Context, name: String) {
        let Some(session) = self.session.clone() else { return };
        self.server_settings.name_busy = true;
        self.server_settings.message = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api.update_server_name(&name).map_err(|e| e.message());
            let _ = tx.send(Msg::ServerNameSaved(result));
            ctx.request_repaint();
        });
    }

    pub fn refresh_username(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            if let Some(u) = api.me_username() {
                let _ = tx.send(Msg::Username(u));
                ctx.request_repaint();
            }
        });
    }

    /// Reads `/api/server/info` again when the saved session has no capabilities yet.
    pub fn refresh_server_info(&mut self, ctx: &Context) {
        if self.store.settings.simulate_server_down {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let ProbeResult::Found { info, .. } = ServerProbe::check(&http, &session.base_url) {
                let _ = tx.send(Msg::ServerInfo(info));
                ctx.request_repaint();
            }
        });
    }

    fn sync_interval(&self) -> Duration {
        Duration::from_secs(if self.server_offline { 30 } else { 300 })
    }

    /// Runs scheduled sync while the app is open. Offline retry is faster so
    /// the app returns to online use once the server answers again.
    pub fn tick_sync(&mut self, ctx: &Context) {
        if !self.store.settings.auto_sync
            || self.session.is_none()
            || self.syncing
            || self.store.settings.simulate_server_down
        {
            return;
        }
        if self.last_sync_attempt.elapsed() >= self.sync_interval() {
            self.start_sync(ctx, false);
        }
    }

    /// Time until the next scheduled sync check, for the repaint timer.
    pub fn next_sync_wait(&self) -> Option<Duration> {
        if !self.store.settings.auto_sync
            || self.session.is_none()
            || self.syncing
            || self.store.settings.simulate_server_down
        {
            return None;
        }
        Some(self.sync_interval().saturating_sub(self.last_sync_attempt.elapsed()))
    }

    pub fn liked(&self, track_id: &str) -> bool {
        self.likes.iter().any(|id| id == track_id)
    }

    pub fn toggle_like(&mut self, ctx: &Context, track_id: &str) {
        if track_id.starts_with("remote:") {
            return;
        }
        let liked = !self.liked(track_id);
        if liked {
            self.likes.insert(0, track_id.to_string());
        } else {
            self.likes.retain(|id| id != track_id);
        }
        self.store.likes = self.likes.clone();
        self.store.save();
        self.data_version = self.data_version.wrapping_add(1);
        let Some(session) = self.session.clone() else {
            return;
        };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let id = track_id.to_string();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            if api.set_like(&id, liked).is_err() {
                // Revert by fetching the server's likes again.
                if let Ok(likes) = api.likes() {
                    let _ = tx.send(Msg::LikesUpdated(likes));
                    ctx.request_repaint();
                }
            }
        });
    }

    pub fn toggle_playlist_favorite(&mut self, ctx: &Context, index: usize) {
        let Some(pl) = self.playlists.get_mut(index) else {
            return;
        };
        if !pl.favorite_supported {
            return;
        }
        pl.favorite = !pl.favorite;
        let name = pl.name.clone();
        let favorite = pl.favorite;
        self.store.playlists = self.playlists.clone();
        self.store.save();
        let Some(session) = self.session.clone() else {
            return;
        };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            if let Ok(pls) = api.playlists() {
                let _ = tx.send(Msg::Synced {
                    library: None,
                    albums: vec![],
                    artists: vec![],
                    playlists: pls,
                    likes: vec![],
                    server_info: None,
                    error: None,
                });
                ctx.request_repaint();
            } else {
                let _ = api.set_playlist_favorite(&name, !favorite);
            }
        });
    }

    fn apply_playlists(&mut self, playlists: Vec<Playlist>) {
        let old = self.playlists.clone();
        let mut playlists = playlists;
        for pl in playlists.iter_mut() {
            if pl.source_url.is_empty() && pl.youtube_id.is_empty() {
                if let Some(prev) = old.iter().find(|p| p.name == pl.name) {
                    if !prev.source_url.is_empty() || !prev.youtube_id.is_empty() {
                        pl.source_url = prev.source_url.clone();
                        pl.source = prev.source.clone();
                        pl.youtube_id = prev.youtube_id.clone();
                    }
                }
            }
        }
        self.playlists = playlists;
        self.data_version = self.data_version.wrapping_add(1);
        self.rebuild_derived();
        self.store.playlists = self.playlists.clone();
        self.store.save();
        self.refresh_linked_playlists();
    }

    fn playlist_api(&self) -> Option<Api> {
        let session = self.session.clone()?;
        Some(
            Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()))
                .with_web_cookie(&session.web_cookie),
        )
    }

    pub fn open_share_dialog(&mut self, ctx: &Context, name: &str) {
        let Some(p) = self.playlists.iter().find(|p| p.name == name).cloned() else {
            return;
        };
        let visibility = if p.visibility.trim().is_empty() {
            "private".to_string()
        } else {
            p.visibility.clone()
        };
        self.share_dialog = Some(ShareDialogState {
            name: p.name.clone(),
            title: p.title(),
            visibility,
            shared_with: p.shared_with.clone(),
            editors: p.editors.clone(),
            usernames: Vec::new(),
            loading: true,
            saving: false,
            manual: p.manual,
            error: None,
        });
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let name = p.name.clone();
        std::thread::spawn(move || {
            let result = api.shareable_usernames().map_err(|e| e.message());
            let _ = tx.send(Msg::ShareUsernames { name, result });
            ctx.request_repaint();
        });
    }

    pub fn save_share_dialog(&mut self, ctx: &Context) {
        let Some(dlg) = self.share_dialog.as_mut() else { return };
        if dlg.saving {
            return;
        }
        if dlg.visibility == "shared" && dlg.shared_with.is_empty() {
            dlg.error = Some("Choose who to share the playlist with.".into());
            return;
        }
        let name = dlg.name.clone();
        let visibility = dlg.visibility.clone();
        let shared_with = if visibility == "shared" {
            dlg.shared_with.clone()
        } else {
            Vec::new()
        };
        let editors = if dlg.manual && visibility == "shared" {
            Some(
                dlg.editors
                    .iter()
                    .filter(|e| dlg.shared_with.iter().any(|u| u == *e))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        } else if dlg.manual {
            Some(Vec::new())
        } else {
            None
        };
        dlg.saving = true;
        dlg.error = None;
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let name_owned = name.clone();
        std::thread::spawn(move || {
            let result = api
                .set_playlist_visibility(&name_owned, &visibility, &shared_with, editors.as_deref())
                .map_err(|e| e.message())
                .and_then(|_| api.playlists().map_err(|e| e.message()));
            let _ = tx.send(Msg::ShareSaved { name, visibility, result });
            ctx.request_repaint();
        });
    }

    pub fn follow_playlist(&mut self, ctx: &Context, name: &str, title: &str, follow: bool) {
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let name_owned = name.to_string();
        let ok = if follow {
            format!("Following \"{title}\"")
        } else {
            format!("Stopped following \"{title}\"")
        };
        std::thread::spawn(move || {
            let result = api
                .follow_playlist(&name_owned, follow)
                .map_err(|e| e.message())
                .and_then(|_| api.playlists().map_err(|e| e.message()));
            let _ = tx.send(Msg::PlaylistChanged {
                ok,
                what: if follow { "follow" } else { "unfollow" },
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn copy_playlist(&mut self, ctx: &Context, name: &str) {
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let name_owned = name.to_string();
        std::thread::spawn(move || {
            let result = api
                .copy_playlist(&name_owned)
                .map_err(|e| e.message())
                .and_then(|value| {
                    let created = value
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&name_owned)
                        .to_string();
                    api.playlists()
                        .map(|pls| (pls, created))
                        .map_err(|e| e.message())
                });
            match result {
                Ok((pls, created)) => {
                    let _ = tx.send(Msg::PlaylistChanged {
                        ok: format!("Saved a copy as \"{created}\""),
                        what: "copy",
                        result: Ok(pls),
                    });
                }
                Err(e) => {
                    let _ = tx.send(Msg::PlaylistChanged {
                        ok: String::new(),
                        what: "copy",
                        result: Err(e),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    pub fn detach_playlist(&mut self, ctx: &Context, name: &str, title: &str) {
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let name_owned = name.to_string();
        let ok = format!("\"{title}\" can now be edited");
        std::thread::spawn(move || {
            let result = api
                .detach_playlist(&name_owned)
                .map_err(|e| e.message())
                .and_then(|_| api.playlists().map_err(|e| e.message()));
            let _ = tx.send(Msg::PlaylistChanged { ok, what: "detach", result });
            ctx.request_repaint();
        });
    }

    pub fn open_rename_dialog(&mut self, name: &str) {
        let Some(p) = self.playlists.iter().find(|p| p.name == name) else { return };
        self.rename_dialog = Some(RenameDialogState {
            name: p.name.clone(),
            title: p.title(),
            value: p.title(),
            saving: false,
            error: None,
        });
    }

    pub fn save_rename_dialog(&mut self, ctx: &Context) {
        let Some(dlg) = self.rename_dialog.as_mut() else { return };
        if dlg.saving {
            return;
        }
        let value = dlg.value.trim().to_string();
        if value.is_empty() {
            dlg.error = Some("Enter a playlist name.".into());
            return;
        }
        let name = dlg.name.clone();
        dlg.saving = true;
        dlg.error = None;
        let Some(api) = self.playlist_api() else { return };
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api
                .rename_playlist(&name, &value)
                .map_err(|e| e.message())
                .and_then(|_| api.playlists().map_err(|e| e.message()));
            let _ = tx.send(Msg::RenameSaved { result });
            ctx.request_repaint();
        });
    }

    /// Downloads every song of a playlist into the local music folder in
    /// Artist/Album folders and writes a local M3U playlist file for it.
    /// Songs already on this computer are skipped.
    pub fn download_playlist(&mut self, ctx: &Context, name: &str) {
        if !self.local_folder_ready() {
            self.toast("Set a local music folder in Settings > Desktop first.");
            return;
        }
        if self.local_jobs.iter().any(|j| {
            Self::local_job_active(j) && j.playlist.as_deref() == Some(name)
        }) {
            self.toast("This playlist is already downloading.");
            return;
        }
        let Some(pl) = self.playlists.iter().find(|p| p.name == name).cloned() else { return };
        let title = pl.title();
        let tracks = self.playlist_tracks(name);
        if tracks.is_empty() {
            self.toast("This playlist has no songs to download.");
            return;
        }
        let use_server = self.session.is_some() && !self.server_offline;
        let session = self.session.clone();
        let quality = self.current_quality();
        let folder = PathBuf::from(self.store.settings.local_music_folder.trim());
        let http = self.http.clone();
        let existing_rows = self.local_tracks.clone();
        let hints: Vec<(Option<String>, Vec<String>)> = tracks
            .iter()
            .map(|t| (self.video_hint_for_track(t), self.youtube_queries_for_track(t)))
            .collect();
        let job_artist = format!("Playlist · {} songs", tracks.len());
        let id = self.push_local_job(title.clone(), job_artist);
        if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
            job.playlist = Some(name.to_string());
            job.progress = Some((0, tracks.len()));
        }
        // A playlist linked to a source is monitored, so its missing songs
        // should also be downloaded on the server.
        let mut queued_server = 0usize;
        if self.session.is_some() && !self.server_offline {
            let missing_server: Vec<Track> = tracks
                .iter()
                .filter(|t| t.id.starts_with("remote:"))
                .cloned()
                .collect();
            if !missing_server.is_empty() {
                let playlist_url = pl.youtube_url().or_else(|| {
                    let url = pl.source_url.trim();
                    (!url.is_empty()).then(|| url.to_string())
                });
                queued_server = self.queue_server_tracks(ctx, Some(&title), playlist_url, &missing_server);
            }
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        if queued_server > 0 {
            self.toast(format!(
                "Downloading \"{title}\" locally and queueing {queued_server} missing song(s) on the server…"
            ));
        } else {
            self.toast(format!("Downloading \"{title}\" to your music folder…"));
        }
        std::thread::spawn(move || {
            let _ = tx.send(Msg::LocalJobStarted(id));
            ctx.request_repaint();
            let result = (|| -> Result<(Vec<LocalTrack>, String), String> {
                let mut all_rows = existing_rows;
                let mut new_rows = Vec::new();
                let mut already = 0usize;
                let mut failed = 0usize;
                let total = tracks.len();
                for (i, track) in tracks.iter().enumerate() {
                    let current = format!("{} - {}", track.display_artist(), track.display_title());
                    let _ = tx.send(Msg::LocalJobProgress {
                        id,
                        done: i,
                        total,
                        current,
                        track_id: track.id.clone(),
                    });
                    ctx.request_repaint();
                    if crate::local::find_local_for_track(&all_rows, track).is_some() {
                        already += 1;
                        let _ = tx.send(Msg::LocalJobProgress { id, done: i + 1, total, current: String::new(), track_id: String::new() });
                        ctx.request_repaint();
                        continue;
                    }
                    let (explicit, queries) = &hints[i];
                    let mut row_result = Err(String::new());
                    if use_server {
                        if let Some(session) = session.as_ref() {
                            row_result = download_local_track_from_server(&http, session, track, quality, &folder);
                        }
                    }
                    let row = match row_result {
                        Ok(row) => Ok(row),
                        Err(_) => download_local_track_on_demand(&http, &folder, track, explicit.clone(), queries),
                    };
                    match row {
                        Ok(row) => {
                            all_rows.retain(|l| l.path != row.path);
                            all_rows.push(row.clone());
                            new_rows.push(row);
                        }
                        Err(_) => failed += 1,
                    }
                    let _ = tx.send(Msg::LocalJobProgress { id, done: i + 1, total, current: String::new(), track_id: String::new() });
                    ctx.request_repaint();
                }
                let entries: Vec<(PathBuf, String, String, f64)> = tracks
                    .iter()
                    .filter_map(|track| {
                        let row = crate::local::find_local_for_track(&all_rows, track)?;
                        Some((PathBuf::from(&row.path), track.display_title(), track.display_artist(), track.duration))
                    })
                    .collect();
                if entries.is_empty() {
                    return Err("Could not download any songs from this playlist.".into());
                }
                let m3u = crate::local::write_playlist_m3u(&folder, &title, &entries)?;
                let m3u_name = m3u
                    .strip_prefix(&folder)
                    .unwrap_or(&m3u)
                    .display()
                    .to_string();
                let summary = format!(
                    "Saved {} songs from \"{}\" to the music folder and {}. {} already local, {} failed.",
                    entries.len(),
                    title,
                    m3u_name,
                    already,
                    failed
                );
                Ok((new_rows, summary))
            })();
            let _ = tx.send(Msg::PlaylistLocalDone { id, title, result });
            ctx.request_repaint();
        });
    }

    /// Reads the tags of every audio file in the local music folder and moves
    /// the files into Artist/Album folders. Updates playlist files and removes
    /// empty folders.
    pub fn organize_local_folder(&mut self, ctx: &Context) {
        if !self.local_folder_ready() {
            self.toast("Set a local music folder in Settings > Desktop first.");
            return;
        }
        if self.local_organizing || self.local_scanning {
            return;
        }
        self.local_organizing = true;
        self.local_organize_message = None;
        let folder = PathBuf::from(self.store.settings.local_music_folder.trim());
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.toast("Organizing your music folder into Artist/Album folders…");
        std::thread::spawn(move || {
            let result = crate::local::organize_existing(&folder).map(|r| r.summary());
            let _ = tx.send(Msg::LocalOrganized(result));
            ctx.request_repaint();
        });
    }

    // ---------- derived lists and playback contexts ----------

    /// Rebuilds the sorted lists and the liked songs when the data or the sort changed.
    pub fn rebuild_derived(&mut self) {
        use crate::store::LibrarySort;
        let sort = self.store.settings.library_sort;
        let desc = self.store.settings.library_sort_descending;

        let mut sorted_tracks = self.tracks.clone();
        if sort == LibrarySort::LocalOnly {
            sorted_tracks.retain(|t| self.local_path_for_track(&t.id).is_some());
        }
        match sort {
            LibrarySort::RecentlyAdded | LibrarySort::LocalOnly => {
                sorted_tracks.sort_by(|a, b| a.added.cmp(&b.added))
            }
            LibrarySort::Alphabetical => sorted_tracks
                .sort_by(|a, b| a.display_title().to_lowercase().cmp(&b.display_title().to_lowercase())),
            LibrarySort::Artist => sorted_tracks.sort_by(|a, b| {
                a.album_artist
                    .to_lowercase()
                    .cmp(&b.album_artist.to_lowercase())
                    .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                    .then_with(|| a.track_number.cmp(&b.track_number))
            }),
        }
        if desc {
            sorted_tracks.reverse();
        }

        let liked_tracks: Vec<Track> = self
            .likes
            .iter()
            .filter_map(|id| self.track_index.get(id).map(|&i| self.tracks[i].clone()))
            .collect();

        let mut newest_albums = self.albums.clone();
        newest_albums.sort_by(|a, b| b.added.cmp(&a.added));

        let mut sorted_albums = self.albums.clone();
        if sort == LibrarySort::LocalOnly {
            sorted_albums.retain(|a| {
                a.tracks
                    .iter()
                    .any(|t| self.local_path_for_track(&t.id).is_some())
            });
        }
        match sort {
            LibrarySort::RecentlyAdded | LibrarySort::LocalOnly => {
                sorted_albums.sort_by(|a, b| a.added.cmp(&b.added))
            }
            LibrarySort::Alphabetical => sorted_albums
                .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            LibrarySort::Artist => sorted_albums.sort_by(|a, b| {
                a.artist
                    .to_lowercase()
                    .cmp(&b.artist.to_lowercase())
                    .then_with(|| a.year.cmp(&b.year))
            }),
        }
        if desc {
            sorted_albums.reverse();
        }

        let mut sorted_artists = self.artists.clone();
        if sort == LibrarySort::LocalOnly {
            sorted_artists.retain(|a| {
                a.tracks
                    .iter()
                    .any(|t| self.local_path_for_track(&t.id).is_some())
            });
        }
        match sort {
            LibrarySort::RecentlyAdded | LibrarySort::LocalOnly => sorted_artists.sort_by(|a, b| {
                let aa = a.tracks.iter().map(|t| t.added).max().unwrap_or(0);
                let bb = b.tracks.iter().map(|t| t.added).max().unwrap_or(0);
                aa.cmp(&bb)
            }),
            _ => sorted_artists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
        if desc {
            sorted_artists.reverse();
        }

        self.derived = Derived {
            version: self.data_version,
            sort: Some((sort, desc)),
            sorted_tracks,
            sorted_albums,
            sorted_artists,
            newest_albums,
            liked_tracks,
        };
    }

    pub fn ensure_derived(&mut self) {
        let sort = (self.store.settings.library_sort, self.store.settings.library_sort_descending);
        if self.derived.version != self.data_version || self.derived.sort != Some(sort) {
            self.rebuild_derived();
        }
    }

    /// Starts fresh reads for every playlist linked to a YouTube playlist.
    fn refresh_linked_playlists(&mut self) {
        let linked: Vec<(String, String)> = self
            .playlists
            .iter()
            .filter_map(|p| p.youtube_url().map(|url| (p.name.clone(), url)))
            .collect();
        for (name, url) in linked {
            self.ensure_linked_playlist(&name, &url);
        }
    }

    pub fn is_admin(&self) -> bool {
        self.account.role == "admin"
            || self
                .session
                .as_ref()
                .map(|s| s.role == "admin")
                .unwrap_or(false)
    }

    pub fn current_username(&self) -> &str {
        self.session
            .as_ref()
            .map(|s| s.username.as_str())
            .unwrap_or("")
    }

    /// True when the signed-in user owns the playlist. Admins can change every
    /// playlist, so `mine` alone is not enough for them; compare the owner.
    pub fn playlist_is_own(&self, p: &Playlist) -> bool {
        if !p.mine {
            return false;
        }
        let owner = p.owner.trim();
        owner.is_empty()
            || owner.eq_ignore_ascii_case(self.current_username())
            || !self.is_admin()
    }

    /// A playlist someone else shared directly with the user. For an admin,
    /// this includes playlists shared with selected people and playlists
    /// whose share list names the admin.
    pub fn playlist_is_shared(&self, p: &Playlist) -> bool {
        if self.playlist_is_own(p) {
            return false;
        }
        if self.is_admin() {
            let me = self.current_username();
            p.shared_with_me
                || p.visibility.eq_ignore_ascii_case("shared")
                || (!me.is_empty()
                    && p.shared_with
                        .iter()
                        .any(|u| u.eq_ignore_ascii_case(me)))
        } else {
            p.shared_with_me
                || (!self.current_username().is_empty()
                    && p.shared_with
                        .iter()
                        .any(|u| u.eq_ignore_ascii_case(self.current_username())))
        }
    }

    /// True when the user may change who the playlist is shared with.
    pub fn can_share_playlist(&self, p: &Playlist) -> bool {
        !p.liked
            && self.account.playlist_sharing
            && (self.playlist_is_own(p) || self.is_admin())
    }

    pub fn can_follow_playlist(&self, p: &Playlist) -> bool {
        !p.liked
            && !self.is_admin()
            && !self.playlist_is_own(p)
            && p.visibility.eq_ignore_ascii_case("public")
    }

    pub fn can_copy_playlist(&self, p: &Playlist) -> bool {
        !p.liked && !self.playlist_is_own(p)
    }

    /// True when an imported playlist of the user can become editable.
    pub fn can_detach_playlist(&self, p: &Playlist) -> bool {
        !p.liked
            && !p.manual
            && self.playlist_is_own(p)
            && !p.track_ids.is_empty()
    }

    pub fn can_rename_playlist(&self, p: &Playlist) -> bool {
        !p.liked && (self.playlist_is_own(p) || self.is_admin())
    }

    /// Own playlists, shared/public playlists, and (for admins) other people's
    /// private playlists, by index.
    pub fn playlist_sections(&self) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let mut own = Vec::new();
        let mut shared_public = Vec::new();
        let mut private_other = Vec::new();
        for (i, p) in self.playlists.iter().enumerate() {
            if p.liked {
                continue;
            }
            if self.playlist_is_own(p) {
                own.push(i);
                continue;
            }
            let visibility = p.visibility.trim().to_ascii_lowercase();
            if self.is_admin() && !self.playlist_is_shared(p) && visibility != "public" {
                private_other.push(i);
            } else {
                shared_public.push(i);
            }
        }
        let key = |p: &Playlist| {
            (
                !p.favorite,
                p.owner.to_lowercase(),
                p.title().to_lowercase(),
            )
        };
        own.sort_by(|&a, &b| {
            (!self.playlists[a].favorite, self.playlists[a].title().to_lowercase())
                .cmp(&(!self.playlists[b].favorite, self.playlists[b].title().to_lowercase()))
        });
        shared_public.sort_by(|&a, &b| key(&self.playlists[a]).cmp(&key(&self.playlists[b])));
        private_other.sort_by(|&a, &b| key(&self.playlists[a]).cmp(&key(&self.playlists[b])));
        (own, shared_public, private_other)
    }

    /// Number of songs shown for a playlist card: fresh YouTube songs win.
    pub fn playlist_display_count(&self, p: &Playlist) -> usize {
        if let Some(state) = self.linked_playlists.get(&p.name) {
            if state.loaded_at.is_some() && !state.entries.is_empty() {
                return state.entries.len().max(p.track_ids.len());
            }
        }
        p.track_ids.len()
    }

    /// Starts a fresh YouTube playlist read when the link is due for a check.
    fn ensure_linked_playlist(&mut self, name: &str, url: &str) {
        let due = match self.linked_playlists.get(name) {
            None => true,
            Some(state) => {
                let never_loaded = state.loaded_at.is_none() && state.error.is_none();
                let stale = state
                    .loaded_at
                    .map(|t| t.elapsed().as_secs() > 600)
                    .unwrap_or(false);
                let retry = state.error.is_some()
                    && state
                        .error_at
                        .map(|t| t.elapsed().as_secs() > 30)
                        .unwrap_or(true);
                state.url != url || never_loaded || stale || retry
            }
        };
        if !due {
            return;
        }
        let loading = self.linked_playlists.get(name).map(|s| s.loading).unwrap_or(false);
        if loading {
            return;
        }
        let state = self
            .linked_playlists
            .entry(name.to_string())
            .or_insert_with(|| LinkedPlaylistState {
                url: url.to_string(),
                loading: false,
                loaded_at: None,
                error: None,
                error_at: None,
                cover_url: String::new(),
                entries: Vec::new(),
            });
        state.url = url.to_string();
        state.loading = true;
        state.error = None;
        let name_owned = name.to_string();
        let url_owned = url.to_string();
        let tx = self.tx.clone();
        let ctx = self.app_ctx.clone();
        std::thread::spawn(move || {
            let result = crate::player::remote::youtube_playlist(&url_owned, 300);
            let _ = tx.send(Msg::YoutubePlaylist { name: name_owned, url: url_owned, result });
            if let Some(ctx) = ctx {
                ctx.request_repaint();
            }
        });
    }

    /// Fills the playlist cache for `name` when it is stale; returns (song count, total seconds).
    pub fn ensure_playlist_tracks(&mut self, name: &str) -> (usize, f64) {
        let playlist = self.playlists.iter().find(|p| p.name == name).cloned();
        if let Some(pl) = &playlist {
            if let Some(url) = pl.youtube_url() {
                self.ensure_linked_playlist(name, &url);
            }
        }
        let ver = self.data_version;
        let fresh = matches!(&self.playlist_view, Some((n, v, _)) if n == name && *v == ver);
        if !fresh {
            let server_tracks: Vec<Track> = self
                .playlists
                .iter()
                .find(|p| p.name == name)
                .map(|p| {
                    p.track_ids
                        .iter()
                        .filter_map(|id| self.track_index.get(id).map(|&i| self.tracks[i].clone()))
                        .collect()
                })
                .unwrap_or_default();
            let linked_entries: Option<Vec<crate::player::remote::YoutubePlaylistEntry>> = self
                .linked_playlists
                .get(name)
                .filter(|s| s.loaded_at.is_some() && !s.entries.is_empty())
                .map(|s| s.entries.clone());
            let tracks = if let Some(entries) = linked_entries {
                let norm = |s: &str| TextSearch::normalize(s);
                let mut used_ids: HashSet<String> = HashSet::new();
                let mut result: Vec<Track> = Vec::new();
                let mut entry_keys: Vec<(String, String)> = Vec::new();
                for entry in entries {
                    let title_key = norm(&entry.title);
                    let artist_key = norm(&entry.artist);
                    entry_keys.push((artist_key.clone(), title_key.clone()));
                    let matched = self.tracks.iter().find(|t| {
                        if t.id.starts_with("remote:") {
                            return false;
                        }
                        let t_title = norm(&t.display_title());
                        if t_title != title_key && !t_title.contains(&title_key) && !title_key.contains(&t_title) {
                            return false;
                        }
                        let t_artist = norm(&t.display_artist());
                        let artist_ok = artist_key.is_empty() || t_artist == artist_key || t_artist.contains(&artist_key) || artist_key.contains(&t_artist);
                        if !artist_ok {
                            return false;
                        }
                        if t.duration > 0.0 && entry.duration > 0 && (t.duration - entry.duration as f64).abs() > 8.0 {
                            return false;
                        }
                        true
                    });
                    if let Some(t) = matched {
                        let library_usable = Self::is_local_only(t)
                            || self.has_local(t)
                            || (!self.server_offline && t.id != "")
                            || self.track_has_media_code(t);
                        if library_usable {
                            if used_ids.insert(t.id.clone()) {
                                result.push(t.clone());
                            }
                            continue;
                        }
                        let mut remote = Track {
                            id: format!("remote:{}", entry.video_id),
                            title: t.display_title(),
                            artist: t.display_artist(),
                            artists: t.artists.clone(),
                            album: t.album.clone(),
                            duration: if t.duration > 0.0 { t.duration } else { entry.duration as f64 },
                            video_id: entry.video_id.clone(),
                            cover_url: entry.thumbnail.clone(),
                            ..Default::default()
                        };
                        if remote.artists.is_empty() && !remote.artist.is_empty() {
                            remote.artists.push(remote.artist.clone());
                        }
                        if used_ids.insert(remote.id.clone()) {
                            result.push(remote);
                        }
                        continue;
                    }
                    let mut remote = Track {
                        id: format!("remote:{}", entry.video_id),
                        title: if entry.title.trim().is_empty() { "Untitled".into() } else { entry.title.clone() },
                        artist: entry.artist.clone(),
                        artists: if entry.artist.trim().is_empty() { vec![] } else { vec![entry.artist.clone()] },
                        duration: entry.duration as f64,
                        video_id: entry.video_id.clone(),
                        cover_url: entry.thumbnail.clone(),
                        ..Default::default()
                    };
                    remote.has_cover = false;
                    if used_ids.insert(remote.id.clone()) {
                        result.push(remote);
                    }
                }
                // Keep server songs that are not in the fresh YouTube list.
                for t in server_tracks {
                    if used_ids.contains(&t.id) {
                        continue;
                    }
                    let t_title = norm(&t.display_title());
                    let t_artist = norm(&t.display_artist());
                    let in_entries = entry_keys.iter().any(|(a, ti)| {
                        (t_title == *ti || t_title.contains(ti) || ti.contains(&t_title))
                            && (a.is_empty() || t_artist == *a || t_artist.contains(a) || a.contains(&t_artist))
                    });
                    if !in_entries {
                        used_ids.insert(t.id.clone());
                        result.push(t);
                    }
                }
                result
            } else {
                server_tracks
            };
            self.playlist_view = Some((name.to_string(), ver, tracks));
        }
        match &self.playlist_view {
            Some((_, _, tracks)) => (tracks.len(), tracks.iter().map(|t| t.duration).sum()),
            None => (0, 0.0),
        }
    }

    /// The tracks of a playlist, looked up through the id index.
    pub fn playlist_tracks(&mut self, name: &str) -> Vec<Track> {
        self.ensure_playlist_tracks(name);
        self.playlist_view.as_ref().map(|(_, _, t)| t.clone()).unwrap_or_default()
    }

    /// All tracks of a playback context, in play order.
    pub fn context_tracks(&mut self, context: &PlaybackContext) -> Vec<Track> {
        match context.kind {
            PlaybackContextType::Songs => self.derived.sorted_tracks.clone(),
            PlaybackContextType::Album => self
                .albums
                .iter()
                .find(|a| a.id == context.ref_id)
                .map(|a| a.tracks.clone())
                .unwrap_or_default(),
            PlaybackContextType::Artist => self
                .artists
                .iter()
                .find(|a| a.id == context.ref_id)
                .map(|a| a.tracks.clone())
                .unwrap_or_default(),
            PlaybackContextType::Playlist => self.playlist_tracks(&context.ref_id),
            PlaybackContextType::Liked => self.derived.liked_tracks.clone(),
        }
    }

    /// Plays a context from `track_id` (or from the start), optionally shuffled.
    pub fn play_context(&mut self, ctx: &Context, context: &PlaybackContext, track_id: Option<&str>, shuffle: bool) {
        let tracks = self.context_tracks(context);
        if tracks.is_empty() {
            return;
        }
        let found = track_id.and_then(|id| tracks.iter().position(|t| t.id == id));
        if let (Some(id), None) = (track_id, found) {
            // The song may come from a search result outside the current sort
            // filter. Play that song instead of an unrelated first row.
            if let Some(track) = self.tracks.iter().find(|t| t.id == id).cloned() {
                self.play_tracks(ctx, vec![track], 0, context.clone(), false);
            }
            return;
        }
        let start = found.unwrap_or(0);
        self.play_tracks(ctx, tracks, start, context.clone(), shuffle);
    }

    // ---------- playback ----------

    pub fn current_quality(&self) -> StreamQuality {
        let wifi = StreamQuality::decode(&self.store.settings.wifi_quality).unwrap_or(StreamQuality::ORIGINAL);
        let mobile = StreamQuality::decode(&self.store.settings.mobile_quality).unwrap_or(StreamQuality::MOBILE_DEFAULT);
        let transcoding = self
            .server_info
            .as_ref()
            .map(|i| i.capabilities.transcoding.clone())
            .unwrap_or_default();
        // Desktop is on an unmetered network.
        StreamPolicy::select(wifi, mobile, false, &transcoding)
    }

    /// True when the app can find a YouTube video for a song, either from a
    /// known code/link or by a title search. A song that already failed a
    /// search is not retried automatically.
    fn can_auto_resolve_track(&self, track: &Track) -> bool {
        if Self::is_local_only(track) || self.local_path_for_track(&track.id).is_some() {
            return false;
        }
        if self.video_hint_for_track(track).is_some() {
            return true;
        }
        if self.youtube_misses.contains(&track.id) {
            return false;
        }
        !self.youtube_queries_for_track(track).is_empty()
    }

    fn start_auto_resolve(&mut self, ctx: &Context, track: &Track) -> bool {
        if !self.can_auto_resolve_track(track) {
            return false;
        }
        if !self.remote_resolving.iter().any(|id| id == &track.id) {
            self.resolve_track_video(ctx, track.clone());
        }
        true
    }

    /// Called when the server becomes unreachable while a queue is active.
    /// The current song moves to an on-demand stream and upcoming songs are
    /// resolved and cached, so the queue keeps playing.
    pub fn handle_server_offline(&mut self, ctx: &Context) {
        if self.player.loaded && self.player.playing {
            if let Some(item) = self.player.current().cloned() {
                let local = self.local_path_for_track(&item.track.id).is_some()
                    || item.track.id.starts_with("local:");
                if !local && item.video_id.is_none() && self.start_auto_resolve(ctx, &item.track) {
                    self.prefetch_up_next(ctx);
                    return;
                }
            }
        }
        self.prefetch_up_next(ctx);
    }

    fn restart_audio(&mut self, ctx: &Context) {
        self.audio.stop();
        if !self.player.playing || !self.player.loaded {
            return;
        }
        let Some(item) = self.player.current().cloned() else {
            return;
        };
        // A local file always plays from disk, with or without the server.
        if let Some(path) = self.local_path_for_track(&item.track.id) {
            let fresh = self.audio_started_item.as_deref() != Some(item.track.id.as_str());
            let start_ms = if fresh {
                self.player.position_ms = 0;
                0
            } else {
                self.player.position_ms
            };
            self.player.audio_base_ms = start_ms;
            self.player.buffering = true;
            let path_text = path.to_string_lossy().to_string();
            match self.audio.play(&path_text, None, start_ms, self.player.volume, None, None) {
                Ok(()) => {
                    self.audio_started_item = Some(item.track.id.clone());
                    self.player.error = None;
                }
                Err(e) => {
                    self.player.buffering = false;
                    self.player.error = Some(e);
                }
            }
            self.prefetch_up_next(ctx);
            return;
        }
        if item.track.id.starts_with("local:") {
            self.player.buffering = false;
            self.player.error = Some("The local file was not found. Rescan the local music folder.".into());
            return;
        }
        if self.server_offline && item.video_id.is_none() {
            // Remote songs, songs with an external code and unknown songs that
            // are not known misses resolve and stream directly from YouTube.
            let total = self.player.items.len();
            for _ in 0..total {
                let Some(cur) = self.player.current().cloned() else { break };
                if cur.video_id.is_some() || self.local_path_for_track(&cur.track.id).is_some() {
                    break;
                }
                if self.start_auto_resolve(ctx, &cur.track) {
                    self.player.buffering = true;
                    self.player.error = None;
                    self.prefetch_up_next(ctx);
                    return;
                }
                self.player.next(false);
            }
            let still_blocked = self
                .player
                .current()
                .map(|cur| !self.track_available(&cur.track) && cur.video_id.is_none() && !self.can_auto_resolve_track(&cur.track))
                .unwrap_or(true);
            if still_blocked {
                self.player.playing = false;
                self.player.buffering = false;
                self.player.error = Some("No more saved songs in this queue. The server is offline.".into());
            } else {
                self.player.buffering = true;
            }
            return;
        }
        if let Some(video) = item.video_id.clone() {
            // First start of this song: play from the beginning, not from the
            // time spent looking up the link. Later starts (seek, resume) keep the position.
            let fresh = self.audio_started_item.as_deref() != Some(item.track.id.as_str());
            let start_ms = if fresh {
                self.player.position_ms = 0;
                0
            } else {
                self.player.position_ms
            };
            self.player.audio_base_ms = start_ms;
            self.player.buffering = true;
            // On-demand songs fetch large cover art for the player and full screen view.
            self.upgrade_stream_cover(ctx, &item.track.id, &video);
            // Keep a copy of the streamed song in the local stream cache.
            crate::player::remote::prefetch(&video);
            let session = self.session.clone();
            let result = self
                .audio
                .play_remote(&video, start_ms, self.player.volume)
                .or_else(|e| {
                    // Fallback: let the server stream the song when it is reachable.
                    let session = session.as_ref().ok_or_else(|| e.clone())?;
                    let url = StreamVideo::file_url(&session.base_url, &video);
                    self.audio.play(
                        &url,
                        Some(&session.token),
                        start_ms,
                        self.player.volume,
                        None,
                        None,
                    )
                    .map_err(|_| e)
                });
            match result {
                Ok(()) => {
                    self.audio_started_item = Some(item.track.id.clone());
                    self.player.error = None;
                }
                Err(e) => {
                    self.player.buffering = false;
                    self.player.playing = false;
                    self.player.error = Some(e);
                }
            }
            // Warm the next songs into the local stream cache.
            self.prefetch_up_next(ctx);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if StreamIds::is_stream(&item.track.id) {
            return;
        }
        let api = Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()));
        let url = api.stream_url(&item.track.id, self.current_quality());
        self.audio_started_item = Some(item.track.id.clone());
        self.player.audio_base_ms = self.player.position_ms;
        self.player.buffering = true;
        if let Err(e) = self.audio.play(
            &url,
            Some(&session.token),
            self.player.position_ms,
            self.player.volume,
            None,
            None,
        ) {
            self.player.buffering = false;
            self.player.error = Some(e);
        }
        self.prefetch_up_next(ctx);
    }

    pub fn tick_playback(&mut self, ctx: &Context, dt_ms: f64) {
        let audio_ms = self.audio.playback_elapsed_ms();
        let running = self.audio.is_running();
        let ev = self.player.tick(dt_ms, audio_ms);
        if ev == TickEvent::Counted {
            self.report_listen(ctx);
        }
        // The audio process ended on its own. If the song reached its end,
        // move on; otherwise stop cleanly instead of staying in buffering.
        if !running
            && audio_ms.is_some()
            && self.player.loaded
            && self.player.playing
            && self.audio_started_item.as_deref()
                == self.player.current().map(|it| it.track.id.as_str())
        {
            let near_end = self.player.duration_ms > 0
                && self.player.position_ms + 1500 >= self.player.duration_ms;
            if near_end {
                self.player.next(false);
            } else if let Some(cur) = self.player.current().cloned() {
                // A server stream can stop when the server drops. Switch the
                // current song to an on-demand stream and resume at this time.
                let local = self.local_path_for_track(&cur.track.id).is_some()
                    || cur.track.id.starts_with("local:");
                if cur.video_id.is_none() && !local && self.start_auto_resolve(ctx, &cur.track) {
                    self.player.buffering = true;
                    self.player.error = None;
                    self.prefetch_up_next(ctx);
                } else if !self.is_youtube_searching(&cur.track.id) {
                    self.player.playing = false;
                    self.player.buffering = false;
                    self.player.error = Some("Playback stopped".into());
                }
            } else {
                self.player.playing = false;
                self.player.buffering = false;
                self.player.error = Some("Playback stopped".into());
            }
        }
        if self.player.audio_token != self.last_audio_token {
            self.last_audio_token = self.player.audio_token;
            self.restart_audio(ctx);
        }
    }

    fn report_listen(&mut self, ctx: &Context) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let Some(item) = self.player.current() else {
            return;
        };
        if item.track.id.starts_with("remote:") || item.track.id.starts_with("local:") || item.video_id.is_some() {
            return;
        }
        let track_id = item.track.id.clone();
        let http = self.http.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            api.report_listen(&track_id, &network::random_id(), &network::iso8601_utc_now());
            ctx.request_repaint();
        });
    }

    pub fn play_tracks(&mut self, ctx: &Context, tracks: Vec<Track>, start: usize, context: PlaybackContext, shuffle: bool) {
        if tracks.is_empty() {
            return;
        }
        let items: Vec<QueueItem> = tracks
            .into_iter()
            .map(|track| self.queue_item_for_track(track))
            .collect();
        self.player.play_items(items, start, context.clone(), shuffle);
        let cover = self.current_cover_track_id(&context);
        record_recent(&mut self.store.recents, &context, cover, now_unix());
        self.store.save();
        self.last_audio_token = u64::MAX;
        ctx.request_repaint();
    }

    /// Builds a queue item with the direct YouTube id and cover when known.
    fn queue_item_for_track(&self, track: Track) -> QueueItem {
        let video = self.video_hint_for_track(&track);
        let cover = if track.id.starts_with("remote:") && !track.cover_url.trim().is_empty() {
            Some(track.cover_url.clone())
        } else {
            None
        };
        QueueItem { track, queued: false, video_id: video, cover_url: cover }
    }

    /// A direct YouTube video id known for a track, if any.
    fn video_hint_for_track(&self, track: &Track) -> Option<String> {
        if let Some(v) = self.youtube_links.get(&track.id) {
            if StreamVideo::is_video_id(v) {
                return Some(v.clone());
            }
        }
        if StreamVideo::is_video_id(track.video_id.trim()) {
            return Some(track.video_id.trim().to_string());
        }
        if StreamVideo::is_video_id(track.youtube_id.trim()) {
            return Some(track.youtube_id.trim().to_string());
        }
        if let Some(rest) = track.id.strip_prefix("remote:") {
            if StreamVideo::is_video_id(rest) {
                return Some(rest.to_string());
            }
        }
        None
    }

    /// Search phrases for a direct YouTube fallback: the song's code first,
    /// then artist and title in both orders (as the server Finder does).
    fn youtube_queries_for_track(&self, track: &Track) -> Vec<String> {
        let mut queries = Vec::new();
        let mut code = track.isrc.trim().to_string();
        if code.is_empty() {
            if let Some(local) = self.local_tracks.iter().find(|l| l.matched_id == track.id) {
                code = local.isrc.trim().to_string();
            }
        }
        if !code.is_empty() {
            queries.push(code);
        }
        let title = track.display_title();
        let artist = track.display_artist();
        for plain in [
            format!("{} {}", artist.trim(), title.trim()).trim().to_string(),
            format!("{} {}", title.trim(), artist.trim()).trim().to_string(),
        ] {
            if !plain.is_empty() && !queries.iter().any(|q| q == &plain) {
                queries.push(plain);
            }
        }
        queries
    }

    /// Clicking an unavailable song searches YouTube with the client-side
    /// Doctor-style match, then plays it when a good result is found.
    pub fn search_unavailable_track(&mut self, ctx: &Context, context: &PlaybackContext, track: &Track) {
        if Self::is_local_only(track) || track.id.starts_with("local:") {
            self.toast("The local file was not found. Rescan the local music folder.");
            return;
        }
        if self.youtube_links.contains_key(&track.id) {
            self.play_context(ctx, context, Some(&track.id), false);
            return;
        }
        if self.remote_resolving.contains(&track.id) {
            return;
        }
        if track.display_title().trim().is_empty() {
            self.toast("This song has no title to search with.");
            return;
        }
        self.youtube_pending_play.insert(track.id.clone(), context.clone());
        self.resolve_track_video(ctx, track.clone());
        ctx.request_repaint();
    }

    pub fn add_to_queue_track(&mut self, track: Track) {
        let video = self.video_hint_for_track(&track);
        let cover = if track.id.starts_with("remote:") && !track.cover_url.trim().is_empty() {
            Some(track.cover_url.clone())
        } else {
            None
        };
        let needs_youtube = track.id.starts_with("remote:") || self.track_has_media_code(&track);
        self.player.add_to_queue(track);
        if let Some(last) = self.player.items.last_mut() {
            last.video_id = video;
            last.cover_url = cover;
        }
        if needs_youtube {
            let missing = self
                .player
                .items
                .last()
                .filter(|it| it.video_id.is_none())
                .map(|it| it.track.clone());
            if let Some(track) = missing {
                if let Some(ctx) = self.app_ctx.clone() {
                    self.resolve_track_video(&ctx, track);
                }
            }
        }
    }

    pub fn play_next_track(&mut self, track: Track) {
        let video = self.video_hint_for_track(&track);
        let cover = if track.id.starts_with("remote:") && !track.cover_url.trim().is_empty() {
            Some(track.cover_url.clone())
        } else {
            None
        };
        let needs_youtube = track.id.starts_with("remote:") || self.track_has_media_code(&track);
        self.player.play_next(track);
        if let Some(last) = self.player.items.last_mut() {
            last.video_id = video;
            last.cover_url = cover;
        }
        if needs_youtube {
            let missing = self
                .player
                .items
                .last()
                .filter(|it| it.video_id.is_none())
                .map(|it| it.track.clone());
            if let Some(track) = missing {
                if let Some(ctx) = self.app_ctx.clone() {
                    self.resolve_track_video(&ctx, track);
                }
            }
        }
    }

    fn current_cover_track_id(&self, context: &PlaybackContext) -> Option<String> {
        match context.kind {
            PlaybackContextType::Album => self
                .albums
                .iter()
                .find(|a| a.id == context.ref_id)
                .and_then(|a| a.cover_track_id()),
            PlaybackContextType::Playlist => self
                .playlists
                .iter()
                .find(|p| p.name == context.ref_id)
                .and_then(|p| self.playlist_cover_track(p)),
            _ => None,
        }
    }

    pub fn playlist_cover_track(&self, p: &Playlist) -> Option<String> {
        p.track_ids
            .iter()
            .find_map(|id| self.tracks.iter().find(|t| &t.id == id && t.has_cover).map(|t| t.id.clone()))
    }

    /// Cover keys for a playlist: its own saved cover first, then up to four
    /// fresh YouTube entry covers or library song covers for a mosaic.
    fn playlist_cover_keys(&self, p: &Playlist) -> Vec<String> {
        if p.liked {
            return vec!["liked".to_string()];
        }
        if !p.cover.trim().is_empty() {
            return vec![format!("playlist:{}", p.cover.trim())];
        }
        if let Some(state) = self.linked_playlists.get(&p.name) {
            if !state.entries.is_empty() {
                let mut keys: Vec<String> = Vec::new();
                for entry in &state.entries {
                    let thumb = if !entry.thumbnail.trim().is_empty() {
                        entry.thumbnail.trim().to_string()
                    } else if StreamVideo::is_video_id(&entry.video_id) {
                        format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", entry.video_id)
                    } else {
                        continue;
                    };
                    let key = format!("url:{thumb}");
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                    if keys.len() >= 4 {
                        break;
                    }
                }
                if !keys.is_empty() {
                    return keys;
                }
            }
            if !state.cover_url.trim().is_empty() {
                return vec![format!("url:{}", state.cover_url.trim())];
            }
        }
        let mut keys: Vec<String> = Vec::new();
        for id in &p.track_ids {
            if self.tracks.iter().any(|t| &t.id == id && t.has_cover) {
                let key = format!("track:{id}");
                if !keys.contains(&key) {
                    keys.push(key);
                }
                if keys.len() >= 4 {
                    break;
                }
            }
        }
        if keys.is_empty() {
            keys.extend(self.playlist_cover_track(p).map(|id| format!("track:{id}")));
        }
        keys
    }

    /// Cover key for a playlist row or header. The saved playlist cover wins;
    /// without one the UI draws a mosaic of up to four song covers.
    pub fn playlist_cover_key(&self, p: &Playlist) -> Option<String> {
        let keys = self.playlist_cover_keys(p);
        match keys.len() {
            0 => None,
            1 => Some(keys[0].clone()),
            _ => Some(format!("mosaic:{}", keys.join("|"))),
        }
    }

    /// How many upcoming songs the settings ask us to preload.
    pub fn preload_count(&self) -> usize {
        (self.store.settings.preload_songs as usize).min(20)
    }

    /// Resolves and prefetches the next songs in the queue, up to the setting.
    /// When the queue is offline or already playing on demand, even unknown
    /// upcoming songs are searched so they can be cached before they play.
    pub fn prefetch_up_next(&mut self, ctx: &Context) {
        let n = self.preload_count();
        if n == 0 {
            return;
        }
        let offline = self.server_offline;
        let current_on_demand = self
            .player
            .current()
            .map(|it| {
                let local = it.track.id.starts_with("local:")
                    || self.local_path_for_track(&it.track.id).is_some();
                !local && (offline || it.track.id.starts_with("remote:") || it.video_id.is_some())
            })
            .unwrap_or(false);
        let upcoming: Vec<QueueItem> = self.player.up_next().into_iter().take(n).map(|(_, it)| it.clone()).collect();
        for item in upcoming {
            if item.track.id.starts_with("local:") || self.local_path_for_track(&item.track.id).is_some() {
                continue;
            }
            if let Some(video) = item.video_id.clone() {
                crate::player::remote::prefetch(&video);
            } else if offline || current_on_demand {
                self.start_auto_resolve(ctx, &item.track);
            }
        }
    }

    pub fn play_remote(&mut self, ctx: &Context, songs: Vec<RemoteSong>, index: usize) {
        if songs.is_empty() {
            return;
        }
        let index = index.min(songs.len() - 1);
        let items: Vec<QueueItem> = songs
            .iter()
            .map(|s| {
                let video = StreamVideo::video_id_of(s);
                QueueItem {
                    track: remote_to_track(s),
                    queued: false,
                    video_id: video,
                    cover_url: if s.cover_url.trim().is_empty() { None } else { Some(s.cover_url.clone()) },
                }
            })
            .collect();
        self.player.play_items(items, index, PlaybackContext { kind: PlaybackContextType::Songs, ref_id: String::new(), title: String::new() }, false);
        self.last_audio_token = u64::MAX;
        // The current song needs a video id to play. Resolve it when missing.
        if StreamVideo::video_id_of(&songs[index]).is_none() {
            self.resolve_stream(ctx, songs[index].clone());
        }
        // Resolve and preload the next songs, up to the setting.
        self.prefetch_up_next(ctx);
        ctx.request_repaint();
    }

    pub fn resolve_stream(&mut self, ctx: &Context, song: RemoteSong) {
        let track = remote_to_track(&song);
        self.resolve_track_video(ctx, track);
    }

    /// Resolves one track to a YouTube video on this computer and prefetches
    /// it. Works without the server: the code or artist/title search is used
    /// by the bundled helper; a server search is only a fallback.
    pub fn resolve_track_video(&mut self, ctx: &Context, track: Track) {
        let track_id = track.id.clone();
        if self.remote_resolving.contains(&track_id) {
            return;
        }
        let explicit = self.video_hint_for_track(&track);
        let queries = self.youtube_queries_for_track(&track);
        if explicit.is_none() && queries.is_empty() {
            return;
        }
        self.remote_resolving.push(track_id.clone());
        let session = if self.store.settings.simulate_server_down { None } else { self.session.clone() };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let search_track = track.clone();
        std::thread::spawn(move || {
            let mut found: Option<(String, Option<crate::player::remote::YoutubeCandidate>)> =
                explicit.map(|id| (id, None));
            if found.is_none() {
                for query in &queries {
                    if query.trim().is_empty() {
                        continue;
                    }
                    if let Ok(rows) = crate::player::remote::search_candidates(query, 10) {
                        if let Some(hit) = crate::player::remote::pick_youtube_match(&search_track, &rows) {
                            found = Some((hit.video_id.clone(), Some(hit)));
                            break;
                        }
                    }
                }
            }
            if found.is_none() {
                if let Some(session) = session.as_ref() {
                    let api = Api::new(http, session.base_url.clone(), Some(session.token.clone()))
                        .with_web_cookie(&session.web_cookie);
                    for query in &queries {
                        if query.trim().is_empty() {
                            continue;
                        }
                        if let Ok(hits) = api.search_songs(query) {
                            if let Some(id) = hits.iter().find_map(StreamVideo::video_id_of) {
                                found = Some((id, None));
                                break;
                            }
                        }
                    }
                }
            }
            match found {
                Some((video_id, candidate)) => {
                    crate::player::remote::prefetch(&video_id);
                    let _ = tx.send(Msg::StreamReady { track_id, video_id, candidate });
                }
                None => {
                    let _ = tx.send(Msg::StreamFailed {
                        track_id,
                        error: "No YouTube song was found for this track.".into(),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    /// Open the Similar page for one artist and track.
    /// Adds remote songs to the end of the queue (played with the local helper).
    pub fn enqueue_remote(&mut self, songs: &[RemoteSong]) {
        let n = songs.len();
        for s in songs {
            let video = StreamVideo::video_id_of(s);
            self.player.add_to_queue(remote_to_track(s));
            // Keep the video id next to the queued track so playback needs no lookup.
            if let Some(last) = self.player.items.last_mut() {
                last.video_id = video;
                last.cover_url = if s.cover_url.trim().is_empty() { None } else { Some(s.cover_url.clone()) };
            }
        }
        self.toast(format!("Added {n} songs to the queue"));
    }

    fn ensure_library_keys(&mut self) {
        if matches!(&self.library_keys, Some((v, _)) if *v == self.data_version) {
            return;
        }
        let norm = |s: &str| TextSearch::normalize(s);
        let mut keys = LibraryKeys::default();
        for t in &self.tracks {
            let mut names = vec![norm(&t.display_artist())];
            for a in &t.artists {
                for part in LibraryKeys::split_artists(a) {
                    if !part.is_empty() && !names.contains(&part) {
                        names.push(part);
                    }
                }
            }
            for part in LibraryKeys::split_artists(&t.display_artist()) {
                if !part.is_empty() && !names.contains(&part) {
                    names.push(part);
                }
            }
            keys.songs.entry(norm(&t.display_title())).or_default().extend(names.clone());
            if !t.album.is_empty() {
                keys.albums.entry(norm(&t.album)).or_default().extend(names);
            }
        }
        for a in &self.albums {
            let mut names = vec![norm(&a.artist)];
            for part in LibraryKeys::split_artists(&a.artist) {
                if !part.is_empty() && !names.contains(&part) {
                    names.push(part);
                }
            }
            keys.albums.entry(norm(&a.title)).or_default().extend(names);
        }
        for a in &self.artists {
            for part in LibraryKeys::split_artists(&a.name) {
                if !part.is_empty() {
                    keys.artists.insert(part);
                }
            }
        }
        self.library_keys = Some((self.data_version, keys));
    }

    pub fn library_snapshot(&mut self) -> LibraryKeys {
        self.ensure_library_keys();
        self.library_keys.as_ref().map(|(_, k)| k.clone()).unwrap_or_default()
    }

    /// True when a remote song is already in the local library.
    pub fn in_library_song(&mut self, song: &RemoteSong) -> bool {
        self.ensure_library_keys();
        self.library_keys.as_ref().map(|(_, k)| k.has_song(song)).unwrap_or(false)
    }

    /// The songs of a remote album that are not in the library yet.
    pub fn missing_songs(&mut self, songs: &[RemoteSong]) -> Vec<RemoteSong> {
        self.ensure_library_keys();
        let keys = self.library_keys.as_ref().map(|(_, k)| k.clone()).unwrap_or_default();
        songs.iter().filter(|s| !keys.has_song(s)).cloned().collect()
    }

    /// True when every song of the album is in the library.
    pub fn album_tracks_complete(&mut self, tracks: &[RemoteSong]) -> bool {
        !tracks.is_empty() && self.missing_songs(tracks).is_empty()
    }

    /// True when the local library has an album with this title and artist.
    pub fn in_library_album(&mut self, album: &RemoteAlbum) -> bool {
        self.ensure_library_keys();
        self.library_keys
            .as_ref()
            .map(|(_, k)| k.has_album(&album.title, &album.artist))
            .unwrap_or(false)
    }

    /// True when a remote artist is already in the local library.
    pub fn in_library_artist(&mut self, name: &str) -> bool {
        self.ensure_library_keys();
        self.library_keys.as_ref().map(|(_, k)| k.has_artist(name)).unwrap_or(false)
    }

    /// True only when every song of the album is known to be in the library.
    /// For a Deezer album card, checks the track list in the background once
    /// and remembers the answer. Until then it returns false.
    pub fn album_card_complete(&mut self, ctx: &Context, album: &RemoteAlbum) -> bool {
        let key = album.page_key();
        if let Some(done) = self.album_checks.get(&key) {
            return *done;
        }
        if !key.chars().all(|c| c.is_ascii_digit()) || key.is_empty() {
            return false;
        }
        self.ensure_library_keys();
        let candidate = self
            .library_keys
            .as_ref()
            .map(|(_, k)| k.has_album_title(&album.title))
            .unwrap_or(false);
        if !candidate {
            self.album_checks.insert(key, false);
            return false;
        }
        if !self.album_checks_pending.insert(key.clone()) {
            return false;
        }
        let keys = self.library_snapshot();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let id = key.clone();
        std::thread::spawn(move || {
            let complete = match network::direct::deezer_album_tracks(&id) {
                Ok(tracks) => !tracks.is_empty() && tracks.iter().all(|s| keys.has_song(s)),
                Err(_) => false,
            };
            let _ = tx.send(Msg::AlbumChecked { key: id, complete });
            ctx.request_repaint();
        });
        false
    }

    // ---------- Stats (with a disk cache that works offline) ----------

    /// Load stats for one period. A cached copy is shown at once; the server
    /// answer updates it when the signed-in browser cookie works.
    pub fn load_stats(&mut self, ctx: &Context, days: u32, force: bool) {
        if self.stats.loading {
            return;
        }
        self.stats.days = days;
        self.stats.error = None;
        let cache_path = cache_file(&format!("stats_{days}.json"));
        let cached = if force {
            None
        } else {
            cache_path
                .as_ref()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        };
        if let Some(value) = cached {
            if !force {
                self.stats.data = Some(value);
                self.stats.from_cache = true;
            }
        } else if !force && self.stats.data.is_some() {
            // Keep the last answer until the new period arrives.
            self.stats.data = None;
            self.stats.from_cache = false;
        }
        if self.store.settings.simulate_server_down || self.server_offline {
            if self.stats.data.is_none() {
                self.stats.error = Some("The server is offline and no saved stats are on this computer yet.".into());
            }
            ctx.request_repaint();
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if session.web_cookie.trim().is_empty() {
            if self.stats.data.is_none() {
                self.stats.error = Some("Stats need a signed-in browser session. Sign in again with your password.".into());
            }
            return;
        }
        self.stats.loading = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), None).with_web_cookie(&session.web_cookie);
            let result = api.stats(days).map_err(|e| e.message());
            if let Ok(value) = &result {
                if let Some(p) = cache_file(&format!("stats_{days}.json")) {
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(p, value.to_string());
                }
            }
            let _ = tx.send(Msg::Stats { days, result });
            ctx.request_repaint();
        });
    }

    pub fn load_stats_force(&mut self, ctx: &Context) {
        let days = self.stats.days;
        self.load_stats(ctx, days, true);
    }

    /// Load one year recap. Like the Stats page, the saved answer shows at once
    /// and the server answer replaces it when the browser session works.
    pub fn load_year_stats(&mut self, ctx: &Context, year: i32, force: bool) {
        if self.recap.year != Some(year) {
            self.recap.year = Some(year);
            self.recap.data = None;
            self.recap.error = None;
            self.recap.from_cache = false;
            self.recap.loading = false;
            self.recap.share_key = None;
            self.recap.share_failed_key = None;
            self.recap.share_png = None;
            self.recap.share_tex = None;
            self.recap.share_art = None;
            self.recap.share_art_for = None;
            self.recap.share_art_loading = false;
        }
        if self.recap.loading {
            return;
        }
        self.recap.error = None;
        let cache_path = cache_file(&format!("stats_year_{year}.json"));
        let cached = if force {
            None
        } else {
            cache_path
                .as_ref()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        };
        if let Some(value) = cached {
            if !force {
                self.recap.data = Some(value);
                self.recap.from_cache = true;
            }
        } else if !force {
            self.recap.data = None;
            self.recap.from_cache = false;
        }
        if self.store.settings.simulate_server_down || self.server_offline {
            if self.recap.data.is_none() {
                self.recap.error = Some("The server is offline and no saved year recap is on this computer yet.".into());
            }
            ctx.request_repaint();
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if session.web_cookie.trim().is_empty() {
            if self.recap.data.is_none() {
                self.recap.error = Some("Stats need a signed-in browser session. Sign in again with your password.".into());
            }
            return;
        }
        self.recap.loading = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), None).with_web_cookie(&session.web_cookie);
            let result = api.year_stats(year).map_err(|e| e.message());
            if let Ok(value) = &result {
                if let Some(p) = cache_file(&format!("stats_year_{year}.json")) {
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(p, value.to_string());
                }
            }
            let _ = tx.send(Msg::StatsYear { year, result });
            ctx.request_repaint();
        });
    }

    pub fn load_year_stats_force(&mut self, ctx: &Context) {
        let Some(year) = self.recap.year else { return };
        self.load_year_stats(ctx, year, true);
    }

    /// Fetch the top artist art for the share card, from the cover cache or server.
    pub fn request_recap_art(&mut self, ctx: &Context, year: i32, cover_file: &str) {
        let file = cover_file.trim().to_string();
        if file.is_empty() {
            if self.recap.share_art_for.is_some() {
                self.recap.share_art_for = None;
                self.recap.share_art = None;
                self.recap.share_art_loading = false;
            }
            return;
        }
        if self.recap.share_art_for.as_ref().map(|(y, f)| *y == year && f == &file).unwrap_or(false)
            && (self.recap.share_art.is_some() || self.recap.share_art_loading)
        {
            return;
        }
        self.recap.share_art_for = Some((year, file.clone()));
        self.recap.share_art = None;
        self.recap.share_art_loading = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let session = self.session.clone();
        let blocked = self.store.settings.simulate_server_down || self.server_offline;
        let key = format!("coverfile:{file}");
        let base_url = session.as_ref().map(|s| s.base_url.clone()).unwrap_or_default();
        let cache_path = cover_cache_path(&key, &base_url);
        std::thread::spawn(move || {
            let mut bytes = cache_path.as_ref().and_then(|p| std::fs::read(p).ok()).filter(|b| !b.is_empty());
            if bytes.is_none() && !blocked {
                if let Some(s) = session {
                    let api = Api::new(http.clone(), s.base_url.clone(), None);
                    let url = api.file_cover_url(&file, Some(600));
                    if let Ok(b) = http.get_bytes(&url, Some(&s.token)) {
                        if !b.is_empty() {
                            if let Some(p) = &cache_path {
                                if let Some(parent) = p.parent() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                                let _ = std::fs::write(p, &b);
                            }
                            bytes = Some(b);
                        }
                    }
                }
            }
            let _ = tx.send(Msg::RecapArt { year, file, result: bytes });
            ctx.request_repaint();
        });
    }

    /// Save the year share image to the Pictures folder (or home).
    pub fn save_recap_image(&mut self, year: i32, png: &[u8]) {
        let dir = directories::UserDirs::new()
            .and_then(|u| u.picture_dir().map(|p| p.to_path_buf()).or_else(|| Some(u.home_dir().to_path_buf())))
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!("downtify-{year}.png"));
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, png));
        match result {
            Ok(()) => self.toast(format!("Saved to {}", path.display())),
            Err(e) => self.toast(format!("Could not save the image: {e}")),
        }
    }

    /// Copy the year share image to the clipboard, the desktop share action.
    pub fn copy_recap_image(&mut self, png: &[u8]) {
        let result = (|| -> Result<(), String> {
            let img = image::load_from_memory(png).map_err(|e| e.to_string())?;
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
            cb.set_image(arboard::ImageData {
                width: w as usize,
                height: h as usize,
                bytes: std::borrow::Cow::Owned(rgba.into_raw()),
            })
            .map_err(|e| e.to_string())
        })();
        match result {
            Ok(()) => self.toast("Image copied. Paste it in a chat or post."),
            Err(_) => self.toast("Couldn't share the image."),
        }
    }

    /// Cache a year recap in the background, so it can still be read offline.
    pub fn prefetch_year_stats_cache(&self, http: Http, year: i32) {
        let Some(session) = self.session.clone() else { return };
        if session.web_cookie.trim().is_empty() {
            return;
        }
        let Some(path) = cache_file(&format!("stats_year_{year}.json")) else { return };
        if path.is_file() {
            return;
        }
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), None).with_web_cookie(&session.web_cookie);
            if let Ok(value) = api.year_stats(year) {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, value.to_string());
            }
        });
    }

    /// `DELETE /api/stats/listens`: forget the account's play history.
    pub fn clear_stats(&mut self, ctx: &Context) {
        if self.stats.clearing {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if session.web_cookie.trim().is_empty() {
            self.toast("Stats need a signed-in browser session.");
            return;
        }
        self.stats.clearing = true;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), None).with_web_cookie(&session.web_cookie);
            let result = api.clear_stats().map(|_| ()).map_err(|e| e.message());
            let _ = tx.send(Msg::StatsCleared(result));
            ctx.request_repaint();
        });
    }

    // ---------- Discover (client-side via Deezer) ----------

    pub fn record_discover_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        if self.store.discover_searches.first().map(|s| s == query).unwrap_or(false) {
            return;
        }
        self.store.discover_searches.retain(|s| s != query);
        self.store.discover_searches.insert(0, query.to_string());
        self.store.discover_searches.truncate(10);
        self.store.save();
    }

    pub fn clear_discover_searches(&mut self) {
        if self.store.discover_searches.is_empty() {
            return;
        }
        self.store.discover_searches.clear();
        self.store.save();
    }

    /// Run a Discover finder search directly against Deezer on this computer.
    pub fn discover_search(&mut self, ctx: &Context, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.discover.input = query.clone();
        self.discover.active = query.clone();
        self.discover.filter = 0;
        self.discover.loading = true;
        self.discover.error = None;
        self.discover.songs.clear();
        self.discover.albums.clear();
        self.discover.artists.clear();
        self.record_discover_search(&query);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(Vec<RemoteSong>, Vec<RemoteAlbum>, Vec<ChartArtist>), String> {
                let (songs, albums) = network::direct::search_direct(&query, true)?;
                let artists = network::direct::deezer_search_artists(&query, 12).unwrap_or_default();
                Ok((songs, albums, artists))
            })();
            let _ = tx.send(Msg::DiscoverSearch { query, result });
            ctx.request_repaint();
        });
    }

    /// Clear the finder query and return to local Discover suggestions.
    pub fn clear_discover_search(&mut self, ctx: &Context) {
        self.discover.input.clear();
        self.discover.active.clear();
        self.discover.error = None;
        self.discover.loading = false;
        self.discover.songs.clear();
        self.discover.albums.clear();
        self.discover.artists.clear();
        self.ensure_discover_suggestions(ctx);
    }

    pub fn ensure_discover_suggestions(&mut self, ctx: &Context) {
        if self.discover.suggestions_loading {
            return;
        }
        let fresh = self.discover.suggestions_for == Some(self.data_version)
            && self.discover.suggestions_loaded_at.map(|t| t.elapsed().as_secs() < 600).unwrap_or(false);
        if fresh {
            return;
        }
        self.load_discover_suggestions(ctx);
    }

    pub fn load_discover_suggestions(&mut self, ctx: &Context) {
        if self.discover.suggestions_loading {
            return;
        }
        self.discover.suggestions_generation = self.discover.suggestions_generation.wrapping_add(1);
        let generation = self.discover.suggestions_generation;
        self.discover.suggestions_loading = true;
        self.discover.suggestions_error = None;
        let mut sorted: Vec<(usize, String)> = self
            .artists
            .iter()
            .map(|a| (a.tracks.len(), a.name.clone()))
            .filter(|(_, n)| !n.trim().is_empty())
            .collect();
        sorted.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
        let seeds: Vec<String> = sorted.into_iter().take(6).map(|(_, n)| n).collect();
        let seen_artists: Vec<String> = self.artists.iter().map(|a| a.name.clone()).collect();
        let seen_albums: Vec<(String, String)> = self
            .albums
            .iter()
            .map(|a| (a.artist.clone(), a.title.clone()))
            .collect();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = if seeds.is_empty() {
                Ok((Vec::new(), Vec::new(), false))
            } else {
                network::direct::deezer_discover_suggestions(&seeds, &seen_artists, &seen_albums)
            };
            let _ = tx.send(Msg::DiscoverSuggestions { generation, result });
            ctx.request_repaint();
        });
    }

    // ---------- Podcasts ----------

    pub fn load_podcasts(&mut self, ctx: &Context, force: bool) {
        if self.podcasts.loading || (self.podcasts.loaded && !force) {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.podcasts.loading = true;
        self.podcasts.error = None;
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_shows().map_err(|e| e.message());
            let _ = tx.send(Msg::Podcasts(result));
            ctx.request_repaint();
        });
    }

    pub fn podcast_search(&mut self, ctx: &Context) {
        let query = self.podcasts.query.trim().to_string();
        if query.is_empty() || self.podcasts.searching {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.podcasts.searching = true;
        self.podcasts.search_error = None;
        self.podcasts.results.clear();
        self.podcasts.resolved = None;
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_search(&query).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastSearch(result));
            ctx.request_repaint();
        });
    }

    pub fn podcast_resolve(&mut self, ctx: &Context, url: String) {
        let url = url.trim().to_string();
        if url.is_empty() || self.podcasts.resolving {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.podcasts.resolving = true;
        self.podcasts.resolve_error = None;
        self.podcasts.resolved = None;
        self.podcasts.results.clear();
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_resolve(&url).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastResolve(result));
            ctx.request_repaint();
        });
    }

    pub fn podcast_subscribe(&mut self, ctx: &Context) {
        let Some(resolved) = self.podcasts.resolved.clone() else {
            return;
        };
        let Some(show) = resolved.get("show") else {
            return;
        };
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.podcasts.subscribing {
            return;
        }
        self.podcasts.subscribing = true;
        self.podcasts.resolve_error = None;
        let body = serde_json::json!({
            "feed_url": show.get("feed_url").and_then(|v| v.as_str()).unwrap_or(""),
            "name": show.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            "author": show.get("author").and_then(|v| v.as_str()).unwrap_or(""),
            "description": show.get("description").and_then(|v| v.as_str()).unwrap_or(""),
            "artwork_url": show.get("artwork_url").and_then(|v| v.as_str()).unwrap_or(""),
            "source_url": show.get("source_url").and_then(|v| v.as_str()).unwrap_or(""),
            "retention": self.podcasts.retention,
            "interval_minutes": self.podcasts.interval,
        });
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_subscribe(&body).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastSubscribed(result));
            ctx.request_repaint();
        });
    }

    pub fn load_podcast_show(&mut self, ctx: &Context, id: i64, force: bool) {
        if self.podcasts.detail_loading && self.podcasts.detail_id == Some(id) {
            return;
        }
        if !force && self.podcasts.detail_id == Some(id) && self.podcasts.show_detail.is_some() {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.podcasts.detail_id != Some(id) {
            self.podcasts.show_detail = None;
            self.podcasts.episodes.clear();
            self.podcasts.playing_episode = None;
        }
        self.podcasts.detail_id = Some(id);
        self.podcasts.detail_loading = true;
        self.podcasts.detail_error = None;
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token.clone()));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_episodes(id).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastShow { id, result });
            ctx.request_repaint();
        });
    }

    fn podcast_episode_action(&mut self, ctx: &Context, show_id: i64, id: i64, what: &'static str, work: impl FnOnce(&Api) -> Result<Value, String> + Send + 'static) {
        if !self.podcasts.episode_busy.insert(id) {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work(&api);
            let _ = tx.send(Msg::PodcastEpisodeAction { show_id, id, what, result });
            ctx.request_repaint();
        });
    }

    pub fn podcast_download_episode(&mut self, ctx: &Context, show_id: i64, id: i64) {
        self.podcast_episode_action(ctx, show_id, id, "download", move |api| {
            api.podcast_download_episode(id).map_err(|e| e.message())
        });
    }

    pub fn podcast_delete_episode(&mut self, ctx: &Context, show_id: i64, id: i64) {
        self.podcast_episode_action(ctx, show_id, id, "delete", move |api| {
            api.podcast_delete_episode(id).map_err(|e| e.message())?;
            Ok(Value::Null)
        });
    }

    pub fn podcast_set_played(&mut self, ctx: &Context, show_id: i64, id: i64, played: bool) {
        self.podcast_episode_action(ctx, show_id, id, "played", move |api| {
            api.podcast_playback(id, &serde_json::json!({ "played": played }))
                .map_err(|e| e.message())
        });
    }

    pub fn podcast_update_show(&mut self, ctx: &Context, id: i64, body: Value) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.podcasts.show_busy {
            return;
        }
        self.podcasts.show_busy = true;
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_update_show(id, &body).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastShowUpdated { id, result });
            ctx.request_repaint();
        });
    }

    pub fn podcast_unsubscribe(&mut self, ctx: &Context, id: i64, keep_files: bool) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.podcasts.show_busy {
            return;
        }
        self.podcasts.show_busy = true;
        let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.podcast_delete_show(id, keep_files).map_err(|e| e.message());
            let _ = tx.send(Msg::PodcastUnsubscribed { id, result });
            ctx.request_repaint();
        });
    }

    /// Play or pause a downloaded podcast episode through the server's media route.
    pub fn play_podcast_episode(&mut self, ctx: &Context, show_id: i64, episode: &Value) {
        let ep_id = episode.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        if ep_id == 0 {
            return;
        }
        if self.podcasts.playing_episode == Some(ep_id) {
            self.stop_podcast_playback(ctx, episode);
            return;
        }
        let filename = episode.get("filename").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if filename.trim().is_empty() {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        if self.player.playing {
            self.player.pause();
        }
        let api = Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()));
        let url = api.media_url(&filename);
        let resume = episode.get("position_seconds").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let start_ms = if resume > 5.0 { (resume * 1000.0) as i64 } else { 0 };
        match self.audio.play(&url, Some(&session.token), start_ms, self.player.volume, None, None) {
            Ok(()) => {
                self.podcasts.playing_episode = Some(ep_id);
                self.podcast_play_started_ms = start_ms;
                let ctx = ctx.clone();
                ctx.request_repaint();
                let _ = show_id;
            }
            Err(e) => self.toast(format!("Could not play the episode: {e}")),
        }
    }

    fn stop_podcast_playback(&mut self, ctx: &Context, episode: &Value) {
        let ep_id = episode.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let elapsed = self.audio.playback_elapsed_ms().unwrap_or(0);
        let pos_ms = self.podcast_play_started_ms + elapsed;
        let dur = episode.get("duration_seconds").and_then(|v| v.as_f64()).unwrap_or(0.0) * 1000.0;
        let played = dur > 0.0 && pos_ms as f64 >= dur - 3000.0;
        self.audio.stop();
        self.podcasts.playing_episode = None;
        self.podcast_play_started_ms = 0;
        if ep_id > 0 {
            if let Some(session) = self.session.clone() {
                let api = Api::new(self.http.clone(), session.base_url, Some(session.token));
                let body = serde_json::json!({
                    "position_seconds": (pos_ms.max(0) as f64 / 1000.0).round() as i64,
                    "played": played
                });
                std::thread::spawn(move || {
                    let _ = api.podcast_playback(ep_id, &body);
                });
            }
        }
        ctx.request_repaint();
    }

    /// Remember a Search page query (newest first, no duplicates, at most 10).
    pub fn record_search(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() || CatalogLinks::is_link(query) {
            return;
        }
        if self.store.recent_searches.first().map(|s| s == query).unwrap_or(false) {
            return;
        }
        self.store.recent_searches.retain(|s| s != query);
        self.store.recent_searches.insert(0, query.to_string());
        self.store.recent_searches.truncate(10);
        self.store.save();
    }

    pub fn clear_recent_searches(&mut self) {
        if self.store.recent_searches.is_empty() {
            return;
        }
        self.store.recent_searches.clear();
        self.store.save();
    }

    /// Run one saved recent search from a Search page chip.
    pub fn search_recent(&mut self, query: String) {
        self.search.query = query.clone();
        self.search.filter = SearchFilter::All;
        self.search.server_query.clear();
        self.search.server_pending = false;
        self.search.server_result = None;
        self.search.link_result = None;
        self.search.is_link = false;
        self.last_server_search_input = Instant::now();
        self.go_top(Route::Search);
        self.record_search(&query);
    }

    pub fn open_similar(&mut self, ctx: &Context, artist: String, title: String) {
        self.similar_artist = artist;
        self.similar_title = title;
        self.similar_result = None;
        self.similar_error = None;
        self.similar_for.clear();
        self.go_top(Route::Similar);
        self.load_similar(ctx, self.similar_artist.clone(), self.similar_title.clone());
    }

    fn spawn_queue_action(&self, ctx: &Context, ok_msg: &'static str, work: impl FnOnce(&Api) -> Result<(), String> + Send + 'static) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let api = Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work(&api).map(|_| ok_msg.to_string());
            let _ = tx.send(Msg::QueueAction(result));
            ctx.request_repaint();
        });
    }

    /// Remove one job from the server queue.
    pub fn queue_remove(&mut self, ctx: &Context, song_id: String) {
        self.spawn_queue_action(ctx, "Removed from the queue", move |api| {
            api.remove_queue_item(&song_id).map_err(|e| e.message())
        });
    }

    /// Clear the finished jobs on the server.
    pub fn queue_clear_completed(&mut self, ctx: &Context) {
        self.spawn_queue_action(ctx, "Cleared the finished jobs", move |api| {
            api.clear_queue_completed().map_err(|e| e.message())
        });
    }

    /// Clear the whole server queue.
    pub fn queue_clear_all(&mut self, ctx: &Context) {
        self.spawn_queue_action(ctx, "Cleared the queue", move |api| {
            api.clear_queue().map_err(|e| e.message())
        });
    }

    /// Queue every failed job again.
    pub fn queue_retry_failed(&mut self, ctx: &Context, raws: Vec<String>) {
        self.spawn_queue_action(ctx, "Queued the failed jobs again", move |api| {
            let mut last_err = None;
            for raw in &raws {
                if let Err(e) = api.retry_download(raw) {
                    last_err = Some(e.message());
                }
            }
            match last_err {
                Some(e) if raws.len() == 1 => Err(e),
                Some(e) if raws.iter().all(|r| api.retry_download(r).is_err()) => Err(e),
                _ => Ok(()),
            }
        });
    }

    /// Stop playback and close the mini player.
    pub fn close_player(&mut self) {
        self.audio.stop();
        self.audio_started_item = None;
        self.player.close();
        self.save();
    }

    pub fn queue_has_active(&self) -> bool {
        self.queue_jobs.iter().any(|j| j.status.is_active())
    }

    fn queue_poll_interval(&self) -> Duration {
        if self.queue_has_active() {
            Duration::from_millis(1200)
        } else {
            Duration::from_secs(5)
        }
    }

    /// Load the server's download queue (`GET /api/queue`) on a worker thread.
    /// Without `force`, repeat loads are limited by the poll interval so
    /// progress updates do not wait for a full library sync.
    pub fn refresh_queue(&mut self, ctx: &Context, force: bool) {
        if self.store.settings.simulate_server_down {
            return;
        }
        if self.queue_loading {
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
        let interval = self.queue_poll_interval();
        let elapsed = self.last_queue_poll.map(|t| t.elapsed()).unwrap_or(interval);
        if self.queue_loaded && !force && elapsed < interval {
            ctx.request_repaint_after((interval - elapsed).max(Duration::from_millis(100)));
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.queue_loading = true;
        self.last_queue_poll = Some(Instant::now());
        let api = Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = api.queue().map_err(|e| e.message());
            let _ = tx.send(Msg::ServerQueue(result));
            ctx.request_repaint();
        });
    }

    /// Poll the server queue on its own timer while jobs are active or while
    /// the Queue page is open. This is not part of library sync.
    pub fn tick_queue(&mut self, ctx: &Context) {
        if self.session.is_none() || self.store.settings.simulate_server_down {
            return;
        }
        if self.queue_loading {
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
        let on_queue = matches!(self.route, Route::Queue)
            || (matches!(self.route, Route::NowPlaying) && self.now_playing_tab == NowPlayingTab::Queue);
        if !self.queue_has_active() && !on_queue {
            return;
        }
        self.refresh_queue(ctx, false);
    }

    /// Load the global Discover chart. A disk copy is shown at once; it is
    /// refreshed in the background when it is older than ten minutes.
    pub fn load_chart(&mut self, ctx: &Context) {
        self.load_chart_inner(ctx, false);
    }

    /// Load the chart now and skip the cache age check.
    pub fn load_chart_force(&mut self, ctx: &Context) {
        self.load_chart_inner(ctx, true);
    }

    fn load_chart_inner(&mut self, ctx: &Context, force: bool) {
        if self.chart_loading {
            return;
        }
        self.chart_loading = true;
        self.chart_error = None;
        let session = self.session.clone();
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            const CHART_TTL_SECS: u64 = 600;
            let path = cache_file("chart.json");
            let mut cached_page: Option<ChartPage> = None;
            if let Some(p) = &path {
                if let Ok(raw) = std::fs::read_to_string(p) {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let page = network::catalog_json::chart(&value);
                        if !page.tracks.is_empty() || !page.albums.is_empty() {
                            let age = std::fs::metadata(p)
                                .ok()
                                .and_then(|m| m.modified().ok())
                                .and_then(|m| m.elapsed().ok())
                                .map(|d| d.as_secs())
                                .unwrap_or(u64::MAX);
                            if !force {
                                // Show the cached chart right away, even when old.
                                let _ = tx.send(Msg::Chart(Ok(page.clone())));
                                ctx.request_repaint();
                                if age < CHART_TTL_SECS {
                                    return;
                                }
                            }
                            cached_page = Some(page);
                        }
                    }
                }
            }
            // Fetch the chart directly from Deezer on this computer. Fall back
            // to the server endpoint when Deezer cannot be reached or refuses.
            let started = std::time::Instant::now();
            let mut source = "deezer";
            let fetched = network::direct::deezer_chart_value(25).or_else(|e| {
                if let Some(session) = session.as_ref() {
                    source = "server";
                    let api = Api::new(http.clone(), session.base_url.clone(), Some(session.token.clone()));
                    api.chart_value(25).map_err(|err| err.message())
                } else {
                    Err(e)
                }
            });
            if crate::perf_enabled() {
                eprintln!("[perf] chart ({source}) took {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            }
            let result = match fetched {
                Ok(value) => {
                    if let Some(p) = &path {
                        if let Some(parent) = p.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(p, value.to_string());
                    }
                    Ok(network::catalog_json::chart(&value))
                }
                Err(e) => {
                    if let Some(page) = cached_page {
                        let _ = tx.send(Msg::Chart(Ok(page)));
                        ctx.request_repaint();
                        return;
                    }
                    Err(e)
                }
            };
            let _ = tx.send(Msg::Chart(result));
            ctx.request_repaint();
        });
    }

    // ---------- remote artist and album pages ----------

    /// Opens an artist page. `id_or_name` is a Deezer id or a plain name.
    pub fn open_remote_artist(&mut self, ctx: &Context, id_or_name: &str) {
        let key = if id_or_name.chars().all(|c| c.is_ascii_digit()) && !id_or_name.is_empty() {
            id_or_name.to_string()
        } else {
            format!("name:{}", id_or_name.trim())
        };
        self.push(Route::RemoteArtist(key));
        self.load_remote_artist(ctx, self.route_key());
    }

    /// Opens an album page by Deezer id, by album link, or by artist + title.
    pub fn open_remote_album(&mut self, ctx: &Context, key: String) {
        self.push(Route::RemoteAlbum(key));
        self.load_remote_album(ctx, self.route_key());
    }

    fn route_key(&self) -> String {
        match &self.route {
            Route::RemoteArtist(k) | Route::RemoteAlbum(k) => k.clone(),
            _ => String::new(),
        }
    }

    /// Called by the artist page every frame; loads the page when needed.
    pub fn ensure_remote_artist(&mut self, ctx: &Context, key: &str) {
        if let Some(v) = &self.remote_artist {
            if v.key == key && (v.loading || v.error.is_some() || v.loaded_at.map(|t| t.elapsed().as_secs() < 600).unwrap_or(false)) {
                return;
            }
        }
        self.load_remote_artist(ctx, key.to_string());
    }

    pub fn retry_remote_artist(&mut self, ctx: &Context, key: &str) {
        self.remote_artist = None;
        self.load_remote_artist(ctx, key.to_string());
    }

    fn load_remote_artist(&mut self, ctx: &Context, key: String) {
        if key.is_empty() {
            return;
        }
        if let Some(v) = &self.remote_artist {
            if v.key == key && v.loading {
                return;
            }
        }
        let tab = self.remote_artist.as_ref().filter(|v| v.key == key).map(|v| v.tab).unwrap_or(0);
        self.remote_artist = Some(RemoteArtistView {
            key: key.clone(),
            loading: true,
            error: None,
            data: None,
            tab,
            loaded_at: None,
        });
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let result = if key.chars().all(|c| c.is_ascii_digit()) && !key.is_empty() {
                network::direct::deezer_artist_page(&key)
            } else {
                let name = key.strip_prefix("name:").unwrap_or(&key);
                network::direct::deezer_search_artists(name, 1)
                    .and_then(|rows| rows.first().map(|a| a.id.clone()).ok_or_else(|| "No artist matched that name.".to_string()))
                    .and_then(|id| network::direct::deezer_artist_page(&id))
            };
            if crate::perf_enabled() {
                eprintln!("[perf] artist page {key:?} took {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            }
            let _ = tx.send(Msg::RemoteArtist { key, result });
            ctx.request_repaint();
        });
    }

    pub fn ensure_remote_album(&mut self, ctx: &Context, key: &str) {
        if let Some(v) = &self.remote_album {
            if v.key == key && (v.loading || v.error.is_some() || v.loaded_at.map(|t| t.elapsed().as_secs() < 600).unwrap_or(false)) {
                return;
            }
        }
        self.load_remote_album(ctx, key.to_string());
    }

    pub fn retry_remote_album(&mut self, ctx: &Context, key: &str) {
        self.remote_album = None;
        self.load_remote_album(ctx, key.to_string());
    }

    fn load_remote_album(&mut self, ctx: &Context, key: String) {
        if key.is_empty() {
            return;
        }
        if let Some(v) = &self.remote_album {
            if v.key == key && v.loading {
                return;
            }
        }
        self.remote_album = Some(RemoteAlbumView {
            key: key.clone(),
            loading: true,
            error: None,
            data: None,
            loaded_at: None,
        });
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let session = self.session.clone();
        let http = self.http.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let result = load_remote_album_work(&http, session.as_ref(), &key);
            if crate::perf_enabled() {
                eprintln!("[perf] album page {key:?} took {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            }
            let _ = tx.send(Msg::RemoteAlbum { key, result });
            ctx.request_repaint();
        });
    }

    /// Load tracks similar to artist + title (`GET /api/similar/tracks`).
    pub fn load_similar(&mut self, ctx: &Context, artist: String, title: String) {
        if self.similar_loading {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.similar_loading = true;
        self.similar_error = None;
        let api = Api::new(self.http.clone(), session.base_url.clone(), Some(session.token.clone()));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let artist_c = artist.clone();
        let title_c = title.clone();
        std::thread::spawn(move || {
            // Read the YouTube mix on this computer first; use the server when
            // the local helper cannot provide it.
            let started = std::time::Instant::now();
            let mut source = "local youtube";
            let mut local_error = String::new();
            let result = network::direct::youtube_similar(&artist_c, &title_c, 20)
                .or_else(|e| {
                    local_error = e;
                    source = "server";
                    api.similar_tracks(&artist_c, &title_c, 20).map_err(|e| e.message())
                });
            if crate::perf_enabled() {
                eprintln!(
                    "[perf] similar ({source}) took {:.0} ms{}",
                    started.elapsed().as_secs_f64() * 1000.0,
                    if local_error.is_empty() { String::new() } else { format!("; local error: {local_error}") }
                );
            }
            let _ = tx.send(Msg::Similar { artist: artist_c, title: title_c, result });
            ctx.request_repaint();
        });
    }

    /// Queues only the songs of `songs` that are not in the library yet.
    pub fn queue_missing_download(&mut self, ctx: &Context, songs: Vec<RemoteSong>, playlist_url: Option<String>, title: String) {
        let missing = self.missing_songs(&songs);
        if missing.is_empty() {
            self.toast("All songs are already in your library".to_string());
            return;
        }
        let skipped = songs.len().saturating_sub(missing.len());
        if skipped > 0 {
            self.toast(format!("{} already in your library, {} queued", skipped, missing.len()));
        }
        self.queue_remote_download(ctx, missing, playlist_url, title);
    }

    pub fn queue_remote_download(&mut self, ctx: &Context, songs: Vec<RemoteSong>, playlist_url: Option<String>, title: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if songs.is_empty() {
            return;
        }
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let result = api
                .download_batch(&songs, playlist_url.as_deref())
                .map_err(|e| e.message())
                .map(|_| {})
                .map_err(|e| e);
            let _ = tx.send(Msg::DownloadQueued(result));
            let _ = title;
            ctx.request_repaint();
        });
        self.remote_resolving.clear();
    }

    pub fn load_lyrics(&mut self, ctx: &Context, track_id: &str) {
        if let Some((id, _)) = &self.lyrics {
            if id == track_id {
                return;
            }
        }
        self.lyrics_loading = true;
        let Some(session) = self.session.clone() else {
            self.lyrics = Some((track_id.to_string(), Lyrics::default()));
            self.lyrics_loading = false;
            return;
        };
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let id = track_id.to_string();
        std::thread::spawn(move || {
            let api = Api::new(http, session.base_url.clone(), Some(session.token.clone())).with_web_cookie(&session.web_cookie);
            let lyrics = api.lyrics(&id).unwrap_or_default();
            let _ = tx.send(Msg::Lyrics { track_id: id, lyrics });
            ctx.request_repaint();
        });
    }

    // ---------- cover art ----------

    pub fn ensure_cover(&mut self, ctx: &Context, key: &str, size: f32) {
        if self.covers.contains_key(key) {
            return;
        }
        self.covers.insert(key.to_string(), CoverState::Loading);
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let key_owned = key.to_string();
        let (base_key, bucket) = match key.rsplit_once('@') {
            Some((b, suffix)) => (b, Some(suffix)),
            None => (key, None),
        };
        let bucket_size = match bucket {
            Some("150") => Some(150),
            Some("300") => Some(300),
            _ => None,
        };
        let _ = size;
        let session = self.session.clone();
        let base_url = session.as_ref().map(|s| s.base_url.clone()).unwrap_or_default();
        let blocked = self.store.settings.simulate_server_down;
        let url: Option<(String, Option<String>)> = if let Some(track_id) = base_key.strip_prefix("track:") {
            if track_id.starts_with("local:") || track_id.starts_with("remote:") || blocked {
                None
            } else if session.is_some() {
                let api = Api::new(http.clone(), base_url.clone(), None);
                Some((api.cover_url(track_id, bucket_size), session.as_ref().map(|s| s.token.clone())))
            } else {
                None
            }
        } else if let Some(pl_path) = base_key.strip_prefix("playlist:") {
            if session.is_some() && !blocked {
                let api = Api::new(http.clone(), base_url.clone(), None);
                Some((api.playlist_cover_url(pl_path), session.as_ref().map(|s| s.token.clone())))
            } else {
                None
            }
        } else if let Some(file) = base_key.strip_prefix("coverfile:") {
            if session.is_some() && !blocked {
                let api = Api::new(http.clone(), base_url.clone(), None);
                Some((api.file_cover_url(file, Some(600)), session.as_ref().map(|s| s.token.clone())))
            } else {
                None
            }
        } else if let Some(url) = base_key.strip_prefix("url:") {
            Some((url.to_string(), None))
        } else {
            None
        };
        // Local covers and direct URL covers share one cache across sessions.
        let local_audio = base_key.strip_prefix("track:").and_then(|id| self.local_path_for_track(id));
        let cache_base = if base_key.starts_with("url:") || base_key.starts_with("track:local:") {
            ""
        } else {
            base_url.as_str()
        };
        let cache_path = cover_cache_path(base_key, cache_base);
        if url.is_none() && local_audio.is_none() {
            if let Some(path) = &cache_path {
                if !path.is_file() {
                    self.covers.insert(key_owned, CoverState::Failed);
                    return;
                }
            } else {
                self.covers.insert(key_owned, CoverState::Failed);
                return;
            }
        }
        let http = http.clone();
        std::thread::spawn(move || {
            let decode = |bytes: &[u8]| -> Result<(Vec<u8>, u32, u32), ()> {
                match image::load_from_memory(bytes) {
                    Ok(img) => {
                        let rgba = img.to_rgba8();
                        let (w, h) = rgba.dimensions();
                        Ok((rgba.into_raw(), w, h))
                    }
                    Err(_) => Err(()),
                }
            };
            let save_cache = |bytes: &[u8]| {
                if let Some(path) = &cache_path {
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(path, bytes);
                    let settings = Store::load().settings;
                    let _ = crate::cache::enforce_limits(settings.cache_limit_mb, settings.stream_cache_songs);
                }
            };
            // Use the local cover cache first so the same art is not fetched twice.
            if let Some(path) = &cache_path {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Ok(decoded) = decode(&bytes) {
                        let _ = tx.send(Msg::Cover { key: key_owned, result: Ok(decoded) });
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            // Downloaded and matched local songs use their embedded or sibling cover.
            if let Some(audio) = &local_audio {
                if let Some(bytes) = crate::local::extract_cover(audio) {
                    if let Ok(decoded) = decode(&bytes) {
                        save_cache(&bytes);
                        let _ = tx.send(Msg::Cover { key: key_owned, result: Ok(decoded) });
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            let result = match url {
                Some((url, token)) => match http.get_bytes(&url, token.as_deref()) {
                    Ok(bytes) => {
                        let decoded = decode(&bytes);
                        if decoded.is_ok() {
                            save_cache(&bytes);
                        }
                        decoded
                    }
                    Err(_) => Err(()),
                },
                None => Err(()),
            };
            let _ = tx.send(Msg::Cover { key: key_owned, result });
            ctx.request_repaint();
        });
    }

    /// Fetches a large YouTube cover for an on-demand song once it starts to play.
    /// The best video thumbnail is tried first; if it is missing, a smaller one is
    /// used and its letterbox bars are removed before the center square crop.
    fn upgrade_stream_cover(&mut self, ctx: &Context, track_id: &str, video_id: &str) {
        if !StreamVideo::is_video_id(video_id) || !self.cover_upgrades.insert(track_id.to_string()) {
            return;
        }
        let already_best = self
            .player
            .items
            .iter()
            .find(|it| it.track.id == track_id)
            .map(|it| it.track.cover_url.contains("maxresdefault"))
            .unwrap_or(false);
        if already_best {
            self.cover_upgrades.remove(track_id);
            return;
        }
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let track_id = track_id.to_string();
        let video_id = video_id.to_string();
        std::thread::spawn(move || {
            let mut chosen: Option<String> = None;
            for name in ["maxresdefault", "sddefault", "hqdefault"] {
                let url = format!("https://i.ytimg.com/vi/{video_id}/{name}.jpg");
                let Ok(bytes) = http.get_bytes(&url, None) else { continue };
                let Ok(img) = image::load_from_memory(&bytes) else { continue };
                let (w, h) = (img.width(), img.height());
                if w < 400 || h < 200 {
                    continue;
                }
                let rgb = img.to_rgb8();
                let dark_row = |y: u32| -> bool {
                    (0..w).all(|x| {
                        let p = rgb.get_pixel(x, y);
                        p[0] < 10 && p[1] < 10 && p[2] < 10
                    })
                };
                let mut top = 0u32;
                while top < h / 3 && dark_row(top) {
                    top += 1;
                }
                let mut bottom = 0u32;
                while bottom < h / 3 && dark_row(h - 1 - bottom) {
                    bottom += 1;
                }
                let trimmed = if top >= 8 && bottom >= 8 && h > top + bottom + 20 {
                    let cropped = image::imageops::crop_imm(&rgb, 0, top, w, h - top - bottom).to_image();
                    let mut out = Vec::new();
                    let mut cursor = std::io::Cursor::new(&mut out);
                    if image::DynamicImage::ImageRgb8(cropped)
                        .write_to(&mut cursor, image::ImageFormat::Png)
                        .is_ok()
                    {
                        Some(out)
                    } else {
                        None
                    }
                } else {
                    None
                };
                let save_bytes = trimmed.as_deref().unwrap_or(&bytes);
                let key = format!("url:{url}");
                if let Some(path) = cover_cache_path(&key, "") {
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::write(&path, save_bytes).is_ok() {
                        let settings = Store::load().settings;
                        let _ = crate::cache::enforce_limits(settings.cache_limit_mb, settings.stream_cache_songs);
                        chosen = Some(url);
                        break;
                    }
                }
            }
            let _ = tx.send(Msg::CoverUpgraded {
                track_id,
                url: chosen.unwrap_or_default(),
            });
            ctx.request_repaint();
        });
    }

    fn apply_upgraded_cover(&mut self, ctx: &Context, track_id: &str, url: &str) {
        self.cover_upgrades.remove(track_id);
        if url.trim().is_empty() {
            return;
        }
        let url = url.trim().to_string();
        let mut changed = false;
        for track in self.tracks.iter_mut() {
            if track.id == track_id && track.cover_url != url {
                track.cover_url = url.clone();
                changed = true;
            }
        }
        if let Some(lib) = self.store.library.as_mut() {
            for track in lib.tracks.iter_mut() {
                if track.id == track_id && track.cover_url != url {
                    track.cover_url = url.clone();
                    changed = true;
                }
            }
        }
        if let Some((_, _, tracks)) = self.playlist_view.as_mut() {
            for track in tracks.iter_mut() {
                if track.id == track_id {
                    track.cover_url = url.clone();
                }
            }
        }
        for item in self.player.items.iter_mut() {
            if item.track.id == track_id {
                item.track.cover_url = url.clone();
                item.cover_url = Some(url.clone());
            }
        }
        if changed {
            self.store.youtube_links = self.youtube_links.clone();
            self.store.save();
            self.data_version = self.data_version.wrapping_add(1);
            self.rebuild_derived();
            self.playlist_view = None;
        }
        ctx.request_repaint();
    }

    /// Downloads missing cover art while the server is online, so covers stay
    /// after a disconnect even when the cache was empty before this sync.
    fn prime_cover_cache(&self) {
        if self.store.settings.simulate_server_down {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        let track_ids: Vec<String> = self
            .store
            .library
            .as_ref()
            .map(|l| &l.tracks)
            .unwrap_or(&self.tracks)
            .iter()
            .filter(|t| t.has_cover && !t.id.starts_with("local:") && !t.id.starts_with("remote:"))
            .map(|t| t.id.clone())
            .collect();
        let playlist_covers: Vec<String> = self
            .playlists
            .iter()
            .filter(|p| !p.cover.trim().is_empty())
            .map(|p| p.cover.clone())
            .collect();
        if track_ids.is_empty() && playlist_covers.is_empty() {
            return;
        }
        spawn_cover_priming(self.http.clone(), session.base_url, session.token, track_ids, playlist_covers);
    }

    pub fn cover_texture(&self, key: &str) -> Option<&TextureHandle> {
        match self.covers.get(key) {
            Some(CoverState::Ready(t)) => Some(t),
            _ => None,
        }
    }

    /// Fills missing song details from a YouTube match without replacing
    /// metadata that is already present. Used when an unavailable song is found.
    fn apply_youtube_candidate_metadata(&mut self, track_id: &str, hit: &crate::player::remote::YoutubeCandidate) {
        let (parsed_artist, parsed_title) = crate::player::remote::split_video_credit(&hit.title);
        let fill = |track: &mut Track| -> bool {
            let mut changed = false;
            if track.title.trim().is_empty() && !parsed_title.trim().is_empty() {
                track.title = parsed_title.clone();
                changed = true;
            }
            if track.artist.trim().is_empty() {
                let artist = if !hit.channel.trim().is_empty() && hit.channel != "NA" {
                    hit.channel.trim().to_string()
                } else {
                    parsed_artist.trim().to_string()
                };
                if !artist.is_empty() {
                    track.artist = artist;
                    changed = true;
                }
            }
            if track.duration <= 0.0 && hit.duration > 0 {
                track.duration = hit.duration as f64;
                changed = true;
            }
            if !track.has_cover && track.cover_url.trim().is_empty() && !hit.thumbnail.trim().is_empty() {
                track.cover_url = hit.thumbnail.trim().to_string();
                changed = true;
            }
            changed
        };
        let mut changed = false;
        for track in self.tracks.iter_mut() {
            if track.id == track_id {
                changed |= fill(track);
            }
        }
        if let Some(lib) = self.store.library.as_mut() {
            for track in lib.tracks.iter_mut() {
                if track.id == track_id {
                    let _ = fill(track);
                }
            }
        }
        if let Some((_, _, tracks)) = self.playlist_view.as_mut() {
            for track in tracks.iter_mut() {
                if track.id == track_id {
                    let _ = fill(track);
                }
            }
        }
        if changed {
            self.data_version = self.data_version.wrapping_add(1);
            self.rebuild_derived();
            self.playlist_view = None;
        }
    }

    // ---------- message handling ----------

    pub fn handle_messages(&mut self, ctx: &Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::WebLogin(result) => {
                    self.server_settings.login_busy = false;
                    match result {
                        Ok(cookie) => {
                            if let Some(session) = self.session.as_mut() {
                                session.web_cookie = cookie;
                            }
                            self.save();
                            self.server_settings.login_error = None;
                            self.server_settings.message = Some(("Signed in to the web session".into(), true));
                            self.server_settings.loaded = false;
                            self.server_settings.loading = false;
                            self.server_settings.error = None;
                            self.server_settings.data = Value::Null;
                            self.server_settings.draft = Value::Null;
                            self.server_settings.users = Value::Null;
                            self.server_settings.users_error = None;
                            self.account.loaded = false;
                            self.account.loading = false;
                            self.account.error = None;
                            self.account.storage = None;
                            self.account.devices = Value::Null;
                            self.account.devices_requested = false;
                            self.account.devices_error = None;
                            if self.account.role == "admin" {
                                self.load_server_settings(ctx);
                            }
                            self.load_account(ctx);
                        }
                        Err(e) => self.server_settings.login_error = Some(e),
                    }
                }
                Msg::AccountLoaded(result) => {
                    self.account.loading = false;
                    self.account.loaded = true;
                    match result {
                        Ok(me) => {
                            self.account.error = None;
                            if let Some(user) = me.get("user") {
                                if let Some(name) = user.get("username").and_then(|v| v.as_str()) {
                                    if let Some(session) = self.session.as_mut() {
                                        if session.username != name {
                                            session.username = name.to_string();
                                            self.store.session = Some(session.clone());
                                        }
                                    }
                                }
                                if let Some(role) = user.get("role").and_then(|v| v.as_str()) {
                                    self.account.role = role.to_string();
                                    if let Some(session) = self.session.as_mut() {
                                        session.role = role.to_string();
                                        self.store.session = Some(session.clone());
                                    }
                                }
                                self.account.user_id = user.get("id").and_then(|v| v.as_i64());
                                self.account.default_password = user
                                    .get("default_password")
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false);
                            }
                            self.account.playlist_sharing = me
                                .get("playlist_sharing")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(true);
                            if let Some(prefs) = me.get("preferences") {
                                self.account.preferences = prefs.clone();
                                if let Some(v) = prefs.get("show_lyrics").and_then(|v| v.as_bool()) {
                                    self.store.settings.show_lyrics = v;
                                }
                                if let Some(v) = prefs.get("play_videos").and_then(|v| v.as_bool()) {
                                    self.store.settings.play_videos = v;
                                }
                                if let Some(v) = prefs.get("search_albums").and_then(|v| v.as_bool()) {
                                    self.store.settings.search_albums = v;
                                }
                                if let Some(v) = prefs.get("show_public_playlists").and_then(|v| v.as_bool()) {
                                    self.store.settings.show_public_playlists = v;
                                }
                                if let Some(v) = prefs.get("normalize_volume").and_then(|v| v.as_bool()) {
                                    self.store.settings.normalize_volume = v;
                                }
                                if let Some(t) = prefs.get("theme").and_then(|v| v.as_str()) {
                                    let mode = match t {
                                        "light" => Some(ThemeMode::Light),
                                        "system" => Some(ThemeMode::System),
                                        "dark" | "grey" => Some(ThemeMode::Dark),
                                        _ => None,
                                    };
                                    if let Some(mode) = mode {
                                        if self.store.settings.theme != mode {
                                            self.store.settings.theme = mode;
                                            self.applied_theme = None;
                                        }
                                    }
                                }
                            }
                            self.save();
                        }
                        Err(e) => self.account.error = Some(e),
                    }
                }
                Msg::AccountStorage(result) => {
                    self.account.storage_loading = false;
                    if let Ok(storage) = result {
                        self.account.storage = Some(storage);
                    }
                }
                Msg::AccountAction { what, result } => {
                    self.account.busy = false;
                    match result {
                        Ok(value) => {
                            let ok_msg = match what {
                                "username" => {
                                    if let Some(name) = value
                                        .get("user")
                                        .and_then(|u| u.get("username"))
                                        .and_then(|v| v.as_str())
                                    {
                                        if let Some(session) = self.session.as_mut() {
                                            session.username = name.to_string();
                                            self.store.session = Some(session.clone());
                                            self.save();
                                        }
                                    }
                                    "Username saved".to_string()
                                }
                                "password" => "Password changed".to_string(),
                                "preferences" => {
                                    self.account.preferences = value;
                                    "Preferences saved".to_string()
                                }
                                "devices" => {
                                    self.account.devices = value;
                                    String::new()
                                }
                                "sign-out-everywhere" => {
                                    self.sign_out(ctx);
                                    "Signed out everywhere".to_string()
                                }
                                _ => "Saved".to_string(),
                            };
                            if !ok_msg.is_empty() {
                                self.account.message = Some((ok_msg, true));
                            }
                        }
                        Err(e) => {
                            if what == "devices" {
                                self.account.devices_error = Some(e);
                            } else {
                                self.account.message = Some((e, false));
                            }
                        }
                    }
                }
                Msg::ServerSettingsLoaded(result) => {
                    self.server_settings.loading = false;
                    self.server_settings.loaded = true;
                    match result {
                        Ok(value) => {
                            self.server_settings.error = None;
                            if self.server_settings.draft.is_null() || !self.server_settings.draft.is_object() {
                                self.server_settings.draft = value.clone();
                            }
                            self.server_settings.data = value;
                        }
                        Err(e) => self.server_settings.error = Some(e),
                    }
                }
                Msg::ServerSettingsSaved(result) => {
                    self.server_settings.save_busy = false;
                    match result {
                        Ok(value) => {
                            if value.is_object() {
                                self.server_settings.data = value.clone();
                                self.server_settings.draft = value;
                            }
                            self.server_settings.message = Some(("Server settings saved".into(), true));
                        }
                        Err(e) => self.server_settings.message = Some((e, false)),
                    }
                }
                Msg::ServerNameSaved(result) => {
                    self.server_settings.name_busy = false;
                    match result {
                        Ok(value) => {
                            if let Ok(info) = serde_json::from_value::<ServerInfo>(value) {
                                self.apply_server_info(info);
                                self.save();
                            }
                            self.server_settings.message = Some(("Server name saved".into(), true));
                        }
                        Err(e) => self.server_settings.message = Some((e, false)),
                    }
                }
                Msg::UsersLoaded(result) => {
                    self.server_settings.users_loading = false;
                    match result {
                        Ok(value) => {
                            self.server_settings.users = value;
                            self.server_settings.users_error = None;
                        }
                        Err(e) => self.server_settings.users_error = Some(e),
                    }
                }
                Msg::ShareUsernames { name, result } => {
                    if let Some(dlg) = self.share_dialog.as_mut() {
                        if dlg.name == name {
                            dlg.loading = false;
                            match result {
                                Ok((enabled, names)) => {
                                    if !enabled {
                                        self.account.playlist_sharing = false;
                                    }
                                    dlg.usernames = names;
                                }
                                Err(e) => dlg.error = Some(e),
                            }
                        }
                    }
                }
                Msg::ShareSaved { name, visibility, result } => {
                    let title = self
                        .share_dialog
                        .as_ref()
                        .filter(|d| d.name == name)
                        .map(|d| d.title.clone())
                        .unwrap_or_else(|| name.clone());
                    match result {
                        Ok(pls) => {
                            self.apply_playlists(pls);
                            self.share_dialog = None;
                            let msg = match visibility.as_str() {
                                "public" => format!("\"{title}\" is now public"),
                                "shared" => format!("Shared \"{title}\""),
                                _ => format!("\"{title}\" is private again"),
                            };
                            self.toast(msg);
                        }
                        Err(e) => {
                            if let Some(dlg) = self.share_dialog.as_mut() {
                                dlg.saving = false;
                                dlg.error = Some(e);
                            }
                        }
                    }
                }
                Msg::PlaylistChanged { ok, what, result } => match result {
                    Ok(pls) => {
                        self.apply_playlists(pls);
                        if !ok.is_empty() {
                            self.toast(ok);
                        }
                    }
                    Err(e) => self.toast(format!("Could not {what} the playlist: {e}")),
                },
                Msg::RenameSaved { result } => match result {
                    Ok(pls) => {
                        self.apply_playlists(pls);
                        self.rename_dialog = None;
                        self.toast("Playlist renamed");
                    }
                    Err(e) => {
                        if let Some(dlg) = self.rename_dialog.as_mut() {
                            dlg.saving = false;
                            dlg.error = Some(e);
                        }
                    }
                },
                Msg::PlaylistLocalDone { id, title, result } => match result {
                    Ok((rows, summary)) => {
                        if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                            job.status = LocalJobStatus::Done;
                            job.message = summary.clone();
                            job.current.clear();
                        }
                        for row in rows {
                            self.local_tracks.retain(|l| l.path != row.path);
                            self.local_tracks.push(row);
                        }
                        self.apply_local_tracks();
                        self.data_version = self.data_version.wrapping_add(1);
                        self.rebuild_derived();
                        self.store.local_tracks = self.local_tracks.clone();
                        self.store.save();
                        self.toast(summary);
                    }
                    Err(e) => {
                        if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                            job.status = LocalJobStatus::Error;
                            job.message = e.clone();
                            job.current.clear();
                        }
                        self.toast(format!("Could not download \"{title}\": {e}"));
                    }
                },
                Msg::LocalOrganized(result) => {
                    self.local_organizing = false;
                    match result {
                        Ok(summary) => {
                            self.local_organize_message = Some((summary.clone(), true));
                            self.toast(summary);
                            if self.local_folder_ready() {
                                self.scan_local(ctx);
                            }
                        }
                        Err(e) => {
                            self.local_organize_message = Some((e.clone(), false));
                            self.toast(format!("Could not organize the music folder: {e}"));
                        }
                    }
                }
                Msg::ConnectProbe(result) => {
                    self.connect.busy = false;
                    match result {
                        Ok(probe) => {
                            let use_password = probe.info.capabilities.password_sign_in && probe.auth.local_login_enabled;
                            self.connect.local_login_enabled = use_password;
                            self.connect.oidc_enabled = probe.auth.oidc_enabled;
                            self.connect.step = if use_password || probe.auth.oidc_enabled {
                                ConnectStep::SignIn
                            } else {
                                ConnectStep::Pair
                            };
                            self.connect.base_url = probe.base_url;
                            self.connect.info = Some(probe.info);
                            self.connect.error = None;
                            self.connect.code.clear();
                            self.connect.password.clear();
                        }
                        Err(e) => self.connect.error = Some(e.message()),
                    }
                }
                Msg::Paired { signing_in, result } => {
                    self.connect.busy = false;
                    if let Some(err) = self.apply_pair_result(signing_in, result) {
                        self.connect.error = Some(err);
                    }
                }
                Msg::OidcDone(result) => {
                    self.connect.oidc_busy = false;
                    match result {
                        Ok(pair) => {
                            if let Some(err) = self.apply_pair_result(true, pair) {
                                self.connect.error = Some(err);
                            }
                        }
                        Err(e) => self.connect.error = Some(e),
                    }
                }
                Msg::PairLinkDone(result) => {
                    self.connect.busy = false;
                    match result {
                        Ok(pair) => match self.apply_pair_result(false, pair) {
                            Some(_) => {}
                            None => {}
                        },
                        Err(e) => self.connect.error = Some(e.message()),
                    }
                }
                Msg::ConnectError(e) => {
                    self.connect.busy = false;
                    self.connect.error = Some(e);
                }
                Msg::Synced { library, albums: new_albums, artists: new_artists, mut playlists, likes, server_info, error } => {
                    let _ = (&new_albums, &new_artists);
                    if let Some(info) = server_info {
                        self.apply_server_info(info);
                    }
                    let was_offline = self.server_offline;
                    self.syncing = false;
                    self.syncing_initial = false;
                    let simulated = self.store.settings.simulate_server_down;
                    self.server_offline = simulated || error.is_some();
                    let had_library = library.is_some();
                    if let Some(lib) = library {
                        if !lib.tracks.is_empty() || self.store.library.is_none() || lib.cursor != 0 {
                            self.store.library = Some(lib);
                        }
                    }
                    if had_library {
                        if let Some(lib) = &self.store.library {
                            self.tracks = lib.tracks.clone();
                            self.apply_local_tracks();
                        }
                    }
                    if !playlists.is_empty() {
                        let old = self.playlists.clone();
                        for pl in playlists.iter_mut() {
                            if pl.source_url.is_empty() && pl.youtube_id.is_empty() {
                                if let Some(prev) = old.iter().find(|p| p.name == pl.name) {
                                    if !prev.source_url.is_empty() || !prev.youtube_id.is_empty() {
                                        pl.source_url = prev.source_url.clone();
                                        pl.source = prev.source.clone();
                                        pl.youtube_id = prev.youtube_id.clone();
                                    }
                                }
                            }
                        }
                        self.playlists = playlists;
                    }
                    if !likes.is_empty() {
                        self.likes = likes;
                    }
                    self.data_version = self.data_version.wrapping_add(1);
                    self.rebuild_derived();
                    self.last_synced_at = Some(Instant::now());
                    self.store.playlists = self.playlists.clone();
                    self.store.likes = self.likes.clone();
                    self.store.save();
                    self.refresh_linked_playlists();
                    if simulated {
                        self.server_offline = true;
                    } else if let Some(e) = error {
                        self.toast(format!("Server is not reachable. Showing saved data. ({e})"));
                        if !was_offline && self.server_offline {
                            self.handle_server_offline(ctx);
                        }
                    } else {
                        // Fill missing covers while the server is online so they
                        // still show after the next disconnect.
                        self.prime_cover_cache();
                    }
                }
                Msg::LocalScanned { folder, result } => {
                    self.local_scanning = false;
                    if folder != self.store.settings.local_music_folder.trim() {
                        continue;
                    }
                    match result {
                        Ok(rows) => {
                            let count = rows.len();
                            self.local_tracks = rows;
                            self.local_scan_error = None;
                            self.apply_local_tracks();
                            self.data_version = self.data_version.wrapping_add(1);
                            self.rebuild_derived();
                            self.store.local_tracks = self.local_tracks.clone();
                            self.store.local_folder = folder;
                            self.store.save();
                            self.toast(format!("Found {count} local audio file(s)."));
                        }
                        Err(e) => {
                            self.local_scan_error = Some(e.clone());
                            self.toast(e);
                        }
                    }
                }
                Msg::LocalJobStarted(id) => {
                    if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                        job.status = LocalJobStatus::Downloading;
                    }
                }
                Msg::LocalJobProgress { id, done, total, current, track_id } => {
                    if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                        job.status = LocalJobStatus::Downloading;
                        job.progress = Some((done, total));
                        job.current = current;
                        if !track_id.is_empty() {
                            job.track_id = track_id;
                        }
                    }
                }
                Msg::LocalJobDone { id, result } => {
                    let job_title = self.local_jobs.iter().find(|j| j.id == id).map(|j| j.title.clone()).unwrap_or_default();
                    match result {
                        Ok(row) => {
                            if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                                job.status = LocalJobStatus::Done;
                                job.message = row.path.clone();
                                job.current.clear();
                            }
                            self.local_tracks.retain(|l| l.path != row.path);
                            self.local_tracks.push(row);
                            self.apply_local_tracks();
                            self.data_version = self.data_version.wrapping_add(1);
                            self.rebuild_derived();
                            self.store.local_tracks = self.local_tracks.clone();
                            self.store.save();
                            self.toast(format!("Saved {job_title} to this computer."));
                        }
                        Err(e) => {
                            if let Some(job) = self.local_jobs.iter_mut().find(|j| j.id == id) {
                                job.status = LocalJobStatus::Error;
                                job.message = e.clone();
                                job.current.clear();
                            }
                            self.toast(format!("Local download failed: {e}"));
                        }
                    }
                }
                Msg::CacheStats(result) => {
                    self.cache_busy = false;
                    if let Ok(stats) = result {
                        self.cache_stats = Some(stats);
                    }
                }
                Msg::CacheCleared(result) => {
                    match result {
                        Ok(msg) => {
                            self.cache_message = Some(msg.clone());
                            self.toast(msg);
                        }
                        Err(e) => self.cache_message = Some(e),
                    }
                }
                Msg::LikesUpdated(likes) => {
                    self.likes = likes;
                    self.data_version = self.data_version.wrapping_add(1);
                    self.rebuild_derived();
                    self.store.likes = self.likes.clone();
                    self.store.save();
                }
                Msg::ServerSearch { query, generation, result } => {
                    if generation == self.search.server_generation && query == self.search.server_query {
                        self.search.server_result = Some(result.map_err(|e| e));
                        self.search.server_pending = false;
                    }
                }
                Msg::LinkResolved { url, generation, result } => {
                    if generation == self.search.server_generation && url == self.search.server_query {
                        self.search.link_result = Some(result.map_err(|e| e));
                        self.search.server_pending = false;
                    }
                }
                Msg::Lyrics { track_id, lyrics } => {
                    self.lyrics_loading = false;
                    self.lyrics = Some((track_id, lyrics));
                }
                Msg::Cover { key, result } => match result {
                    Ok((rgba, w, h)) => {
                        let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                        let handle = ctx.load_texture(format!("cover:{key}"), image, TextureOptions::LINEAR);
                        self.covers.insert(key, CoverState::Ready(handle));
                    }
                    Err(_) => {
                        self.covers.insert(key, CoverState::Failed);
                    }
                },
                Msg::CoverUpgraded { track_id, url } => {
                    self.apply_upgraded_cover(ctx, &track_id, &url);
                }
                Msg::DownloadQueued(result) => match result {
                    Ok(()) => {
                        self.toast("Queued on the server. It will appear in your library after the server finishes.");
                        self.refresh_queue(ctx, true);
                    }
                    Err(e) => self.toast(format!("Could not queue the download: {e}")),
                },
                Msg::ServerQueue(result) => {
                    self.queue_loading = false;
                    self.queue_loaded = true;
                    match result {
                        Ok(jobs) => self.queue_jobs = jobs,
                        Err(e) => self.toast(format!("Could not load the queue: {e}")),
                    }
                }
                Msg::ServerTracksQueued { keys, title, result } => match result {
                    Ok(count) => {
                        let queued = if count == 0 { keys.len() } else { count };
                        for key in keys {
                            self.server_track_pending.remove(&key);
                            self.server_track_queued.insert(key);
                        }
                        if title.is_empty() {
                            self.toast(format!("Queued {queued} song(s) on the server."));
                        } else {
                            self.toast(format!("Queued {queued} missing song(s) from \"{title}\" on the server."));
                        }
                        self.refresh_queue(ctx, true);
                    }
                    Err(e) => {
                        for key in keys {
                            self.server_track_pending.remove(&key);
                        }
                        self.toast(format!("Could not queue on the server: {e}"));
                    }
                },
                Msg::Chart(result) => {
                    self.chart_loading = false;
                    match result {
                        Ok(chart) => {
                            self.chart = Some(chart);
                            self.chart_error = None;
                        }
                        Err(e) => {
                            self.chart_error = Some(e.clone());
                            if self.chart.is_none() {
                                self.toast(format!("Could not load the charts: {e}"));
                            } else {
                                self.toast(format!("Could not refresh the charts: {e}"));
                            }
                        }
                    }
                }
                Msg::RemoteArtist { key, result } => {
                    if self.remote_artist.as_ref().map(|v| v.key == key).unwrap_or(false) {
                        if let Some(v) = self.remote_artist.as_mut() {
                            v.loading = false;
                            match result {
                                Ok(page) => {
                                    v.data = Some(Arc::new(page));
                                    v.error = None;
                                    v.loaded_at = Some(Instant::now());
                                }
                                Err(e) => v.error = Some(e),
                            }
                        }
                    }
                }
                Msg::RemoteAlbum { key, result } => {
                    let matches = self.remote_album.as_ref().map(|v| v.key == key).unwrap_or(false);
                    if matches {
                        match result {
                            Ok(page) => {
                                self.ensure_library_keys();
                                let complete = !page.tracks.is_empty()
                                    && self
                                        .library_keys
                                        .as_ref()
                                        .map(|(_, k)| page.tracks.iter().all(|s| k.has_song(s)))
                                        .unwrap_or(false);
                                self.album_checks.insert(key, complete);
                                if let Some(v) = self.remote_album.as_mut() {
                                    v.loading = false;
                                    v.data = Some(Arc::new(page));
                                    v.error = None;
                                    v.loaded_at = Some(Instant::now());
                                }
                            }
                            Err(e) => {
                                if let Some(v) = self.remote_album.as_mut() {
                                    v.loading = false;
                                    v.error = Some(e);
                                }
                            }
                        }
                    }
                }
                Msg::AlbumChecked { key, complete } => {
                    self.album_checks_pending.remove(&key);
                    self.album_checks.insert(key, complete);
                }
                Msg::QueueAction(result) => {
                    match result {
                        Ok(msg) => {
                            self.toast(msg);
                            self.queue_loading = false;
                            self.refresh_queue(ctx, true);
                        }
                        Err(e) => self.toast(format!("Queue action failed: {e}")),
                    }
                }
                Msg::Similar { artist, title, result } => {
                    self.similar_loading = false;
                    self.similar_for = format!("{artist}\n{title}");
                    match result {
                        Ok(tracks) => {
                            self.similar_result = Some(tracks);
                            self.similar_error = None;
                        }
                        Err(e) => {
                            self.similar_result = None;
                            self.similar_error = Some(e);
                        }
                    }
                }
                Msg::StreamReady { track_id, video_id, candidate } => {
                    self.remote_resolving.retain(|id| id != &track_id);
                    self.youtube_links.insert(track_id.clone(), video_id.clone());
                    self.youtube_misses.remove(&track_id);
                    if let Some(hit) = candidate.as_ref() {
                        self.apply_youtube_candidate_metadata(&track_id, hit);
                    }
                    self.store.youtube_links = self.youtube_links.clone();
                    self.store.youtube_misses = self.youtube_misses.clone();
                    self.store.save();
                    let pending_context = self.youtube_pending_play.remove(&track_id);
                    let is_current = self.player.current().map(|it| it.track.id == track_id).unwrap_or(false);
                    for item in self.player.items.iter_mut() {
                        if item.track.id == track_id {
                            item.video_id = Some(video_id.clone());
                        }
                    }
                    // Preload the resolved song, also when it was queued with codes.
                    crate::player::remote::prefetch(&video_id);
                    if let Some(context) = pending_context {
                        self.play_context(ctx, &context, Some(&track_id), false);
                    } else if is_current {
                        self.player.audio_token = self.player.audio_token.wrapping_add(1);
                    }
                }
                Msg::StreamFailed { track_id, error } => {
                    self.remote_resolving.retain(|id| id != &track_id);
                    self.youtube_misses.insert(track_id.clone());
                    self.store.youtube_misses = self.youtube_misses.clone();
                    self.store.save();
                    let pending = self.youtube_pending_play.remove(&track_id).is_some();
                    let is_current = self.player.current().map(|it| it.track.id == track_id).unwrap_or(false);
                    if pending {
                        let title = self
                            .tracks
                            .iter()
                            .find(|t| t.id == track_id)
                            .map(|t| t.display_title())
                            .unwrap_or_else(|| "This song".into());
                        self.toast(format!("Could not find {title} on YouTube."));
                    }
                    if is_current && !pending && !self.audio.is_running() {
                        // Automatic queue fallback could not find this song.
                        // In an offline queue, move on to the next song if there is one.
                        let mut advanced = false;
                        if self.server_offline && self.player.repeat != crate::player::RepeatMode::One {
                            let before = self.player.cursor;
                            self.player.next(false);
                            advanced = self.player.cursor != before;
                        }
                        if advanced {
                            self.player.playing = true;
                            self.player.buffering = true;
                            self.player.error = None;
                            self.prefetch_up_next(ctx);
                        } else {
                            self.player.buffering = false;
                            self.player.playing = false;
                            self.player.error = Some(error);
                        }
                    }
                }
                Msg::YoutubePlaylist { name, url, result } => {
                    let state = self
                        .linked_playlists
                        .entry(name.clone())
                        .or_insert_with(|| LinkedPlaylistState {
                            url: url.clone(),
                            loading: false,
                            loaded_at: None,
                            error: None,
                            error_at: None,
                            cover_url: String::new(),
                            entries: Vec::new(),
                        });
                    state.url = url;
                    state.loading = false;
                    match result {
                        Ok(playlist) => {
                            state.loaded_at = Some(Instant::now());
                            state.error = None;
                            state.error_at = None;
                            state.cover_url = playlist.thumbnail;
                            state.entries = playlist.entries;
                        }
                        Err(e) => {
                            state.error = Some(e);
                            state.error_at = Some(Instant::now());
                        }
                    }
                    self.data_version = self.data_version.wrapping_add(1);
                    self.playlist_view = None;
                    self.rebuild_derived();
                }
                Msg::ServerInfo(info) => {
                    self.apply_server_info(info);
                    self.store.save();
                }
                Msg::Username(name) => {
                    if let Some(session) = self.session.as_mut() {
                        if session.username != name {
                            session.username = name;
                            self.store.session = Some(session.clone());
                            self.store.save();
                        }
                    }
                }
                Msg::Stats { days, result } => {
                    if days == self.stats.days {
                        self.stats.loading = false;
                        match result {
                            Ok(value) => {
                                if let Some(years) = value.get("years").and_then(|v| v.as_array()) {
                                    let years: Vec<i32> = years
                                        .iter()
                                        .filter_map(|v| v.as_i64().map(|n| n as i32))
                                        .collect();
                                    for year in years {
                                        self.prefetch_year_stats_cache(self.http.clone(), year);
                                    }
                                }
                                self.stats.data = Some(value);
                                self.stats.error = None;
                                self.stats.from_cache = false;
                            }
                            Err(e) => {
                                self.stats.error = Some(e);
                                if self.stats.data.is_some() {
                                    self.stats.from_cache = true;
                                }
                            }
                        }
                    }
                }
                Msg::StatsYear { year, result } => {
                    if self.recap.year == Some(year) {
                        self.recap.loading = false;
                        match result {
                            Ok(value) => {
                                self.recap.data = Some(value);
                                self.recap.error = None;
                                self.recap.from_cache = false;
                            }
                            Err(e) => {
                                self.recap.error = Some(e);
                                if self.recap.data.is_some() {
                                    self.recap.from_cache = true;
                                }
                            }
                        }
                    }
                }
                Msg::RecapArt { year, file, result } => {
                    let matches = self
                        .recap
                        .share_art_for
                        .as_ref()
                        .map(|(y, f)| *y == year && f == &file)
                        .unwrap_or(false);
                    if matches {
                        self.recap.share_art_loading = false;
                        self.recap.share_art = result;
                        self.recap.share_key = None;
                        self.recap.share_failed_key = None;
                    }
                }
                Msg::StatsCleared(result) => {
                    self.stats.clearing = false;
                    self.stats.confirm_clear = false;
                    match result {
                        Ok(()) => {
                            self.toast("Play history cleared");
                            let days = self.stats.days;
                            self.stats.data = None;
                            self.stats.from_cache = false;
                            if let Some(dir) = cache_dir() {
                                if let Ok(rd) = std::fs::read_dir(&dir) {
                                    for entry in rd.flatten() {
                                        let name = entry.file_name();
                                        let name = name.to_string_lossy();
                                        if name.starts_with("stats_year_") && name.ends_with(".json") {
                                            let _ = std::fs::remove_file(entry.path());
                                        }
                                    }
                                }
                            }
                            self.recap.data = None;
                            self.recap.from_cache = false;
                            self.recap.share_key = None;
                            self.load_stats_force(ctx);
                            if let Route::StatsYear(year) = self.route.clone() {
                                self.load_year_stats(ctx, year, true);
                            }
                            let _ = days;
                        }
                        Err(e) => self.toast(format!("Could not clear stats: {e}")),
                    }
                }
                Msg::DiscoverSearch { query, result } => {
                    if self.discover.active == query {
                        self.discover.loading = false;
                        match result {
                            Ok((songs, albums, artists)) => {
                                self.discover.songs = songs;
                                self.discover.albums = albums;
                                self.discover.artists = artists;
                                self.discover.error = None;
                            }
                            Err(e) => {
                                self.discover.error = Some(e);
                                self.discover.songs.clear();
                                self.discover.albums.clear();
                                self.discover.artists.clear();
                            }
                        }
                    }
                }
                Msg::DiscoverSuggestions { generation, result } => {
                    if generation == self.discover.suggestions_generation {
                        self.discover.suggestions_loading = false;
                        self.discover.suggestions_for = Some(self.data_version);
                        self.discover.suggestions_loaded_at = Some(Instant::now());
                        match result {
                            Ok((artists, albums, partial)) => {
                                self.discover.suggested_artists = artists;
                                self.discover.suggested_albums = albums;
                                self.discover.suggestions_partial = partial;
                                self.discover.suggestions_error = None;
                            }
                            Err(e) => {
                                self.discover.suggested_artists.clear();
                                self.discover.suggested_albums.clear();
                                self.discover.suggestions_error = Some(e);
                            }
                        }
                    }
                }
                Msg::Podcasts(result) => {
                    self.podcasts.loading = false;
                    match result {
                        Ok(shows) => {
                            self.podcasts.shows = shows;
                            self.podcasts.loaded = true;
                            self.podcasts.error = None;
                        }
                        Err(e) => self.podcasts.error = Some(e),
                    }
                }
                Msg::PodcastSearch(result) => {
                    self.podcasts.searching = false;
                    match result {
                        Ok(rows) => {
                            self.podcasts.results = rows;
                            self.podcasts.search_error = None;
                        }
                        Err(e) => self.podcasts.search_error = Some(e),
                    }
                }
                Msg::PodcastResolve(result) => {
                    self.podcasts.resolving = false;
                    match result {
                        Ok(value) => {
                            self.podcasts.resolved = Some(value);
                            self.podcasts.resolve_error = None;
                            self.podcasts.retention = 0;
                        }
                        Err(e) => self.podcasts.resolve_error = Some(e),
                    }
                }
                Msg::PodcastSubscribed(result) => {
                    self.podcasts.subscribing = false;
                    match result {
                        Ok(show) => {
                            let name = show.get("name").and_then(|v| v.as_str()).unwrap_or("Podcast").to_string();
                            let id = show.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                            self.podcasts.query.clear();
                            self.podcasts.results.clear();
                            self.podcasts.resolved = None;
                            self.podcasts.resolve_error = None;
                            self.toast(format!("Subscribed to {name}"));
                            self.load_podcasts(ctx, true);
                            if id > 0 {
                                self.push(Route::PodcastShow(id));
                                self.load_podcast_show(ctx, id, false);
                            }
                        }
                        Err(e) => self.podcasts.resolve_error = Some(e),
                    }
                }
                Msg::PodcastShow { id, result } => {
                    if self.podcasts.detail_id == Some(id) {
                        self.podcasts.detail_loading = false;
                        match result {
                            Ok(value) => {
                                if let Some(show) = value.get("show") {
                                    self.podcasts.show_detail = Some(show.clone());
                                    if let Some(r) = show.get("retention").and_then(|v| v.as_i64()) {
                                        self.podcasts.retention = r;
                                    }
                                }
                                self.podcasts.episodes = value
                                    .get("episodes")
                                    .and_then(|v| v.as_array())
                                    .cloned()
                                    .unwrap_or_default();
                                self.podcasts.detail_error = None;
                            }
                            Err(e) => {
                                if self.podcasts.show_detail.is_none() {
                                    self.podcasts.detail_error = Some(e);
                                } else {
                                    self.toast(format!("Could not refresh the show: {e}"));
                                }
                            }
                        }
                    }
                }
                Msg::PodcastEpisodeAction { show_id, id, what, result } => {
                    self.podcasts.episode_busy.remove(&id);
                    match result {
                        Ok(value) => {
                            if what == "played" {
                                let played = value
                                    .get("played")
                                    .and_then(|v| v.as_bool())
                                    .or_else(|| {
                                        self.podcasts
                                            .episodes
                                            .iter()
                                            .find(|e| e.get("id").and_then(|v| v.as_i64()) == Some(id))
                                            .and_then(|e| e.get("played").and_then(|v| v.as_bool()))
                                    });
                                let _ = played;
                                self.load_podcast_show(ctx, show_id, true);
                            } else {
                                self.load_podcast_show(ctx, show_id, true);
                            }
                            if what == "delete" {
                                self.toast("Removed the downloaded episode");
                            }
                        }
                        Err(e) => self.toast(format!("Podcast action failed: {e}")),
                    }
                }
                Msg::PodcastShowUpdated { id, result } => {
                    self.podcasts.show_busy = false;
                    match result {
                        Ok(value) => {
                            if let Some(show) = self.podcasts.show_detail.as_mut() {
                                if let (Some(dst), Some(src)) = (show.as_object_mut(), value.as_object()) {
                                    for (k, v) in src {
                                        dst.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                            if let Some(show) = self.podcasts.shows.iter_mut().find(|s| s.get("id").and_then(|v| v.as_i64()) == Some(id)) {
                                if let (Some(dst), Some(src)) = (show.as_object_mut(), value.as_object()) {
                                    for (k, v) in src {
                                        dst.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            self.toast(format!("Could not update the show: {e}"));
                            self.load_podcast_show(ctx, id, true);
                        }
                    }
                }
                Msg::PodcastUnsubscribed { id, result } => {
                    self.podcasts.show_busy = false;
                    self.podcasts.confirm_unsubscribe = false;
                    match result {
                        Ok(()) => {
                            self.podcasts.shows.retain(|s| s.get("id").and_then(|v| v.as_i64()) != Some(id));
                            if self.podcasts.detail_id == Some(id) {
                                self.podcasts.detail_id = None;
                                self.podcasts.show_detail = None;
                                self.podcasts.episodes.clear();
                            }
                            self.toast("Unsubscribed");
                            if matches!(self.route, Route::PodcastShow(x) if x == id) {
                                self.go_top(Route::Podcasts);
                            }
                            self.load_podcasts(ctx, true);
                        }
                        Err(e) => self.toast(format!("Could not unsubscribe: {e}")),
                    }
                }
                Msg::UpdateCheck { manual, result } => {
                    let now = now_unix();
                    match result {
                        Ok(Some(release)) => {
                            self.store.settings.last_update_check = now;
                            let first_notice = self.store.settings.notified_update_tag != release.tag_name;
                            if first_notice {
                                self.store.settings.notified_update_tag = release.tag_name.clone();
                            }
                            self.save();
                            self.update.status = UpdateStatus::Available(release.clone());
                            if !manual && first_notice {
                                self.toast(format!("Update available: v{}. Open Settings › Updates.", release.version));
                            }
                        }
                        Ok(None) => {
                            self.store.settings.last_update_check = now;
                            self.save();
                            self.update.status = UpdateStatus::UpToDate(update::CURRENT_VERSION.to_string());
                        }
                        Err(e) => {
                            self.update.status = UpdateStatus::Error(e);
                        }
                    }
                }
                Msg::UpdateHistory(result) => {
                    self.update.history = match result {
                        Ok(list) => ReleaseHistoryState::Loaded(list),
                        Err(e) => ReleaseHistoryState::Error(e),
                    };
                }
                Msg::UpdateProgress(progress) => {
                    if let UpdateStatus::Downloading { progress: current, .. } = &mut self.update.status {
                        *current = progress;
                    }
                }
                Msg::UpdateDownloaded(result) => match result {
                    Ok(release) => {
                        self.update.status = UpdateStatus::Installed(release.clone());
                        self.toast(format!("Update installed. Restart Downtify to use v{}.", release.version));
                    }
                    Err(e) => {
                        self.update.status = UpdateStatus::Error(e);
                    }
                },
                Msg::Logout => {
                    self.sign_out(ctx);
                }
            }
        }
    }

    /// Stores fresh server info and copies a changed server name into the
    /// session and server settings screen.
    fn apply_server_info(&mut self, info: ServerInfo) {
        let name = info.name.trim().to_string();
        if !name.is_empty() {
            self.server_settings.server_name = name.clone();
            if let Some(session) = self.session.as_mut() {
                if session.server_name != name {
                    session.server_name = name;
                    self.store.session = Some(session.clone());
                }
            }
        }
        self.server_info = Some(info.clone());
        self.store.server_info = Some(info);
    }

    fn apply_pair_result(&mut self, signing_in: bool, result: PairResult) -> Option<String> {
        match result {
            PairResult::Paired(mut session) => {
                if let Some(info) = &self.connect.info {
                    if session.server_id.is_empty() {
                        session.server_id = info.server_id.clone();
                    }
                    if session.server_name.is_empty() {
                        session.server_name = info.name.clone();
                    }
                    self.server_info = Some(info.clone());
                }
                let different = self
                    .store
                    .library
                    .as_ref()
                    .map(|l| l.server_id != session.server_id)
                    .unwrap_or(false);
                if different {
                    self.store.library = None;
                    self.tracks.clear();
                    self.albums.clear();
                    self.artists.clear();
                    self.track_index.clear();
                    self.data_version = self.data_version.wrapping_add(1);
                    self.rebuild_derived();
                }
                self.player.pause();
                self.session = Some(session.clone());
                self.store.session = Some(session.clone());
                self.store.save();
                self.connect.busy = false;
                self.connect.error = None;
                self.connect.password.clear();
                self.connect.code.clear();
                self.toast(format!("Connected to {}", session.server_name));
                self.go_top(Route::Home);
                if let Some(ctx) = self.app_ctx.clone() {
                    self.start_sync(&ctx, false);
                    ctx.request_repaint();
                }
                None
            }
            PairResult::WrongCode => Some("That pairing code is wrong, expired or already used.".into()),
            PairResult::WrongPassword => Some("Wrong username or password.".into()),
            PairResult::SignInOff => Some("Sign-in is turned off on this server. Use a pairing code instead.".into()),
            PairResult::TooManyAttempts(secs) => {
                self.connect.retry_after = Some(secs);
                Some(format!("Too many attempts. Wait {secs} seconds before the next try."))
            }
            PairResult::Unreachable => Some("The server didn't answer.".into()),
            PairResult::Failed(status) => Some(format!(
                "{} failed (status {status}).",
                if signing_in { "Sign-in" } else { "Pairing" }
            )),
        }
    }

}

/// Loads one album page: Deezer direct for Deezer ids/links, or the server
/// resolver for other links (for example a YouTube Music album).
fn load_remote_album_work(http: &Http, session: Option<&Session>, key: &str) -> Result<RemoteAlbumPage, String> {
    let deezer_id = if key.chars().all(|c| c.is_ascii_digit()) && !key.is_empty() {
        Some(key.to_string())
    } else if let Some(url) = key.strip_prefix("url:") {
        url.split("deezer.com/").nth(1).and_then(|rest| {
            let rest = rest.trim_start_matches(|c: char| c.is_ascii_lowercase() || c == '/');
            rest.strip_prefix("album/").and_then(|tail| {
                let id: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
                (!id.is_empty()).then_some(id)
            })
        })
    } else {
        None
    };
    if let Some(id) = deezer_id {
        return network::direct::deezer_album_page(&id);
    }
    if let Some(rest) = key.strip_prefix("search:") {
        let (artist, title) = rest.split_once('\t').unwrap_or(("", rest));
        let id = network::direct::deezer_search_album(artist, title)?;
        return network::direct::deezer_album_page(&id);
    }
    let url = key.strip_prefix("url:").unwrap_or(key);
    let session = session.ok_or_else(|| "Connect to the server to open this album.".to_string())?;
    let api = Api::new(http.clone(), session.base_url.clone(), Some(session.token.clone()));
    let link = api.resolve(url).map_err(|e| e.message())?;
    let album = RemoteAlbum {
        id: String::new(),
        title: if link.name.is_empty() { "Album".into() } else { link.name.clone() },
        artist: link.subtitle.clone(),
        cover_url: link.cover_url.clone(),
        year: link.year.clone(),
        url: link.url.clone(),
        release_type: "Album".into(),
    };
    let detail = RemoteAlbumDetail {
        album,
        artist_id: String::new(),
        release_date: String::new(),
        label: String::new(),
        genres: Vec::new(),
        duration: link.tracks.iter().map(|t| t.duration_seconds.max(0) as u32).sum(),
        track_count: link.tracks.len() as u32,
    };
    Ok(RemoteAlbumPage { detail, tracks: link.tracks, more_by: Vec::new() })
}

fn remote_to_track(song: &RemoteSong) -> Track {
    let video_id = StreamVideo::video_id_of(song).unwrap_or_default();
    Track {
        id: format!("remote:{}", song.id),
        title: song.title.clone(),
        artist: song.artist(),
        artists: song.artists.clone(),
        album: song.album.clone(),
        duration: song.duration_seconds as f64,
        has_cover: false,
        video_id,
        cover_url: song.cover_url.clone(),
        ..Default::default()
    }
}

/// Downloads all missing library and playlist covers into the cover cache. Runs
/// once at a time on a worker thread so the UI stays responsive.
fn spawn_cover_priming(
    http: Http,
    base_url: String,
    token: String,
    track_ids: Vec<String>,
    playlist_covers: Vec<String>,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static PRIMING: AtomicBool = AtomicBool::new(false);
    if PRIMING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let api = Api::new(http.clone(), base_url.clone(), Some(token.clone()));
        let settings = Store::load().settings;
        let limit = settings.cache_limit_mb;
        let stream_songs = settings.stream_cache_songs;
        let mut written = 0u32;
        let mut errors = 0u32;
        let mut save_cover = |key: &str, bytes: &[u8]| -> bool {
            if image::load_from_memory(bytes).is_err() {
                return false;
            }
            let Some(path) = cover_cache_path(key, &base_url) else { return false };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let ok = std::fs::write(&path, bytes).is_ok();
            if ok {
                written += 1;
                if written % 10 == 0 {
                    let _ = crate::cache::enforce_limits(limit, stream_songs);
                }
            }
            ok
        };
        for id in track_ids {
            let key = format!("track:{id}");
            if let Some(path) = cover_cache_path(&key, &base_url) {
                if path.is_file() {
                    continue;
                }
            }
            let url = api.cover_url(&id, Some(600));
            match http.get_bytes(&url, Some(&token)) {
                Ok(bytes) => {
                    errors = 0;
                    save_cover(&key, &bytes);
                }
                Err(_) => {
                    errors += 1;
                    if errors >= 8 {
                        break;
                    }
                }
            }
        }
        errors = 0;
        for cover in playlist_covers {
            let key = format!("playlist:{cover}");
            if let Some(path) = cover_cache_path(&key, &base_url) {
                if path.is_file() {
                    continue;
                }
            }
            let url = api.playlist_cover_url(&cover);
            match http.get_bytes(&url, Some(&token)) {
                Ok(bytes) => {
                    errors = 0;
                    save_cover(&key, &bytes);
                }
                Err(_) => {
                    errors += 1;
                    if errors >= 8 {
                        break;
                    }
                }
            }
        }
        let _ = crate::cache::enforce_limits(limit, stream_songs);
        PRIMING.store(false, Ordering::SeqCst);
    });
}

/// Downloads a library track from the server stream into the local folder.
fn download_local_track_from_server(
    http: &Http,
    session: &Session,
    track: &Track,
    quality: StreamQuality,
    folder: &std::path::Path,
) -> Result<LocalTrack, String> {
    let api = Api::new(http.clone(), session.base_url.clone(), Some(session.token.clone()));
    let url = api.stream_url(&track.id, quality);
    let ext = if quality.is_original() {
        track
            .file
            .rsplit('.')
            .next()
            .filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or("audio")
            .to_string()
    } else {
        quality.format.wire_name().to_string()
    };
    let dest = crate::local::organized_path(
        folder,
        &track.display_artist(),
        &track.album_artist,
        &track.album,
        &track.display_title(),
        &ext,
    )?;
    let bytes = http.get_bytes(&url, Some(&session.token)).map_err(|e| e.message())?;
    if bytes.len() < 1024 {
        return Err("The server sent no audio data.".into());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create the artist folder: {e}"))?;
    }
    let tmp = dest.with_extension(format!("{ext}.download"));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("Could not save the song: {e}"))?;
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&tmp, &dest).map_err(|e| format!("Could not save the song: {e}"))?;
    let cover_url = api.cover_url(&track.id, Some(600));
    if let Ok(art) = http.get_bytes(&cover_url, Some(&session.token)) {
        crate::local::save_cover_sidecar(&dest, &art);
    }
    Ok(crate::local::local_row_from_track(&dest, track, &track.id))
}

/// Builds a library song on this computer when the server cannot be used.
/// Finds the song on YouTube, downloads the audio, writes the library tags,
/// saves a cover beside the file and returns the local row.
fn download_local_track_on_demand(
    http: &Http,
    folder: &std::path::Path,
    track: &Track,
    explicit: Option<String>,
    queries: &[String],
) -> Result<LocalTrack, String> {
    let video = if let Some(v) = explicit.filter(|v| StreamVideo::is_video_id(v)) {
        v
    } else {
        let mut found = None;
        for query in queries {
            if query.trim().is_empty() {
                continue;
            }
            if let Ok(rows) = crate::player::remote::search_candidates(query, 10) {
                if let Some(hit) = crate::player::remote::pick_youtube_match(track, &rows) {
                    found = Some(hit.video_id);
                    break;
                }
            }
        }
        found.ok_or_else(|| format!("Could not find {} on YouTube.", track.display_title()))?
    };
    let base = crate::local::file_base(&track.display_artist(), &track.display_title());
    let dir = crate::local::organized_dir(folder, &track.display_artist(), &track.album_artist, &track.album);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create the artist folder: {e}"))?;
    let path = crate::player::remote::download_audio_to(&video, &dir, &base)?;
    let mut cover_urls: Vec<String> = Vec::new();
    if !track.cover_url.trim().is_empty() {
        cover_urls.push(track.cover_url.trim().to_string());
    }
    for name in ["maxresdefault", "sddefault", "hqdefault"] {
        let url = format!("https://i.ytimg.com/vi/{video}/{name}.jpg");
        if !cover_urls.contains(&url) {
            cover_urls.push(url);
        }
    }
    for url in cover_urls {
        if let Ok(bytes) = http.get_bytes(&url, None) {
            if image::load_from_memory(&bytes).is_ok() {
                crate::local::save_cover_sidecar(&path, &bytes);
                break;
            }
        }
    }
    let path = crate::local::write_track_metadata(&path, track).unwrap_or(path);
    Ok(crate::local::local_row_from_track(&path, track, &track.id))
}

/// Builds a server download row for a YouTube-only playlist track. The
/// server downloader picks the exact video id and fills in tag details.
fn server_song_row_for_track(track: &Track, index: usize) -> Option<Value> {
    let video_id = if StreamVideo::is_video_id(track.video_id.trim()) {
        track.video_id.trim().to_string()
    } else if StreamVideo::is_video_id(track.youtube_id.trim()) {
        track.youtube_id.trim().to_string()
    } else if let Some(rest) = track.id.strip_prefix("remote:") {
        if StreamVideo::is_video_id(rest) {
            rest.to_string()
        } else {
            return None;
        }
    } else {
        return None;
    };
    let mut artists = track.artists.clone();
    if artists.is_empty() && !track.artist.trim().is_empty() {
        artists.push(track.artist.trim().to_string());
    }
    Some(serde_json::json!({
        "song_id": video_id,
        "name": track.display_title(),
        "artists": artists,
        "album_name": track.album,
        "album_artist": track.album_artist,
        "duration": track.duration.round() as i64,
        "cover_url": track.cover_url,
        "year": track.year,
        "url": format!("https://music.youtube.com/watch?v={video_id}"),
        "source": "youtube",
        "youtube_id": video_id,
        "downtify_track_order": index,
        "file": "",
        "isrc": track.isrc,
    }))
}

fn cache_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Downtify").map(|d| d.cache_dir().to_path_buf())
}

fn cache_file(name: &str) -> Option<PathBuf> {
    cache_dir().map(|d| d.join(name))
}

/// Read a JSON field as a trimmed string.
pub fn value_text(value: &Value, key: &str) -> String {
    value.get(key).and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}

/// Read a JSON field as an integer.
pub fn value_int(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0)
}

fn cover_cache_path(key: &str, base_url: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    base_url.hash(&mut hasher);
    key.hash(&mut hasher);
    Some(cache_dir()?.join("covers").join(format!("{:016x}.img", hasher.finish())))
}
