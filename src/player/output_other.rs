//! Fallback audio output on platforms without the Linux PulseAudio backend.
//! Playback uses the `ffplay` path in `player/mod.rs` on these systems.

use super::equalizer::EqualizerSettings;
use super::AudioClock;
use std::process::ChildStdout;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Live effect state is not used with the `ffplay` output path.
#[derive(Clone)]
pub struct AudioFx;

impl AudioFx {
    pub fn new() -> Self {
        AudioFx
    }

    pub fn set_volume(&self, _volume: f32) {}

    pub fn set_equalizer(&self, _eq: &EqualizerSettings) {}
}

pub fn pulse_available() -> bool {
    false
}

pub fn spawn_playback(
    _stdout: ChildStdout,
    _fx: AudioFx,
    _clock: Arc<AudioClock>,
    _stop: Arc<AtomicBool>,
    _running: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, String> {
    Err("Live PCM output is only available on Linux.".into())
}
