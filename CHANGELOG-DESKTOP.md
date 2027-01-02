# Downtify Desktop release notes

## v0.5.1-dev.5

Dev build with all `v0.5.1-dev.4` changes plus Windows build fixes:

- Fixed Windows compilation for the local time zone helper, media controls volume call and live audio output module.
- Windows uses the bundled `ffplay` output path while Linux keeps the live PulseAudio/PipeWire output and equalizer.

## v0.5.1-dev.4

Dev build with playback, artwork, update and library fixes:

- Library songs now play from the server or a local file first, including songs opened from artist pages, albums and playlists. YouTube on-demand streaming is used only for remote songs and as an offline or unavailable fallback.
- All songs on the same album now share one album cover. This covers library rows, artist pages, playlists, search results, Home "Jump back in" cards, the mini player and the full player.
- The "Playing from" cover in the player header now matches the current song's album cover.
- Fixed the Home "Jump back in" artist card that showed a placeholder instead of the artist cover.
- Fixed the seek bar moving while the current time counts up. Time text now uses fixed-width cells and monospaced digits.
- Fixed the previous song's play time carrying over to the next song when switching between albums, playlists or on-demand songs. Audio restarts before the player ticks for the new song.
- Fixed update detection for dev builds. Pre-release numbers compare correctly, so `v0.5.1-dev.4` is newer than `v0.5.1-dev.3`, and `dev.10` is newer than `dev.3`.
- Queue page refreshes automatically as server download jobs finish, without swapping the refresh button for a spinner.
- Player and song menu download buttons use the clearer "Download locally" wording. Finished server jobs show the local download state.
- Library lookups are more reliable when the server returns rows without an id or returns no exact title match. Matched local or server songs keep their library identity.
- Metadata enrichment from Deezer for YouTube songs, album cover preference for downloads, improved cache and search behavior, and shared song menus from earlier dev builds are included.
- Updated README, DESKTOP.md and these desktop release notes.

## v0.5.1-dev.3

Dev build with Linux AppImage audio fix:

- The AppImage now bundles ffmpeg, ffplay and ffprobe in `usr/bin`. Audio, YouTube preload and downloads work without a system FFmpeg install.

## v0.5.1-dev.2

Dev build with Windows and settings fixes:

- Windows exe and window icon.
- No console window in the Windows release build.
- Tab moves from the username to the password box on sign-in.
- Pure black (OLED), font options (Google Sans Flex, Downtify classic, System) and volume now change the app and playing stream.
- Windows zip includes FFmpeg (ffmpeg, ffplay, ffprobe) and yt-dlp in the `bin` folder for playback, YouTube preload and stream cache.
- Windows settings stay in `%APPDATA%\Downtify` and cache in `%LOCALAPPDATA%\Downtify\cache`.

## v0.5.1-dev.1

First desktop dev release of Downtify (Ackvyn).

### What is in this build

- Native Rust desktop app with egui-material3 and the Downtify dark/light theme.
- Home, Search, Library, Album, Artist, Playlist, Liked songs, Now Playing, Queue, Lyrics, Downloads, Charts, Similar, Discover, Stats, Podcasts, Settings and About.
- Stats year recap ("Your year in music") with share image, Story/Square formats and offline year cache.
- Settings › Updates: checks GitHub Releases, shows release notes and version history, and downloads/installs a new Linux AppImage after checking its SHA-256 checksum.
- Linux AppImage (self-contained with GTK and WebKitGTK runtime), Windows x64 zip, and source zip.

### Notes

- This is a pre-release for testing. Automatic in-app update install works in the Linux AppImage build.
- Audio playback uses `ffplay` (FFmpeg). Install FFmpeg if it is not already on your system.
- Windows build is unsigned; Windows SmartScreen may show a warning.
