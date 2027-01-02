<p align="center">
  <img src="assets/logo.png" alt="Downtify" width="96">
</p>

# Downtify Desktop

A native desktop client for your self-hosted [Downtify](https://github.com/henriquesebastiao/downtify) music server, built in Rust with `egui` and a Material Design 3 interface. It follows the look and features of the Downtify web UI, with a built-in player, local music support, caching and on-demand playback.

It runs on Linux (AppImage) and Windows (portable zip), and both release builds include the audio tools they need.

## Features

- **Connect to your server:** type or paste a server address or pairing link, sign in with your account, pair with a code, or use single sign-on when the server supports it. The server token is stored locally.
- **Library sync:** songs, albums, artists, playlists and liked songs from the server, with search across local and server results and support for pasting Spotify and YouTube Music links.
- **Built-in media player:** a floating mini player on every page and a full Now Playing screen with artwork, seek bar, volume, shuffle, repeat, queue management and playback from the library or remote search.
- **Now Playing views:** synced and plain lyrics with click-to-seek and timing offset, a karaoke view that fills the active line as the song plays, the Up next queue, song details, and a Find similar action.
- **Playlists and likes:** create, rename, like and share playlists, edit shared access, add songs to the queue, and request downloads to the Downtify server.
- **Queue and downloads:** see the server download queue in the Queue page, refresh it automatically as jobs finish, and download songs locally from the player or a song menu. The button changes state while a server job is pending, running or done.
- **Consistent playback:** library songs play from your server or local file first. On-demand YouTube streams are used for remote songs and as an offline fallback. Each new song starts at 0:00, and the player time display uses fixed widths so the seek bar does not move while the time counts up.
- **Consistent artwork:** songs on the same album share one album cover in the library, artist pages, playlists, Home cards, mini player and full player.
- **Discover, Charts, Podcasts and Stats:** find new music and artists, browse charts, subscribe to podcasts and play episodes, view listening statistics for a chosen period, and generate a shareable "Your year in music" recap image.
- **Themes and fonts:** dark theme, pure black for OLED screens, and a warm cream light theme; choose Google Sans Flex, Downtify classic or the system font.
- **Account and server settings:** manage your profile, password, paired apps and account preferences, and for server admins review server settings, downloads, sources, Navidrome, lyrics, slskd and Deemix from the app.
- **Automatic updates:** check GitHub Releases from Settings › Updates and install a new version from inside the app on Linux (AppImage) and Windows (portable build). Dev pre-release versions compare their dev number (for example `dev.10` is newer than `dev.3`), so new dev builds are detected.

### Desktop-specific features

- **Built-in media player:** no browser or separate player is needed. Audio plays through the bundled FFmpeg/ffplay tools, with background preloading of upcoming songs.
- **Local-only songs:** point the app at a local music folder. It scans tags, cover art and metadata. Songs that match your server library play from disk, and unmatched files appear as Local only rows so you can play them too. You can also organize the folder into Artist/Album folders and update M3U playlists.
- **On-demand playback:** play songs and playlists from YouTube Music on demand without downloading them first. The app resolves them with yt-dlp and streams them through ffplay. When the server is offline, songs with a local file or a YouTube/ISRC/Spotify match can still play.
- **Caching:** cover art and streamed audio are cached locally with a configurable size limit and song count. Old covers and streams are removed automatically, and you can clear either cache or both from Settings. Library data, playlists and likes stay in the config file.
- **Media keys and equalizer:** use media keys for play, pause, next and previous. The ten-band equalizer and volume work on the playing stream without a restart.
- **Offline-friendly library:** the last synced library, playlists and likes are saved, so the app opens with your music even when the server cannot be reached. A Developer switch can simulate the server being down to test this mode.
- **Bundled tools:** release builds ship with `ffmpeg`, `ffplay`, `ffprobe` and `yt-dlp` so playback, local scanning and streaming work without extra installs.

## Recent changes

See [CHANGELOG-DESKTOP.md](CHANGELOG-DESKTOP.md) for the desktop release notes. The current dev build is `v0.5.1-dev.5`.

## Download and install

Get the latest build from [GitHub Releases](https://github.com/Ackvyn/downtify-desktop/releases).

- **Linux:** download the `.AppImage`, make it executable (`chmod +x downtify-desktop-*.AppImage`) and run it. FFmpeg and yt-dlp are bundled inside.
- **Windows:** download the `-windows-x64.zip`, unzip it to a folder you can write to, and run `downtify-desktop.exe`. Keep the `bin` folder next to the exe. FFmpeg and yt-dlp are bundled inside.

Settings, session data and playlists are kept in `~/.config/Downtify/` on Linux and `%APPDATA%\Downtify\` on Windows. Cover art and stream cache live in the system cache folder for Downtify (`~/.cache/Downtify` on Linux, `%LOCALAPPDATA%\Downtify\cache` on Windows) by default.

## Updates

Open **Settings › Updates** to check GitHub Releases, read release notes, view version history and install a new version:

- **Linux AppImage:** the app downloads the new AppImage, verifies its `.sha256` checksum, replaces itself and restarts.
- **Windows zip:** the app downloads the release zip, verifies its checksum and stages it. On restart a small helper copy of the app waits for the current process to exit, expands the zip over the install folder and starts the new version.

The install folder must be writable for automatic updates on Windows. If the folder is read-only (for example, under Program Files), move the app to a folder you own or download from the release page.

## Connect to your server

1. Run Downtify on your computer or home server (for example, with Docker).
2. Open Downtify Desktop and enter the server address, such as `192.168.1.20:8000`. `http://` is added automatically.
3. Sign in with your web account, use a pairing code, or sign in through the server's single sign-on page when it is enabled.
4. The app syncs your library, playlists and likes and keeps them for offline opening.

## Build from source

Requirements: a recent Rust toolchain, a desktop session (X11 or Wayland), and the native libraries for `eframe`/`wry` (on Debian/Ubuntu: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libxcb1-dev`, `libgl1-mesa-dev`; on Fedora, the matching `webkit2gtk4.1-devel`, `gtk3-devel`, `libsoup3-devel` and related packages).

```bash
cargo build --release
./target/release/downtify-desktop
```

For development and tests:

```bash
cargo test
cargo build --bin downtify-desktop
```

Audio playback uses `ffplay`, local metadata uses `ffprobe`, and remote/on-demand streams use `yt-dlp`. The release builds bundle these tools. In a local build, put them beside the app in `bin/`, in `assets/bin/`, or on `PATH`, or set `DOWNTIFY_FFMPEG`/`DOWNTIFY_FFPLAY`.

### Build the release packages

Linux AppImage:

```bash
cargo build --release
TAG=v0.5.1 bash scripts/package-appimage.sh
```

Windows portable zip: build on Windows with `cargo build --release`, place `downtify-desktop.exe` at the root, and put `ffmpeg.exe`, `ffplay.exe`, `ffprobe.exe` and `yt-dlp.exe` in `bin\`. The release workflow (`.github/workflows/desktop-release.yml`) builds both packages when a GitHub Release tag matches `Cargo.toml` (`v<version>`).

## Credits

Downtify Desktop follows the Downtify web UI and uses the `egui-material3` crate for its Material 3 components. Early development started from the Downtify Android app, which was a useful reference and starting point; the desktop app is a separate native client. Design inspiration also comes from PixelPlayer.

License: GPL-3.0.
