//! Live audio output for decoded PCM: applies volume and the ten-band
//! equalizer in Rust, then writes to PulseAudio/PipeWire through the
//! `libpulse-simple` runtime library. Volume and EQ changes take effect at
//! once without restarting the stream.

use super::equalizer::{EqualizerSettings, StereoFilters};
use super::AudioClock;
use std::ffi::{c_char, c_int, c_void, CString};
use std::io::Read;
use std::process::ChildStdout;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};

const SAMPLE_RATE: f32 = 48000.0;
const SAMPLE_RATE_U32: u32 = 48000;
const CHANNELS: usize = 2;
const BYTES_PER_FRAME: usize = 4; // stereo i16 little-endian

#[derive(Clone, Debug)]
struct FxState {
    volume: f32,
    enabled: bool,
    preamp: f32,
    gains: [f32; 10],
}

/// Shared live effect state between the UI and the playback thread.
#[derive(Clone)]
pub struct AudioFx {
    inner: Arc<Mutex<FxState>>,
}

impl AudioFx {
    pub fn new() -> Self {
        AudioFx {
            inner: Arc::new(Mutex::new(FxState {
                volume: 0.8,
                enabled: false,
                preamp: 0.0,
                gains: [0.0; 10],
            })),
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut st) = self.inner.lock() {
            st.volume = volume;
        }
    }

    pub fn set_equalizer(&self, eq: &EqualizerSettings) {
        if let Ok(mut st) = self.inner.lock() {
            st.enabled = eq.enabled;
            st.preamp = eq.preamp;
            st.gains = eq.gains;
        }
    }

    fn snapshot(&self) -> FxState {
        self.inner
            .lock()
            .map(|s| s.clone())
            .unwrap_or(FxState {
                volume: 0.8,
                enabled: false,
                preamp: 0.0,
                gains: [0.0; 10],
            })
    }
}

#[repr(C)]
struct PaSampleSpec {
    format: i32,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct PaBufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

type PaNew = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    c_int,
    *const c_char,
    *const c_char,
    *const PaSampleSpec,
    *const c_void,
    *const PaBufferAttr,
    *mut c_int,
) -> *mut c_void;
type PaWrite = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type PaFree = unsafe extern "C" fn(*mut c_void);

struct PulseApi {
    new: PaNew,
    write: PaWrite,
    free: PaFree,
}

fn pulse_api() -> Option<&'static PulseApi> {
    static API: OnceLock<Option<PulseApi>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let mut handle: *mut c_void = std::ptr::null_mut();
        for name in ["libpulse-simple.so.0", "libpulse-simple.so"] {
            let Ok(cname) = CString::new(name) else { continue };
            handle = libc::dlopen(cname.as_ptr(), libc::RTLD_LAZY);
            if !handle.is_null() {
                break;
            }
        }
        if handle.is_null() {
            return None;
        }
        let sym = |name: &str| -> Option<*mut c_void> {
            let cname = CString::new(name).ok()?;
            let p = libc::dlsym(handle, cname.as_ptr());
            (!p.is_null()).then_some(p)
        };
        let new: PaNew = std::mem::transmute(sym("pa_simple_new")?);
        let write: PaWrite = std::mem::transmute(sym("pa_simple_write")?);
        let free: PaFree = std::mem::transmute(sym("pa_simple_free")?);
        Some(PulseApi { new, write, free })
    })
    .as_ref()
}

pub fn pulse_available() -> bool {
    pulse_api().is_some()
}

struct PulseStream {
    api: &'static PulseApi,
    handle: *mut c_void,
}

// The handle is only used by the one playback thread that owns it.
unsafe impl Send for PulseStream {}

impl PulseStream {
    fn open(stream_name: &str) -> Result<Self, String> {
        let api = pulse_api().ok_or_else(|| "PulseAudio/PipeWire output is not available.".to_string())?;
        let app = CString::new("Downtify").unwrap_or_default();
        let stream = CString::new(stream_name).unwrap_or_default();
        let spec = PaSampleSpec {
            format: 3, // PA_SAMPLE_S16LE
            rate: SAMPLE_RATE_U32,
            channels: CHANNELS as u8,
        };
        let attr = PaBufferAttr {
            maxlength: u32::MAX,
            tlength: 19200, // about 100 ms of stereo 16-bit audio
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: u32::MAX,
        };
        let mut err: c_int = 0;
        let handle = unsafe {
            (api.new)(
                std::ptr::null(),
                app.as_ptr(),
                1, // PA_STREAM_PLAYBACK
                std::ptr::null(),
                stream.as_ptr(),
                &spec,
                std::ptr::null(),
                &attr,
                &mut err,
            )
        };
        if handle.is_null() {
            return Err(format!("Could not open the audio output (error {err})."));
        }
        Ok(PulseStream { api, handle })
    }

    fn write(&self, data: &[u8]) -> bool {
        let mut err: c_int = 0;
        let ret = unsafe {
            (self.api.write)(self.handle, data.as_ptr() as *const c_void, data.len(), &mut err)
        };
        ret == 0
    }
}

impl Drop for PulseStream {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.api.free)(self.handle) };
            self.handle = std::ptr::null_mut();
        }
    }
}

fn read_full(reader: &mut impl Read, buf: &mut [u8], stop: &AtomicBool) -> usize {
    let mut filled = 0;
    while filled < buf.len() && !stop.load(Ordering::SeqCst) {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    filled
}

/// Starts writing decoded PCM from `stdout` to the audio output on a thread.
/// The caller keeps the decoder process so `stop` can end it.
pub fn spawn_playback(
    mut stdout: ChildStdout,
    fx: AudioFx,
    clock: Arc<AudioClock>,
    stop: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, String> {
    let stream = PulseStream::open("Downtify playback")?;
    running.store(true, Ordering::SeqCst);
    Ok(thread::spawn(move || {
        let initial = fx.snapshot();
        let mut filters = StereoFilters::new(
            initial.volume,
            initial.enabled,
            initial.preamp,
            initial.gains,
        );
        let mut raw = vec![0u8; 4096]; // 1024 frames, about 21 ms
        let mut written_bytes: u64 = 0;
        loop {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let filled = read_full(&mut stdout, &mut raw, &stop);
            if filled == 0 {
                break;
            }
            let snap = fx.snapshot();
            filters.update(snap.volume, snap.enabled, snap.preamp, snap.gains);
            let usable = filled - (filled % BYTES_PER_FRAME);
            for frame in raw[..usable].chunks_exact_mut(BYTES_PER_FRAME) {
                for ch in 0..CHANNELS {
                    let i = ch * 2;
                    let input = i16::from_le_bytes([frame[i], frame[i + 1]]) as f32 / 32768.0;
                    let out = filters.process(ch, input);
                    let sample = (out * 32768.0).clamp(-32768.0, 32767.0) as i16;
                    frame[i..i + 2].copy_from_slice(&sample.to_le_bytes());
                }
            }
            if !stream.write(&raw[..usable]) {
                break;
            }
            written_bytes += usable as u64;
            let elapsed = (written_bytes / BYTES_PER_FRAME as u64) as f64 * 1000.0 / SAMPLE_RATE as f64;
            clock.elapsed_ms.store(elapsed as i64, Ordering::SeqCst);
            clock.started.store(true, Ordering::SeqCst);
        }
        running.store(false, Ordering::SeqCst);
    }))
}
