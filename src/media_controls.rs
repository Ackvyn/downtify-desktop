//! Native OS media controls (Linux MPRIS, Windows SMTC) through `souvlaki`.
//! Shows the current song in system media widgets and handles hardware media keys.

use crate::app::Msg;
use crate::player::Player;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
    PlatformConfig,
};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub struct MediaController {
    controls: Option<MediaControls>,
    last_meta: Option<(String, String, String, String, i64)>,
    last_playback: Option<(u8, i64)>,
    last_volume: Option<i32>,
}

impl MediaController {
    pub fn new(cc: &eframe::CreationContext<'_>, tx: Sender<Msg>) -> Self {
        let mut controller = MediaController {
            controls: None,
            last_meta: None,
            last_playback: None,
            last_volume: None,
        };
        let mut config = PlatformConfig {
            display_name: "Downtify",
            dbus_name: "downtify",
            hwnd: None,
        };
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    config.hwnd = Some(win32.hwnd.get() as *mut std::ffi::c_void);
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = cc;
        match MediaControls::new(config) {
            Ok(mut controls) => {
                let sender = tx.clone();
                if controls
                    .attach(move |event| {
                        let _ = sender.send(Msg::MediaControl(event));
                    })
                    .is_ok()
                {
                    controller.controls = Some(controls);
                }
            }
            Err(_) => {}
        }
        controller
    }

    /// Push the current track, playback state, position and volume when they change.
    pub fn sync(&mut self, player: &Player) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };
        // Only the Linux MPRIS backend exposes volume control.
        #[cfg(target_os = "linux")]
        {
            let vol = (player.volume.clamp(0.0, 1.0) * 100.0).round() as i32;
            if self.last_volume != Some(vol) {
                let _ = controls.set_volume(player.volume.clamp(0.0, 1.0) as f64);
                self.last_volume = Some(vol);
            }
        }
        let Some(item) = player.current() else {
            if self.last_meta.take().is_some() {
                let _ = controls.set_metadata(MediaMetadata::default());
            }
            if self.last_playback != Some((0, 0)) {
                let _ = controls.set_playback(MediaPlayback::Stopped);
                self.last_playback = Some((0, 0));
            }
            return;
        };
        let track = &item.track;
        let title = track.display_title();
        let artist = track.display_artist();
        let album = track.album.clone();
        let cover = item
            .cover_url
            .clone()
            .filter(|u| !u.trim().is_empty())
            .or_else(|| {
                if track.cover_url.starts_with("http://") || track.cover_url.starts_with("https://") {
                    Some(track.cover_url.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let meta_key = (
            track.id.clone(),
            title.clone(),
            artist.clone(),
            cover.clone(),
            player.duration_ms,
        );
        if self.last_meta.as_ref() != Some(&meta_key) {
            let duration = if player.duration_ms > 0 {
                Some(Duration::from_millis(player.duration_ms as u64))
            } else if track.duration > 0.0 {
                Some(Duration::from_secs_f64(track.duration))
            } else {
                None
            };
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(&title),
                artist: Some(&artist),
                album: if album.trim().is_empty() { None } else { Some(&album) },
                cover_url: if cover.is_empty() { None } else { Some(&cover) },
                duration,
            });
            self.last_meta = Some(meta_key);
        }
        let state: u8 = if !player.loaded {
            0
        } else if player.playing && !player.buffering {
            1
        } else {
            2
        };
        let pos_ms = if state == 0 { 0 } else { player.position_ms.max(0) };
        let pos_bucket = if state == 1 { pos_ms / 1000 } else { pos_ms };
        let playback_key = (state, pos_bucket);
        if self.last_playback != Some(playback_key) {
            let progress = Some(MediaPosition(Duration::from_millis(pos_ms as u64)));
            let playback = match state {
                0 => MediaPlayback::Stopped,
                1 => MediaPlayback::Playing { progress },
                _ => MediaPlayback::Paused { progress },
            };
            let _ = controls.set_playback(playback);
            self.last_playback = Some(playback_key);
        }
    }
}

/// What the app should do after an OS media key or widget request.
pub enum MediaAction {
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    SeekTo(i64),
    SeekBy(i64),
    SetVolume(f32),
}

impl MediaController {
    /// Turn one OS media control event into an app action.
    pub fn handle_event(&mut self, event: MediaControlEvent) -> Option<MediaAction> {
        match event {
            MediaControlEvent::Toggle => Some(MediaAction::Toggle),
            MediaControlEvent::Play => Some(MediaAction::Play),
            MediaControlEvent::Pause | MediaControlEvent::Stop => Some(MediaAction::Pause),
            MediaControlEvent::Next => Some(MediaAction::Next),
            MediaControlEvent::Previous => Some(MediaAction::Previous),
            MediaControlEvent::Seek(direction) => Some(MediaAction::SeekBy(match direction {
                souvlaki::SeekDirection::Forward => 5_000,
                souvlaki::SeekDirection::Backward => -5_000,
            })),
            MediaControlEvent::SeekBy(direction, amount) => {
                let ms = amount.as_millis().min(i64::MAX as u128) as i64;
                Some(MediaAction::SeekBy(match direction {
                    souvlaki::SeekDirection::Forward => ms,
                    souvlaki::SeekDirection::Backward => -ms,
                }))
            }
            MediaControlEvent::SetPosition(position) => {
                let ms = position.0.as_millis().min(i64::MAX as u128) as i64;
                Some(MediaAction::SeekTo(ms))
            }
            MediaControlEvent::SetVolume(volume) => {
                Some(MediaAction::SetVolume((volume as f32).clamp(0.0, 1.0)))
            }
            _ => None,
        }
    }
}
