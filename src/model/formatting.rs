/// `3:41`, or `1:02:09` for an hour or more.
pub fn format_duration(seconds: f64) -> String {
    let total = seconds.max(0.0) as i64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Minutes, rounded, for an album total ("41 min").
pub fn total_minutes(seconds: f64) -> i32 {
    ((seconds + 30.0) / 60.0) as i32
}

pub fn codec_label(codec: &str) -> String {
    codec.to_uppercase()
}

/// A sample rate in kHz, exact and without trailing zeros: `44.1`, `48`, `22.05`.
pub fn kilohertz(hertz: i32) -> String {
    if hertz <= 0 {
        return "0".into();
    }
    let whole = hertz / 1000;
    let frac = hertz % 1000;
    if frac == 0 {
        format!("{whole}")
    } else {
        let frac_s = format!("{frac:03}");
        format!("{whole}.{}", frac_s.trim_end_matches('0'))
    }
}

/// A bitrate in kbps, rounded: `941` for 941 302 bits per second.
pub fn kilobits(bits_per_second: i32) -> i32 {
    (bits_per_second + 500) / 1000
}

pub const NBSP: char = '\u{00A0}';

/// `412 MB`, `2.4 GB` with a no-break space between number and unit.
pub fn format_bytes(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    const KB: f64 = 1_000.0;
    const MB: f64 = 1_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    if b >= 100.0 * GB {
        format!("{:.0}{NBSP}GB", b / GB)
    } else if b >= GB {
        format!("{:.1}{NBSP}GB", b / GB)
    } else if b >= MB {
        format!("{:.0}{NBSP}MB", b / MB)
    } else if b >= KB {
        format!("{:.0}{NBSP}KB", b / KB)
    } else {
        format!("{}{NBSP}B", bytes.max(0))
    }
}

/// `1:02:09` style time for a millisecond position.
pub fn format_position(ms: i64) -> String {
    format_duration(ms.max(0) as f64 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_duration(221.0), "3:41");
        assert_eq!(format_duration(3729.0), "1:02:09");
        assert_eq!(kilohertz(44100), "44.1");
        assert_eq!(kilohertz(48000), "48");
        assert_eq!(kilobits(941_302), 941);
        assert_eq!(total_minutes(2460.0), 41);
    }
}
