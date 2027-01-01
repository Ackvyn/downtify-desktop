use crate::model::streams::encode_component;
use crate::model::server_info::Transcoding;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StreamFormat {
    #[default]
    Original,
    Opus,
    Aac,
    Mp3,
}

impl StreamFormat {
    pub fn wire_name(self) -> &'static str {
        match self {
            StreamFormat::Original => "original",
            StreamFormat::Opus => "opus",
            StreamFormat::Aac => "aac",
            StreamFormat::Mp3 => "mp3",
        }
    }
    pub fn from_wire(value: &str) -> Option<StreamFormat> {
        match value.to_lowercase().as_str() {
            "original" => Some(StreamFormat::Original),
            "opus" => Some(StreamFormat::Opus),
            "aac" => Some(StreamFormat::Aac),
            "mp3" => Some(StreamFormat::Mp3),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            StreamFormat::Original => "Original",
            StreamFormat::Opus => "Opus",
            StreamFormat::Aac => "AAC",
            StreamFormat::Mp3 => "MP3",
        }
    }
}

/// What to ask the server for: `Original`, or a format at `bitrate` kbps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamQuality {
    pub format: StreamFormat,
    pub bitrate: i32,
}

impl Default for StreamQuality {
    fn default() -> Self {
        StreamQuality::ORIGINAL
    }
}

impl StreamQuality {
    pub const ORIGINAL: StreamQuality = StreamQuality { format: StreamFormat::Original, bitrate: 0 };
    /// The default for metered networks.
    pub const MOBILE_DEFAULT: StreamQuality = StreamQuality { format: StreamFormat::Opus, bitrate: 160 };
    pub const KNOWN_BITRATES: [i32; 6] = [96, 128, 160, 192, 256, 320];

    pub fn is_original(&self) -> bool {
        self.format == StreamFormat::Original
    }

    /// A compact form for storing in settings: `original` or `opus/160`.
    pub fn encode(&self) -> String {
        if self.is_original() {
            self.format.wire_name().to_string()
        } else {
            format!("{}/{}", self.format.wire_name(), self.bitrate)
        }
    }

    pub fn decode(value: &str) -> Option<StreamQuality> {
        if value.trim().is_empty() {
            return None;
        }
        let format = StreamFormat::from_wire(value.split('/').next().unwrap_or(""))?;
        if format == StreamFormat::Original {
            return Some(StreamQuality::ORIGINAL);
        }
        let bitrate = value.split_once('/').and_then(|(_, b)| b.parse().ok())?;
        Some(StreamQuality { format, bitrate })
    }

    pub fn label(&self) -> String {
        if self.is_original() {
            "Original".to_string()
        } else {
            format!("{} {} kbps", self.format.label(), self.bitrate)
        }
    }
}

/// Picks the quality for a stream and builds the path for it.
pub struct StreamPolicy;

impl StreamPolicy {
    pub fn select(wifi: StreamQuality, mobile: StreamQuality, is_metered: bool, transcoding: &Transcoding) -> StreamQuality {
        let wanted = if is_metered { mobile } else { wifi };
        if wanted.is_original() {
            return StreamQuality::ORIGINAL;
        }
        if !transcoding.available {
            return StreamQuality::ORIGINAL;
        }
        if !transcoding.formats.is_empty()
            && !transcoding.formats.iter().any(|f| f.eq_ignore_ascii_case(wanted.format.wire_name()))
        {
            return StreamQuality::ORIGINAL;
        }
        StreamQuality { bitrate: Self::supported_bitrate(wanted.bitrate, &transcoding.bitrates), ..wanted }
    }

    pub fn supported_bitrate(kbps: i32, offered: &[i32]) -> i32 {
        let mut list: Vec<i32> = if offered.is_empty() {
            StreamQuality::KNOWN_BITRATES.to_vec()
        } else {
            offered.to_vec()
        };
        list.sort();
        list.iter().copied().find(|b| *b >= kbps).unwrap_or_else(|| *list.last().unwrap_or(&kbps))
    }

    /// `/api/v1/tracks/{id}/stream`, with `format` and `bitrate` for a transcoded copy.
    pub fn stream_path(track_id: &str, quality: StreamQuality, download: bool) -> String {
        let mut params = Vec::new();
        if !quality.is_original() {
            params.push(format!("format={}", quality.format.wire_name()));
            params.push(format!("bitrate={}", quality.bitrate));
        }
        if download {
            params.push("download=true".to_string());
        }
        let path = format!("/api/v1/tracks/{}/stream", encode_component(track_id));
        if params.is_empty() {
            path
        } else {
            format!("{path}?{}", params.join("&"))
        }
    }

    /// `/api/v1/tracks/{id}/cover`, with `size` (150, 300 or 600) or full size when None.
    pub fn cover_path(track_id: &str, size: Option<u32>) -> String {
        let path = format!("/api/v1/tracks/{}/cover", encode_component(track_id));
        match size {
            Some(s) => format!("{path}?size={s}"),
            None => path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_falls_back_to_original() {
        let t = Transcoding::default();
        assert_eq!(StreamPolicy::select(StreamQuality::ORIGINAL, StreamQuality::MOBILE_DEFAULT, true, &t), StreamQuality::ORIGINAL);
        let t = Transcoding { available: true, formats: vec!["opus".into()], bitrates: vec![96, 160, 256] };
        assert_eq!(
            StreamPolicy::select(StreamQuality::ORIGINAL, StreamQuality::MOBILE_DEFAULT, true, &t),
            StreamQuality { format: StreamFormat::Opus, bitrate: 160 }
        );
    }

    #[test]
    fn encodes_and_decodes() {
        assert_eq!(StreamQuality::ORIGINAL.encode(), "original");
        let q = StreamQuality { format: StreamFormat::Opus, bitrate: 160 };
        assert_eq!(StreamQuality::decode("opus/160"), Some(q));
        assert_eq!(StreamPolicy::stream_path("a b", q, false), "/api/v1/tracks/a%20b/stream?format=opus&bitrate=160");
    }
}
