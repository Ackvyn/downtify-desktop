use serde::{Deserialize, Serialize};

/// Playback-only offsets; the measured peak always remains the upper bound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NormalizationLevel {
    #[default]
    Normal,
    Louder,
    Maximum,
}

impl NormalizationLevel {
    pub fn offset_db(self) -> f64 {
        match self {
            NormalizationLevel::Normal => 0.0,
            NormalizationLevel::Louder => 6.0,
            NormalizationLevel::Maximum => 12.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            NormalizationLevel::Normal => "Normal",
            NormalizationLevel::Louder => "Louder",
            NormalizationLevel::Maximum => "Maximum",
        }
    }
    pub fn of(name: &str) -> NormalizationLevel {
        match name {
            "Louder" => NormalizationLevel::Louder,
            "Maximum" => NormalizationLevel::Maximum,
            _ => NormalizationLevel::Normal,
        }
    }
}

/// A track's playback loudness measurement from the server.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct LoudnessProfile {
    #[serde(default)]
    pub state: String,
    #[serde(default, rename = "algorithm_version")]
    pub algorithm_version: i32,
    #[serde(default, rename = "integrated_lufs")]
    pub integrated_lufs: Option<f64>,
    #[serde(default, rename = "true_peak_dbtp")]
    pub true_peak_dbtp: Option<f64>,
    #[serde(default, rename = "gain_db")]
    pub gain_db: f64,
    #[serde(default)]
    pub fingerprint: String,
}

impl LoudnessProfile {
    pub const READY: &'static str = "ready";
    pub const ALGORITHM_VERSION: i32 = 1;
    pub const TARGET_LUFS: f64 = -18.0;
    pub const MAX_GAIN_DB: f64 = 12.0;
    pub const MIN_GAIN_DB: f64 = -60.0;
    pub const PEAK_CEILING_DBTP: f64 = -1.0;

    /// The gain to play at, in dB.
    pub fn safe_gain_db(&self, level: NormalizationLevel) -> f64 {
        let (Some(integrated), Some(peak)) = (self.integrated_lufs, self.true_peak_dbtp) else {
            return 0.0;
        };
        if self.state != Self::READY || self.algorithm_version != Self::ALGORITHM_VERSION {
            return 0.0;
        }
        if !integrated.is_finite() || !peak.is_finite() || !self.gain_db.is_finite() {
            return 0.0;
        }
        if !(-120.0..=20.0).contains(&integrated)
            || !(-160.0..=20.0).contains(&peak)
            || self.gain_db < Self::MIN_GAIN_DB
        {
            return 0.0;
        }
        Self::MAX_GAIN_DB
            .min(Self::TARGET_LUFS + level.offset_db() - integrated)
            .min(Self::PEAK_CEILING_DBTP - peak)
            .min(self.gain_db + level.offset_db())
    }
}
