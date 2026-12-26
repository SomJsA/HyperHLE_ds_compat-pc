/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Windows native controls: keep polling while stalled, but don't skip a
//! newly presented frame just because the previous poll was under 8.33 ms ago.
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Cadence {
    last_frame: u64,
}

impl Cadence {
    pub(crate) fn poll(
        &mut self,
        elapsed: Duration,
        frame: u64,
        limit: Option<f64>,
        native: bool,
    ) -> bool {
        let due = elapsed >= Duration::from_secs_f64(1.0 / 120.0);
        let next = native
            && frame != 0
            && frame != self.last_frame
            // At exactly 120 Hz QPC rounding can put a new frame just
            // under 8,333,333 ns. Accept it without polling twice.
            && limit.map_or(true, |fps| fps >= 120.0);
        if due || next {
            self.last_frame = frame;
            true
        } else {
            false
        }
    }
}

/// Optional two-second counters for comparing poll opportunities with guest
/// presents. Does not count queued input as a confirmed response by the game.
#[derive(Default)]
pub(crate) struct Counters {
    start: Option<u64>,
    previous: u64,
    elapsed: Duration,
    calls: u64,
    frames: u64,
}

impl Counters {
    pub(crate) fn record(
        &mut self,
        elapsed: Duration,
        frame: u64,
    ) -> Option<(u64, u64, u64, u128)> {
        if self.start.is_none() || frame < self.previous {
            *self = Self {
                start: Some(frame),
                previous: frame,
                ..Self::default()
            };
            return None;
        }
        self.calls += 1;
        self.frames += u64::from(frame != self.previous);
        self.previous = frame;
        self.elapsed += elapsed;
        if self.elapsed < Duration::from_secs(2) {
            return None;
        }
        let result = (
            self.start?,
            self.calls,
            self.frames,
            self.elapsed.as_micros(),
        );
        *self = Self {
            start: Some(frame),
            previous: frame,
            ..Self::default()
        };
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_first_call_of_a_fast_frame_bypasses_the_timer() {
        for limit in [None, Some(144.0), Some(240.0)] {
            let mut c = Cadence::default();
            for frame in 1..=160 {
                assert!(c.poll(Duration::from_micros(6250), frame, limit, true));
                assert!(!c.poll(Duration::from_millis(1), frame, limit, true));
            }
        }
    }

    #[test]
    fn capped_and_other_applications_retain_the_timer() {
        for (limit, native) in [
            (Some(30.0), true),
            (Some(60.0), true),
            (Some(70.0), true),
            (Some(119.0), true),
            (None, false),
        ] {
            let mut c = Cadence::default();
            assert!(!c.poll(Duration::from_micros(8333), 2, limit, native));
            assert!(c.poll(Duration::from_micros(8334), 2, limit, native));
        }
    }

    #[test]
    fn high_refresh_rounding_does_not_drop_fresh_frames() {
        for hz in [120, 144, 165, 240, 360, 480, 540, 1000] {
            let mut c = Cadence::default();
            let delta = Duration::from_nanos(1_000_000_000 / hz / 100 * 100);
            for frame in 1..=hz * 30 {
                assert!(c.poll(delta, frame, Some(hz as f64), true));
                assert!(!c.poll(Duration::ZERO, frame, Some(hz as f64), true));
            }
        }
    }

    #[test]
    fn counters_distinguish_repeated_polls_from_new_frames() {
        let mut c = Counters::default();
        assert_eq!(c.record(Duration::from_secs(6), 1), None);
        assert_eq!(c.record(Duration::from_secs(1), 1), None);
        assert_eq!(
            c.record(Duration::from_secs(1), 4),
            Some((1, 2, 1, 2_000_000))
        );
        assert_eq!(
            c.record(Duration::from_secs(2), 5),
            Some((4, 1, 1, 2_000_000))
        );
        assert_eq!(c.record(Duration::from_secs(2), 0), None);
    }

    #[test]
    fn loading_stalls_and_cap_changes() {
        let mut c = Cadence::default();
        assert!(!c.poll(Duration::ZERO, 0, None, true));
        assert!(c.poll(Duration::from_millis(10), 0, None, true));
        assert!(c.poll(Duration::from_millis(10), 12, Some(60.0), true));
        assert!(!c.poll(Duration::ZERO, 12, None, true));
        assert!(c.poll(Duration::from_millis(5), 13, None, true));
        assert!(!c.poll(Duration::from_millis(5), 14, Some(60.0), true));
        assert!(c.poll(Duration::from_millis(9), 14, Some(60.0), true));
        assert!(c.poll(Duration::from_millis(9), 14, None, true));
    }
}
