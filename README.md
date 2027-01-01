# Downtify Desktop (Rust port)

A Rust desktop port of Downtify (Ackvyn) for Android, built on
[`egui`](https://crates.io/crates/egui) and the
[`egui-material3`](https://crates.io/crates/egui-material3) crate for the
Material Design 3 theme and components. Downtify's brand colour scheme
(dark, light and pure black) is installed as the active `MaterialTheme`
(`src/theme.rs`), ported from `core/designsystem/theme`.

The Android sources stay in the Downtify Android repository as the reference;
the Rust crate lives at the root (`Cargo.toml`, `src/`).

## Build and run

```bash
cargo build --release
./target/release/downtify-desktop
```

## Updates and releases

Settings › Updates checks GitHub Releases in `Ackvyn/downtify-desktop`.
The Linux AppImage build can download a new AppImage, check its `.sha256`
checksum and replace itself. Restart the app to use it. Other builds open
the release page.

Publish a release tag `v<version>` that matches `Cargo.toml`. The
release workflow builds and attaches the AppImage, a Windows zip and a
source zip. To build the AppImage locally:

```bash
cargo build --release
TAG=v0.5.1-dev.1 bash scripts/package-appimage.sh
```

Needs a desktop session (X11 or Wayland). Audio plays through `ffplay`
(FFmpeg). The AppImage bundles `ffmpeg`, `ffplay` and `ffprobe` in
`usr/bin`. Other builds look beside the app and on the PATH; without FFmpeg
the app still runs and shows a notice in the navigation rail.

### Windows build

The Windows zip is portable. Unzip it and run `downtify-desktop.exe`. It has
no installer. The app keeps your settings and session in
`%APPDATA%\Downtify\downtify-desktop.json`, and cover art and stream audio in
`%LOCALAPPDATA%\Downtify\cache`. The zip includes `bin\ffmpeg.exe`,
`bin\ffplay.exe`, `bin\ffprobe.exe` and `bin\yt-dlp.exe`, so audio, YouTube
preload and the stream cache work without extra installs. Keep the `bin`
folder next to the exe.

### Appearance and fonts

The Desktop settings page changes the theme, Pure black (OLED), the app font
(Google Sans Flex, Downtify classic, or the system font) and the volume of the
playing stream.

## What is ported

| Android module | Rust module |
|---|---|
| `:core:model` (address normalising, pairing URI, stream policy, grouping, queue, LRC parser, listen counter, loudness, search, formatting) | `src/model/` |
| `:core:network` (mobile API v1: pair, sign-in, library feed, playlists, likes, lyrics, listens; web routes: server search, link resolving, download batch, queue) | `src/network/` |
| `:core:data` session, settings, library cache | `src/store.rs` (JSON file in the user config directory) |
| `:core:player` queue, shuffle/repeat, add-to-queue, playback state | `src/player/` |
| `:core:designsystem` theme tokens | `src/theme.rs` (on `egui-material3`) |
| Screens: Connect, Home, Search, Library (Songs/Albums/Artists/Playlists), Album, Artist, Playlist, Liked songs, Now Playing, Queue, Lyrics, Settings, About | `src/ui/` |

## Desktop changes

- Material Symbols icons and Roboto come from `egui-material3` (`fonts::install`, `icon("name")`, `MaterialIconButton`, `.leading_icon`).
- Long lists are virtualised (only visible rows are drawn), sorted library lists are cached, and syncing, grouping and saving the library run on worker threads.
- Keyboard and mouse instead of touch: permanent navigation rail, persistent
  mini player, lists and grids sized for a window.
- No camera QR scanner and no mDNS discovery: paste a pairing link
  (`downtify://pair?...`) into the address field, or type the server address
  and the 8-character code.
- Audio output is `ffplay` with the stream URL and Bearer header.
- Cast, podcasts, Discover, Charts, Stats, Monitor, downloads-to-disk, offline
  files, Android Auto and home-screen widgets are Android-only features and
  are not ported yet. Server-side download queuing and server search are
  available.
- Loudness normalisation and the mobile-data quality are stored in settings
  for parity, but desktop playback does not apply the gain or meter the
  network.

## Tests

```bash
cargo test
```

Covers the ported pure model logic, GitHub release version and asset parsing,
and a contract flow (probe, sign-in, library, playlists, likes, lyrics, remote
search, download queue, favorite) against a local mock server.
