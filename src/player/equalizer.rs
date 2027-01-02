//! Graphic equalizer: bands, presets, response curve and biquad filters.
//! Matches the web equalizer's ten octave bands and preset values.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub frequency: f32,
    pub kind: BandKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    LowShelf,
    Peaking,
    HighShelf,
}

pub const BANDS: [Band; 10] = [
    Band { frequency: 31.0, kind: BandKind::LowShelf },
    Band { frequency: 62.0, kind: BandKind::Peaking },
    Band { frequency: 125.0, kind: BandKind::Peaking },
    Band { frequency: 250.0, kind: BandKind::Peaking },
    Band { frequency: 500.0, kind: BandKind::Peaking },
    Band { frequency: 1000.0, kind: BandKind::Peaking },
    Band { frequency: 2000.0, kind: BandKind::Peaking },
    Band { frequency: 4000.0, kind: BandKind::Peaking },
    Band { frequency: 8000.0, kind: BandKind::Peaking },
    Band { frequency: 16000.0, kind: BandKind::HighShelf },
];

pub const BAND_Q: f32 = 1.41;
pub const GAIN_LIMIT: f32 = 12.0;
pub const PREAMP_LIMIT: f32 = 12.0;
pub const GAIN_STEP: f32 = 0.5;

pub const PRESETS: [(&str, &str, [f32; 10]); 7] = [
    ("flat", "Flat", [0.0; 10]),
    ("bassBoost", "Bass boost", [6.0, 5.5, 4.5, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("trebleBoost", "Treble boost", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5, 3.5, 5.0, 6.0]),
    ("vocal", "Vocal", [-2.0, -2.0, -1.0, 0.5, 2.5, 4.0, 3.5, 2.0, 0.5, -1.0]),
    ("rock", "Rock", [4.5, 3.5, 2.0, 0.0, -1.5, -1.0, 1.0, 2.5, 3.5, 4.0]),
    ("electronic", "Electronic", [5.0, 4.0, 1.5, 0.0, -2.0, 0.5, 0.0, 1.5, 4.0, 5.0]),
    ("acoustic", "Acoustic", [3.0, 3.0, 1.5, 0.0, 0.5, 1.0, 2.5, 3.0, 2.0, 1.0]),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EqualizerSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default = "flat_gains")]
    pub gains: [f32; 10],
    #[serde(default)]
    pub preamp: f32,
}

fn default_preset() -> String {
    "flat".to_string()
}

fn flat_gains() -> [f32; 10] {
    [0.0; 10]
}

impl Default for EqualizerSettings {
    fn default() -> Self {
        EqualizerSettings {
            enabled: false,
            preset: default_preset(),
            gains: flat_gains(),
            preamp: 0.0,
        }
    }
}

impl EqualizerSettings {
    pub fn snap_gain(&mut self) {
        for g in self.gains.iter_mut() {
            *g = snap_value(*g, GAIN_LIMIT);
        }
        self.preamp = snap_value(self.preamp, PREAMP_LIMIT);
        self.preset = match_preset(&self.gains).to_string();
    }

    pub fn select_preset(&mut self, id: &str) {
        if let Some((_, _, gains)) = PRESETS.iter().find(|(pid, _, _)| *pid == id) {
            self.gains = *gains;
            self.preset = id.to_string();
        }
    }

    pub fn reset(&mut self) {
        self.enabled = false;
        self.preset = "flat".to_string();
        self.gains = flat_gains();
        self.preamp = 0.0;
    }

    pub fn is_default(&self) -> bool {
        !self.enabled && self.preset == "flat" && self.preamp.abs() < 1e-6
    }

    pub fn preset_label(&self) -> &'static str {
        if self.preset == "custom" {
            return "Custom";
        }
        PRESETS
            .iter()
            .find(|(pid, _, _)| *pid == self.preset)
            .map(|(_, label, _)| *label)
            .unwrap_or("Flat")
    }
}

pub fn clamp_value(value: f32, limit: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(-limit, limit)
}

pub fn snap_value(value: f32, limit: f32) -> f32 {
    let snapped = (value / GAIN_STEP).round() * GAIN_STEP;
    if !snapped.is_finite() {
        return 0.0;
    }
    snapped.clamp(-limit, limit)
}

pub fn match_preset(gains: &[f32; 10]) -> &'static str {
    for (id, _, preset) in PRESETS.iter() {
        if preset.iter().zip(gains.iter()).all(|(a, b)| (a - b).abs() < 1e-4) {
            return id;
        }
    }
    "custom"
}

pub fn format_frequency(hz: f32) -> String {
    if hz < 1000.0 {
        format!("{}", hz.round() as i32)
    } else {
        let k = hz / 1000.0;
        if (k.fract()).abs() < 1e-6 {
            format!("{}k", k as i32)
        } else {
            format!("{k:.1}k")
        }
    }
}

pub fn format_gain(db: f32) -> String {
    let value = (db * 10.0).round() / 10.0;
    if value.abs() < 1e-6 {
        "0 dB".to_string()
    } else if value > 0.0 {
        format!("+{value} dB")
    } else {
        format!("−{} dB", value.abs())
    }
}

pub fn short_gain(db: f32) -> String {
    let v = (db * 10.0).round() / 10.0;
    if v.abs() < 1e-6 {
        "0".to_string()
    } else if v > 0.0 {
        format!("+{v}")
    } else {
        format!("−{}", v.abs())
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10.0f32.powf(db / 20.0)
}

fn biquad(kind: BandKind, frequency: f32, gain_db: f32, q: f32, sample_rate: f32) -> ([f32; 3], [f32; 3]) {
    let a = 10.0f32.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * frequency / sample_rate;
    let cos = w0.cos();
    let sin = w0.sin();
    match kind {
        BandKind::Peaking => {
            let alpha = sin / (2.0 * q);
            (
                [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
            )
        }
        BandKind::LowShelf | BandKind::HighShelf => {
            let alpha = (sin / 2.0) * std::f32::consts::SQRT_2;
            let k = 2.0 * a.sqrt() * alpha;
            if kind == BandKind::LowShelf {
                (
                    [
                        a * (a + 1.0 - (a - 1.0) * cos + k),
                        2.0 * a * (a - 1.0 - (a + 1.0) * cos),
                        a * (a + 1.0 - (a - 1.0) * cos - k),
                    ],
                    [
                        a + 1.0 + (a - 1.0) * cos + k,
                        -2.0 * (a - 1.0 + (a + 1.0) * cos),
                        a + 1.0 + (a - 1.0) * cos - k,
                    ],
                )
            } else {
                (
                    [
                        a * (a + 1.0 + (a - 1.0) * cos + k),
                        -2.0 * a * (a - 1.0 + (a + 1.0) * cos),
                        a * (a + 1.0 + (a - 1.0) * cos - k),
                    ],
                    [
                        a + 1.0 - (a - 1.0) * cos + k,
                        2.0 * (a - 1.0 - (a + 1.0) * cos),
                        a + 1.0 - (a - 1.0) * cos - k,
                    ],
                )
            }
        }
    }
}

fn magnitude_db(b: [f32; 3], a: [f32; 3], frequency: f32, sample_rate: f32) -> f32 {
    let w = 2.0 * std::f32::consts::PI * frequency / sample_rate;
    let (c1, s1) = (w.cos(), w.sin());
    let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
    let num_re = b[0] + b[1] * c1 + b[2] * c2;
    let num_im = -(b[1] * s1 + b[2] * s2);
    let den_re = a[0] + a[1] * c1 + a[2] * c2;
    let den_im = -(a[1] * s1 + a[2] * s2);
    let num = num_re * num_re + num_im * num_im;
    let den = den_re * den_re + den_im * den_im;
    10.0 * ((num / den).max(1e-12)).log10()
}

/// Combined response of the whole bank at one frequency, in dB.
pub fn response_db(gains: &[f32; 10], frequency: f32, sample_rate: f32) -> f32 {
    let mut sum = 0.0;
    for (i, band) in BANDS.iter().enumerate() {
        let (b, a) = biquad(band.kind, band.frequency, gains[i], BAND_Q, sample_rate);
        sum += magnitude_db(b, a, frequency, sample_rate);
    }
    sum
}

/// Automatic cut so boosted bands do not clip the output.
pub fn headroom_db(gains: &[f32; 10]) -> f32 {
    if !gains.iter().any(|g| *g > 0.0) {
        return 0.0;
    }
    let mut peak = 0.0f32;
    for i in 0..160 {
        let f = 20.0 * (1000.0f32).powf(i as f32 / 159.0);
        let db = response_db(gains, f, 48000.0);
        if db > peak {
            peak = db;
        }
    }
    if peak > 0.0 {
        -peak.min(GAIN_LIMIT)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set_coeffs(&mut self, b: [f32; 3], a: [f32; 3]) {
        let a0 = a[0];
        if a0.abs() < 1e-12 {
            return;
        }
        self.b0 = b[0] / a0;
        self.b1 = b[1] / a0;
        self.b2 = b[2] / a0;
        self.a1 = a[1] / a0;
        self.a2 = a[2] / a0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Stereo bank of ten biquads each; matches the ten octave bands.
pub struct StereoFilters {
    channels: [[Biquad; 10]; 2],
    last_enabled: bool,
    last_preamp: f32,
    last_gains: [f32; 10],
    last_volume: f32,
    pub master_gain: f32,
}

impl StereoFilters {
    pub fn new(volume: f32, enabled: bool, preamp: f32, gains: [f32; 10]) -> Self {
        let mut f = StereoFilters {
            channels: [[Biquad::default(); 10]; 2],
            last_enabled: !enabled,
            last_preamp: preamp + 1.0,
            last_gains: [f32::NAN; 10],
            last_volume: f32::NAN,
            master_gain: 1.0,
        };
        f.update(volume, enabled, preamp, gains);
        f
    }

    pub fn update(&mut self, volume: f32, enabled: bool, preamp: f32, gains: [f32; 10]) {
        let active = if enabled { gains } else { [0.0; 10] };
        let active_preamp = if enabled { preamp } else { 0.0 };
        if self.last_enabled != enabled
            || (self.last_preamp - active_preamp).abs() > 1e-4
            || self.last_volume != volume
            || self.last_gains.iter().zip(active.iter()).any(|(a, b)| (a - b).abs() > 1e-4)
        {
            for (i, band) in BANDS.iter().enumerate() {
                let (b, a) = biquad(band.kind, band.frequency, active[i], BAND_Q, 48000.0);
                for ch in self.channels.iter_mut() {
                    ch[i].set_coeffs(b, a);
                }
            }
            self.master_gain = volume.clamp(0.0, 1.5) * db_to_gain(active_preamp);
            self.last_enabled = enabled;
            self.last_preamp = active_preamp;
            self.last_gains = active;
            self.last_volume = volume;
        }
    }

    #[inline]
    pub fn process(&mut self, channel: usize, mut x: f32) -> f32 {
        for filter in self.channels[channel].iter_mut() {
            x = filter.process(x);
        }
        soft_clip(x * self.master_gain)
    }
}

/// Keeps boosted samples inside the output range without a hard click.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        x
    } else {
        let over = a - 0.8;
        x.signum() * (0.8 + 0.2 * (1.0 - (-over * 2.5).exp()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms_after(filters: &mut StereoFilters, freq: f32, frames: usize) -> f32 {
        let mut sum = 0.0f64;
        for i in 0..frames {
            let x = (2.0 * std::f32::consts::PI * freq * i as f32 / 48000.0).sin() * 0.1;
            let y = filters.process(0, x);
            if i > frames / 2 {
                sum += (y as f64) * (y as f64);
            }
        }
        (sum / (frames / 2) as f64).sqrt() as f32
    }

    #[test]
    fn equalizer_changes_60hz_and_10khz() {
        let flat = StereoFilters::new(1.0, true, 0.0, [0.0; 10]);
        let bass = StereoFilters::new(1.0, true, 0.0, PRESETS[1].2);
        let mut flat = flat;
        let mut bass = bass;
        let flat60 = rms_after(&mut flat, 60.0, 48000);
        let bass60 = rms_after(&mut bass, 60.0, 48000);
        assert!(bass60 > flat60 * 1.5, "bass60={bass60} flat60={flat60}");
        let mut flat2 = StereoFilters::new(1.0, true, 0.0, [0.0; 10]);
        let mut treble = StereoFilters::new(1.0, true, 0.0, PRESETS[2].2);
        let flat10k = rms_after(&mut flat2, 10000.0, 48000);
        let treble10k = rms_after(&mut treble, 10000.0, 48000);
        assert!(treble10k > flat10k * 1.4, "treble10k={treble10k} flat10k={flat10k}");
    }

    #[test]
    fn equalizer_updates_live() {
        let mut f = StereoFilters::new(1.0, false, 0.0, PRESETS[1].2);
        let off = rms_after(&mut f, 60.0, 48000);
        let gains = PRESETS[1].2;
        f.update(1.0, true, 0.0, gains);
        let on = rms_after(&mut f, 60.0, 48000);
        assert!(on > off * 1.5, "on={on} off={off}");
        f.update(1.0, false, 0.0, gains);
        let off2 = rms_after(&mut f, 60.0, 48000);
        assert!(off2 < on * 0.7, "off2={off2} on={on}");
    }
}
