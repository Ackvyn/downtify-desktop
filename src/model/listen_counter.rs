/// When a play counts as a listen (half the track or four minutes, whichever is less).
#[derive(Clone, Debug, Default)]
pub struct ListenCounter {
    played: f64,
    last: f64,
    counted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    None,
    Counted,
    NewPlay,
}

impl ListenCounter {
    pub const MIN_DURATION_SECONDS: f64 = 30.0;
    pub const MAX_SECONDS: f64 = 240.0;
    pub const MAX_TICK_SECONDS: f64 = 3.0;

    pub fn reset(&mut self, position_seconds: f64) {
        self.played = 0.0;
        self.last = position_seconds;
        self.counted = false;
    }

    pub fn on_position(&mut self, position_seconds: f64, duration_seconds: f64) -> Progress {
        let mut result = Progress::None;
        self.played = Self::add_played(self.played, self.last, position_seconds);
        if self.counted && position_seconds < 1.0 && self.last > position_seconds {
            self.played = 0.0;
            self.counted = false;
            result = Progress::NewPlay;
        }
        self.last = position_seconds;
        if !self.counted && self.played >= Self::threshold(duration_seconds) {
            self.counted = true;
            return Progress::Counted;
        }
        result
    }

    pub fn threshold(duration_seconds: f64) -> f64 {
        if duration_seconds >= Self::MIN_DURATION_SECONDS {
            (duration_seconds / 2.0).min(Self::MAX_SECONDS)
        } else {
            f64::INFINITY
        }
    }

    pub fn add_played(played: f64, last: f64, now: f64) -> f64 {
        let step = now - last;
        if step > 0.0 && step <= Self::MAX_TICK_SECONDS {
            played + step
        } else {
            played
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_once_and_ignores_seeks() {
        let mut c = ListenCounter::default();
        c.reset(0.0);
        assert_eq!(c.on_position(5.0, 200.0), Progress::None); // seek, not counted
        assert_eq!(c.on_position(6.0, 200.0), Progress::None);
        assert_eq!(c.on_position(99.0, 200.0), Progress::None);
        c.reset(0.0);
        let mut counted = 0;
        for i in 1..=100 {
            if c.on_position(i as f64, 200.0) == Progress::Counted {
                counted += 1;
            }
        }
        assert_eq!(counted, 1);
        assert_eq!(ListenCounter::threshold(20.0), f64::INFINITY);
        assert_eq!(ListenCounter::threshold(1000.0), 240.0);
    }
}
