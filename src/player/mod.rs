//! Playback queue, order and audio output — port of `:core:player` (PlayerController, PlayOrder).
//! Desktop audio output uses `ffplay` (bundled with FFmpeg) for HTTP streaming.

pub mod remote;

use crate::model::{ListenCounter, PlayQueue, PlaybackContext, Track};
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> RepeatMode {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "Repeat: off",
            RepeatMode::All => "Repeat: all",
            RepeatMode::One => "Repeat: one",
        }
    }
}

/// One queue row. `video_id` is set for a song streamed from the server's stream cache.
#[derive(Clone, Debug)]
pub struct QueueItem {
    pub track: Track,
    pub queued: bool,
    pub video_id: Option<String>,
    pub cover_url: Option<String>,
}

impl QueueItem {
    pub fn from_track(track: Track) -> Self {
        let video = if !track.video_id.trim().is_empty() {
            Some(track.video_id.clone())
        } else if let Some(rest) = track.id.strip_prefix("remote:") {
            crate::model::StreamVideo::is_video_id(rest).then(|| rest.to_string())
        } else {
            None
        };
        let cover = if track.id.starts_with("remote:") && !track.cover_url.trim().is_empty() {
            Some(track.cover_url.clone())
        } else {
            None
        };
        QueueItem { track, queued: false, video_id: video, cover_url: cover }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TickEvent {
    None,
    Counted,
}

pub struct Player {
    pub items: Vec<QueueItem>,
    /// Item indices in the order they play (shuffled or not).
    pub order: Vec<usize>,
    /// Index into `order`.
    pub cursor: usize,
    pub loaded: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub playing: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub context: Option<PlaybackContext>,
    pub error: Option<String>,
    pub listen: ListenCounter,
    /// Changes whenever the audio source must (re)start: play/pause/seek/track change.
    pub audio_token: u64,
    pub volume: f32,
    /// True while the audio is resolving or buffering; the time stays still.
    pub buffering: bool,
    /// Song time at which the current audio process started.
    pub audio_base_ms: i64,
}

impl Default for Player {
    fn default() -> Self {
        Player {
            items: vec![],
            order: vec![],
            cursor: 0,
            loaded: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            playing: false,
            position_ms: 0,
            duration_ms: 0,
            context: None,
            error: None,
            listen: ListenCounter::default(),
            audio_token: 0,
            volume: 0.8,
            buffering: false,
            audio_base_ms: 0,
        }
    }
}

impl Player {
    pub fn current_index(&self) -> Option<usize> {
        self.order.get(self.cursor).copied()
    }

    pub fn current(&self) -> Option<&QueueItem> {
        self.current_index().and_then(|i| self.items.get(i))
    }

    pub fn progress(&self) -> f32 {
        if self.duration_ms > 0 {
            (self.position_ms as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Songs that play after the current one, in play order.
    pub fn up_next(&self) -> Vec<(usize, &QueueItem)> {
        if !self.loaded {
            return vec![];
        }
        self.order
            .iter()
            .skip(self.cursor + 1)
            .enumerate()
            .filter_map(|(_, &item)| self.items.get(item).map(|it| (item, it)))
            .collect()
    }

    /// Replaces the queue and starts playing `start` (an item index).
    pub fn play_items(&mut self, items: Vec<QueueItem>, start: usize, context: PlaybackContext, shuffle: bool) {
        if items.is_empty() {
            return;
        }
        let start = start.min(items.len() - 1);
        self.items = items;
        self.context = Some(context);
        self.shuffle = shuffle;
        if shuffle {
            self.order = self.shuffled_order(start);
            self.cursor = 0;
        } else {
            self.order = (0..self.items.len()).collect();
            self.cursor = start;
        }
        self.restart_current();
    }

    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize, context: PlaybackContext, shuffle: bool) {
        let items: Vec<QueueItem> = tracks.into_iter().map(QueueItem::from_track).collect();
        self.play_items(items, start, context, shuffle);
    }

    fn shuffled_order(&self, first: usize) -> Vec<usize> {
        // Small deterministic shuffle: the chosen item plays first, the rest follow in random order.
        let n = self.items.len();
        let mut rest: Vec<usize> = (0..n).filter(|&i| i != first).collect();
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            ^ (self.items.len() as u64).wrapping_mul(0x2545F4914F6CDD1D);
        for i in (1..rest.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed % (i as u64 + 1)) as usize;
            rest.swap(i, j);
        }
        let mut out = vec![first];
        out.extend(rest);
        out
    }

    fn restart_current(&mut self) {
        self.loaded = true;
        self.position_ms = 0;
        self.duration_ms = self
            .current()
            .map(|it| (it.track.duration * 1000.0) as i64)
            .unwrap_or(0);
        self.playing = true;
        self.buffering = true;
        self.audio_base_ms = 0;
        self.error = None;
        self.listen.reset(0.0);
        self.audio_token = self.audio_token.wrapping_add(1);
    }

    pub fn toggle(&mut self) {
        if !self.loaded {
            return;
        }
        self.playing = !self.playing;
        if self.playing {
            self.buffering = true;
            self.listen.reset(self.position_ms as f64 / 1000.0);
        } else {
            self.buffering = false;
        }
        self.audio_token = self.audio_token.wrapping_add(1);
    }

    pub fn pause(&mut self) {
        if self.playing {
            self.playing = false;
            self.buffering = false;
            self.audio_token = self.audio_token.wrapping_add(1);
        }
    }

    pub fn play(&mut self) {
        if self.loaded && !self.playing {
            self.playing = true;
            self.buffering = true;
            self.listen.reset(self.position_ms as f64 / 1000.0);
            self.audio_token = self.audio_token.wrapping_add(1);
        }
    }

    pub fn seek(&mut self, position_ms: i64) {
        if !self.loaded {
            return;
        }
        self.position_ms = position_ms.clamp(0, self.duration_ms.max(0));
        self.audio_base_ms = self.position_ms;
        if self.playing {
            self.buffering = true;
        }
        self.listen.reset(self.position_ms as f64 / 1000.0);
        self.audio_token = self.audio_token.wrapping_add(1);
    }

    /// Advance to the next song (manual: Repeat One also moves on).
    pub fn next(&mut self, manual: bool) {
        if !self.loaded || self.order.is_empty() {
            return;
        }
        if !manual && self.repeat == RepeatMode::One {
            self.restart_current();
            return;
        }
        if self.cursor + 1 < self.order.len() {
            self.cursor += 1;
            self.restart_current();
        } else if self.repeat == RepeatMode::All {
            self.cursor = 0;
            self.restart_current();
        } else {
            self.position_ms = 0;
            self.playing = false;
            self.buffering = false;
            self.audio_token = self.audio_token.wrapping_add(1);
        }
    }

    pub fn previous(&mut self) {
        if !self.loaded {
            return;
        }
        if self.position_ms > 3000 {
            self.seek(0);
            return;
        }
        if self.cursor > 0 {
            self.cursor -= 1;
            self.restart_current();
        } else if self.repeat == RepeatMode::All && !self.order.is_empty() {
            self.cursor = self.order.len() - 1;
            self.restart_current();
        } else {
            self.seek(0);
        }
    }

    pub fn skip_to(&mut self, item_index: usize) {
        if let Some(pos) = self.order.iter().position(|&i| i == item_index) {
            self.cursor = pos;
            self.restart_current();
        }
    }

    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        let Some(current) = self.current_index() else {
            return;
        };
        if self.shuffle {
            self.order = self.shuffled_order(current);
            self.cursor = 0;
        } else {
            self.order = (0..self.items.len()).collect();
            self.cursor = current;
        }
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = self.repeat.next();
    }

    /// "Add to queue": plays right after the current song and anything queued before it.
    pub fn add_to_queue(&mut self, track: Track) -> Option<String> {
        let title = track.display_title();
        if self.items.iter().any(|it| it.track.id == track.id) && !self.loaded {
            // appended below anyway
        }
        let new_index = self.items.len();
        self.items.push(QueueItem { track, queued: true, video_id: None, cover_url: None });
        if !self.loaded {
            self.order.push(new_index);
            self.cursor = self.order.len() - 1;
            return Some(title);
        }
        let play_order: Vec<usize> = self.order.iter().skip(self.cursor).copied().collect();
        let is_queued = |i: usize| self.items.get(i).map(|it| it.queued).unwrap_or(false);
        match PlayQueue::anchor(&play_order, is_queued) {
            Some(anchor) if self.shuffle => {
                self.order = PlayQueue::shuffle_order_with(&self.order, anchor, new_index);
            }
            Some(anchor) => {
                let at = self.order.iter().position(|&x| x == anchor).unwrap_or(self.order.len() - 1);
                self.order.insert(at + 1, new_index);
            }
            None => self.order.push(new_index),
        }
        Some(title)
    }

    /// "Play next": inserts the song right after the current one.
    pub fn play_next(&mut self, track: Track) -> Option<String> {
        let title = track.display_title();
        let new_index = self.items.len();
        self.items.push(QueueItem { track, queued: true, video_id: None, cover_url: None });
        if !self.loaded {
            self.order.push(new_index);
            self.cursor = self.order.len().saturating_sub(1);
            return Some(title);
        }
        let at = (self.cursor + 1).min(self.order.len());
        self.order.insert(at, new_index);
        Some(title)
    }

    /// Stops playback and forgets the queue (the web player's close button).
    pub fn close(&mut self) {
        self.items.clear();
        self.order.clear();
        self.cursor = 0;
        self.loaded = false;
        self.playing = false;
        self.buffering = false;
        self.position_ms = 0;
        self.duration_ms = 0;
        self.audio_base_ms = 0;
        self.context = None;
        self.error = None;
        self.audio_token = self.audio_token.wrapping_add(1);
    }

    /// Removes a queued row by item index.
    pub fn remove_from_queue(&mut self, item_index: usize) {
        if item_index >= self.items.len() || !self.items[item_index].queued {
            return;
        }
        if self.current_index() == Some(item_index) {
            self.next(false);
        }
        self.items.remove(item_index);
        self.order.retain(|&i| i != item_index);
        for i in self.order.iter_mut() {
            if *i > item_index {
                *i -= 1;
            }
        }
        if let Some(cur) = self.current_index() {
            if let Some(pos) = self.order.iter().position(|&i| i == cur) {
                self.cursor = pos;
            }
        }
    }

    pub fn clear_queued(&mut self) {
        let current = self.current_index();
        let mut removed_before_current = 0usize;
        let mut keep = vec![true; self.items.len()];
        for (i, it) in self.items.iter().enumerate() {
            if it.queued && Some(i) != current {
                keep[i] = false;
            }
        }
        let mut new_items = Vec::new();
        let mut old_to_new = vec![usize::MAX; self.items.len()];
        for (i, it) in self.items.drain(..).enumerate() {
            if keep[i] {
                old_to_new[i] = new_items.len();
                new_items.push(it);
            }
        }
        self.items = new_items;
        let new_order: Vec<usize> = self
            .order
            .iter()
            .filter(|&&i| old_to_new[i] != usize::MAX)
            .map(|&i| old_to_new[i])
            .collect();
        self.order = new_order;
        if let Some(cur) = current {
            let new_cur = old_to_new[cur];
            if let Some(pos) = self.order.iter().position(|&i| i == new_cur) {
                self.cursor = pos;
            }
        }
        let _ = &mut removed_before_current;
    }

    /// Advances the playhead. Returns `Counted` once when the play reaches the listen threshold.
    /// `audio_elapsed_ms` is the real time the audio output has played; until it
    /// exists the song is still loading and the time must not move.
    pub fn tick(&mut self, dt_ms: f64, audio_elapsed_ms: Option<i64>) -> TickEvent {
        if !self.loaded || !self.playing {
            return TickEvent::None;
        }
        if let Some(elapsed) = audio_elapsed_ms {
            self.buffering = false;
            let max = self.duration_ms.max(0);
            self.position_ms = (self.audio_base_ms + elapsed).clamp(0, max);
        } else if self.buffering {
            return TickEvent::None;
        } else {
            self.position_ms += dt_ms as i64;
        }
        let duration_s = self.duration_ms as f64 / 1000.0;
        let ev = match self.listen.on_position(self.position_ms as f64 / 1000.0, duration_s) {
            crate::model::Progress::Counted => TickEvent::Counted,
            _ => TickEvent::None,
        };
        if self.duration_ms > 0 && self.position_ms >= self.duration_ms {
            self.next(false);
        }
        ev
    }
}

/// Playback progress read from ffplay's status lines.
struct AudioClock {
    first_ms: AtomicI64,
    elapsed_ms: AtomicI64,
    started: AtomicBool,
}

impl AudioClock {
    fn new() -> Self {
        AudioClock {
            first_ms: AtomicI64::new(i64::MIN),
            elapsed_ms: AtomicI64::new(0),
            started: AtomicBool::new(false),
        }
    }
}

fn parse_clock_line(line: &str, clock: &Arc<AudioClock>) {
    let Some(pos) = line.find("M-A:") else {
        return;
    };
    let prefix = line[..pos].trim();
    let Ok(secs) = prefix.parse::<f32>() else {
        return;
    };
    if !secs.is_finite() {
        return;
    }
    let ms = (secs as f64 * 1000.0) as i64;
    let first = match clock
        .first_ms
        .compare_exchange(i64::MIN, ms, Ordering::SeqCst, Ordering::SeqCst)
    {
        Ok(_) => ms,
        Err(prev) => prev,
    };
    clock.elapsed_ms.store((ms - first).max(0), Ordering::SeqCst);
    clock.started.store(true, Ordering::SeqCst);
}

/// Drains ffplay's error stream and keeps the playback clock up to date.
fn spawn_clock_reader(stderr: ChildStderr, clock: Arc<AudioClock>) {
    std::thread::spawn(move || {
        use std::io::Read;
        let mut reader = std::io::BufReader::new(stderr);
        let mut buf = [0u8; 512];
        let mut line = String::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        if b == b'\r' || b == b'\n' {
                            if !line.is_empty() {
                                parse_clock_line(&line, &clock);
                                line.clear();
                            }
                        } else if line.len() < 512 {
                            line.push(b as char);
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });
}

/// Desktop audio output through `ffplay` (part of FFmpeg). Streams an HTTP URL with headers.
pub struct AudioBackend {
    child: Option<Child>,
    /// The yt-dlp process that feeds a streamed song into ffplay, when used.
    feeder: Option<Child>,
    clock: Arc<AudioClock>,
    /// The ffplay program: a copy bundled beside the app or the one on PATH.
    ffplay: Option<PathBuf>,
    pub available: bool,
}

impl AudioBackend {
    pub fn new() -> Self {
        let ffplay = crate::local::find_ffplay();
        let available = ffplay
            .as_ref()
            .map(|p| {
                Command::new(p)
                    .arg("-version")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            })
            .unwrap_or(false);
        AudioBackend {
            child: None,
            feeder: None,
            clock: Arc::new(AudioClock::new()),
            ffplay,
            available,
        }
    }

    fn ffplay_command(&self) -> Result<Command, String> {
        match &self.ffplay {
            Some(path) => Ok(Command::new(path)),
            None => Err("ffplay (FFmpeg) was not found. Install FFmpeg to hear audio.".into()),
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(mut f) = self.feeder.take() {
            let _ = f.kill();
            let _ = f.wait();
        }
        self.clock = Arc::new(AudioClock::new());
    }

    /// Time the current audio process has really played, in milliseconds.
    /// `None` while the stream is still loading or before the first frames play.
    pub fn playback_elapsed_ms(&self) -> Option<i64> {
        if self.clock.started.load(Ordering::SeqCst) {
            Some(self.clock.elapsed_ms.load(Ordering::SeqCst).max(0))
        } else {
            None
        }
    }

    pub fn is_running(&mut self) -> bool {
        match self.child.as_mut() {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Starts playback of `url` at `start_ms`. `token` is sent as the Bearer header.
    /// Direct links can use their own user agent and extra request headers.
    pub fn play(
        &mut self,
        url: &str,
        token: Option<&str>,
        start_ms: i64,
        volume: f32,
        user_agent: Option<&str>,
        headers: Option<&str>,
    ) -> Result<(), String> {
        self.stop();
        if !self.available {
            return Err("ffplay (FFmpeg) was not found. Install FFmpeg to hear audio.".into());
        }
        self.clock = Arc::new(AudioClock::new());
        let mut cmd = self.ffplay_command()?;
        cmd.arg("-nodisp")
            .arg("-autoexit")
            .arg("-loglevel")
            .arg("info")
            .arg("-stats")
            .arg("-volume")
            .arg(format!("{}", (volume.clamp(0.0, 1.5) * 100.0) as i32))
            .arg("-ss")
            .arg(format!("{:.3}", start_ms.max(0) as f64 / 1000.0));
        if let Some(t) = token {
            cmd.arg("-headers").arg(format!("Authorization: Bearer {t}\r\n"));
        } else {
            if let Some(ua) = user_agent {
                if !ua.is_empty() {
                    cmd.arg("-user_agent").arg(ua);
                }
            }
            if let Some(h) = headers {
                if !h.is_empty() {
                    cmd.arg("-headers").arg(h);
                }
            }
        }
        cmd.arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(stderr) = child.stderr.take() {
                    spawn_clock_reader(stderr, self.clock.clone());
                }
                self.child = Some(child);
                Ok(())
            }
            Err(e) => Err(format!("Could not start ffplay: {e}")),
        }
    }
}

impl AudioBackend {
    /// Plays a YouTube song on this computer. A prefetched file is used when
    /// ready; otherwise yt-dlp streams the audio into ffplay through a pipe.
    pub fn play_remote(&mut self, video_id: &str, start_ms: i64, volume: f32) -> Result<(), String> {
        self.stop();
        if !self.available {
            return Err("ffplay (FFmpeg) was not found. Install FFmpeg to hear audio.".into());
        }
        let start_s = start_ms.max(0) as f64 / 1000.0;
        self.clock = Arc::new(AudioClock::new());
        if let Some(path) = crate::player::remote::cached_file(video_id) {
            let mut cmd = self.ffplay_command()?;
            cmd.arg("-nodisp")
                .arg("-autoexit")
                .arg("-loglevel")
                .arg("info")
                .arg("-stats")
                .arg("-volume")
                .arg(format!("{}", (volume.clamp(0.0, 1.5) * 100.0) as i32));
            if start_s > 0.0 {
                cmd.arg("-ss").arg(format!("{start_s:.3}"));
            }
            cmd.arg(&path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            return match cmd.spawn() {
                Ok(mut child) => {
                    if let Some(stderr) = child.stderr.take() {
                        spawn_clock_reader(stderr, self.clock.clone());
                    }
                    self.child = Some(child);
                    Ok(())
                }
                Err(e) => Err(format!("Could not start ffplay: {e}")),
            };
        }
        let mut yt = crate::player::remote::pipe_command(video_id, start_ms)?;
        let mut feeder = yt.spawn().map_err(|e| format!("Could not start the audio helper: {e}"))?;
        let Some(stdout) = feeder.stdout.take() else {
            let _ = feeder.kill();
            let _ = feeder.wait();
            return Err("The audio helper gave no stream.".into());
        };
        let mut cmd = self.ffplay_command()?;
        cmd.arg("-nodisp")
            .arg("-autoexit")
            .arg("-loglevel")
            .arg("info")
            .arg("-stats")
            .arg("-volume")
            .arg(format!("{}", (volume.clamp(0.0, 1.5) * 100.0) as i32))
            .arg("-i")
            .arg("pipe:0")
            .stdin(Stdio::from(stdout))
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        match cmd.spawn() {
            Ok(mut child) => {
                if let Some(stderr) = child.stderr.take() {
                    spawn_clock_reader(stderr, self.clock.clone());
                }
                self.child = Some(child);
                self.feeder = Some(feeder);
                Ok(())
            }
            Err(e) => {
                let _ = feeder.kill();
                let _ = feeder.wait();
                Err(format!("Could not start ffplay: {e}"))
            }
        }
    }
}

impl Drop for AudioBackend {
    fn drop(&mut self) {
        self.stop();
    }
}
