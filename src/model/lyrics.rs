/// A track's lyrics: time-synced lines when an LRC is available, else plain text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub synced: Vec<LyricLine>,
    pub plain: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.synced.is_empty() && self.plain.trim().is_empty()
    }
    pub fn is_synced(&self) -> bool {
        !self.synced.is_empty()
    }
    /// The words without their times.
    pub fn text(&self) -> String {
        if !self.plain.trim().is_empty() {
            self.plain.trim().to_string()
        } else {
            self.synced.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n").trim().to_string()
        }
    }
}

/// Moving synced lyrics against the audio.
pub struct LyricsTiming;

impl LyricsTiming {
    pub const STEP_MS: i64 = 250;
    pub const MAX_MS: i64 = 15_000;

    pub fn clamp(offset_ms: i64) -> i64 {
        offset_ms.clamp(-Self::MAX_MS, Self::MAX_MS)
    }

    pub fn shift(lines: &[LyricLine], offset_ms: i64) -> Vec<LyricLine> {
        if offset_ms == 0 {
            return lines.to_vec();
        }
        lines
            .iter()
            .map(|l| LyricLine { time_ms: l.time_ms + offset_ms, text: l.text.clone() })
            .collect()
    }

    /// The offset in seconds, signed, with two decimals: "+0.25", "-1.50", "0.00".
    pub fn seconds(offset_ms: i64) -> String {
        let sign = if offset_ms > 0 {
            "+"
        } else if offset_ms < 0 {
            "-"
        } else {
            ""
        };
        format!("{sign}{:.2}", offset_ms.abs() as f64 / 1000.0)
    }
}

/// Parses LRC text: `[mm:ss.xx] line`, several stamps per line, and an `[offset:±ms]` tag.
pub struct LrcParser;

impl LrcParser {
    pub fn parse(lrc: &str) -> Vec<LyricLine> {
        let mut offset: i64 = 0;
        let mut lines: Vec<LyricLine> = Vec::new();
        for raw in lrc.lines() {
            let line = raw.trim();
            if let Some(rest) = line.strip_prefix('[') {
                if rest.len() > 7 && rest[..7].eq_ignore_ascii_case("offset:") {
                    if let Some(end) = rest.find(']') {
                        let val = rest[7..end].trim().trim_start_matches('+');
                        if let Ok(n) = val.parse::<i64>() {
                            offset = n;
                        }
                    }
                }
            }
            let mut stamps = Vec::new();
            let mut rest = line;
            while let Some((millis, after)) = parse_stamp(rest) {
                stamps.push(millis);
                rest = after;
            }
            if stamps.is_empty() {
                continue;
            }
            let text = rest.trim().to_string();
            for ms in stamps {
                lines.push(LyricLine { time_ms: (ms - offset).max(0), text: text.clone() });
            }
        }
        lines.sort_by_key(|l| l.time_ms);
        lines
    }

    /// The index of the line being sung at `position_ms`, or -1 before the first.
    pub fn active_index(lines: &[LyricLine], position_ms: i64) -> i32 {
        let mut low: i32 = 0;
        let mut high: i32 = lines.len() as i32 - 1;
        let mut found: i32 = -1;
        while low <= high {
            let mid = ((low + high) as u32 >> 1) as i32;
            if lines[mid as usize].time_ms <= position_ms {
                found = mid;
                low = mid + 1;
            } else {
                high = mid - 1;
            }
        }
        found
    }

    /// How long after `position_ms` the next line starts, or None when the current one is the last.
    pub fn next_line_in_ms(lines: &[LyricLine], position_ms: i64) -> Option<i64> {
        let idx = Self::active_index(lines, position_ms) + 1;
        lines.get(idx as usize).map(|l| l.time_ms - position_ms)
    }
}

/// Parse one leading `[mm:ss]`, `[mm:ss.xx]` or `[mm:ss:xx]` stamp; returns millis and the rest.
fn parse_stamp(s: &str) -> Option<(i64, &str)> {
    let rest = s.strip_prefix('[')?;
    let close = rest.find(']')?;
    let inner = &rest[..close];
    let (min_s, mut tail) = inner.split_once(':')?;
    if min_s.is_empty() || !min_s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let min: i64 = min_s.parse().ok()?;
    let (sec_s, frac_s) = match tail.find(['.', ':']) {
        Some(i) => (&tail[..i], Some(&tail[i + 1..])),
        None => (tail, None),
    };
    tail = sec_s;
    if tail.is_empty() || tail.len() > 2 || !tail.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let sec: i64 = tail.parse().ok()?;
    let frac = match frac_s {
        None | Some("") => 0,
        Some(f) if !f.chars().all(|c| c.is_ascii_digit()) => return None,
        Some(f) if f.len() == 1 => f.parse::<i64>().ok()? * 100,
        Some(f) if f.len() == 2 => f.parse::<i64>().ok()? * 10,
        Some(f) => f[..3.min(f.len())].parse::<i64>().ok()?,
    };
    let end = 1 + close + 1;
    Some((min * 60_000 + sec * 1_000 + frac, &s[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc() {
        let lines = LrcParser::parse("[offset:500]\n[00:01.50] Hello\n[00:02.25][01:00.00] World\n");
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], LyricLine { time_ms: 1000, text: "Hello".into() });
        assert_eq!(lines[1].time_ms, 1750);
        assert_eq!(LrcParser::active_index(&lines, 1800), 1);
        assert_eq!(LrcParser::next_line_in_ms(&lines, 1800), Some(57_700));
    }
}
