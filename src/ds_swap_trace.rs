// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Opt-in measurement of game-window swaps. SDL's return is not proof of a
//! display update. The guest present counter may also advance independently.
use std::cell::RefCell;
use std::sync::{atomic::Ordering, OnceLock};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
pub(crate) mod phases;
#[cfg(all(windows, feature = "r8-frame-costs"))]
pub(crate) mod costs;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Source {
    Composition,
    Eagl,
    NoContext,
    Synthetic,
}

#[derive(Debug)]
struct Sample {
    first_frame: u64,
    last_frame: u64,
    elapsed: Duration,
    swaps: u64,
    counts: [u64; 4],
    inside_swap: Duration,
    longest_swap: Duration,
    longest_gap: Duration,
    over_240: u64,
    outside_over_240: u64,
    over_240_swap_ge_1ms: u64,
    longest_outside: Duration,
}

struct Interval {
    start: Instant,
    previous: Instant,
    sample: Sample,
}

impl Interval {
    fn new(now: Instant, frame: u64) -> Self {
        Self {
            start: now,
            previous: now,
            sample: Sample {
                first_frame: frame,
                last_frame: frame,
                elapsed: Duration::ZERO,
                swaps: 0,
                counts: [0; 4],
                inside_swap: Duration::ZERO,
                longest_swap: Duration::ZERO,
                longest_gap: Duration::ZERO,
                over_240: 0,
                outside_over_240: 0,
                over_240_swap_ge_1ms: 0,
                longest_outside: Duration::ZERO,
            },
        }
    }

    // Count the half-open interval (last report, now]. Keep stalls in the
    // denominator and report the largest gap so paused runs can be excluded.
    fn record(
        &mut self,
        now: Instant,
        frame: u64,
        cost: Duration,
        source: Source,
    ) -> Option<Sample> {
        if frame < self.sample.last_frame {
            *self = Self::new(now, frame);
            return None;
        }
        let s = &mut self.sample;
        s.last_frame = frame;
        s.swaps += 1;
        s.counts[source as usize] += 1;
        s.inside_swap += cost;
        s.longest_swap = s.longest_swap.max(cost);
        // A return-to-return interval ends with this swap. The remainder
        // includes guest work, other GL calls and OS scheduling/waits.
        let gap = now.duration_since(self.previous);
        let outside = gap.saturating_sub(cost);
        const BUDGET_NS: u128 = 1_000_000_000 / 240;
        if gap.as_nanos() > BUDGET_NS {
            s.over_240 += 1;
            s.over_240_swap_ge_1ms += u64::from(cost >= Duration::from_millis(1));
        }
        s.outside_over_240 += u64::from(outside.as_nanos() > BUDGET_NS);
        s.longest_outside = s.longest_outside.max(outside);
        s.longest_gap = s.longest_gap.max(gap);
        self.previous = now;
        s.elapsed = now.duration_since(self.start);
        if s.elapsed < Duration::from_secs(2) {
            return None;
        }
        Some(std::mem::replace(self, Self::new(now, frame)).sample)
    }
}

#[inline]
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("TOUCHHLE_DS_SWAP_TRACE").as_deref() == Ok("1"))
}

#[inline]
pub(crate) fn measure(source: Source, swap: impl FnOnce()) {
    if !enabled() {
        return swap();
    }
    let start = Instant::now();
    #[cfg(target_os = "windows")]
    let finish_phases = phases::before_swap(start);
    swap();
    let now = Instant::now();
    let frame = crate::window::DS_FRAME_COUNTER.load(Ordering::Relaxed);
    #[cfg(target_os = "windows")]
    finish_phases(source, frame, now);
    // Once initialized, disabled tracing needs no timer or I/O. A renderer worker
    // keeps its own series. Do not sum guest counters across worker threads.
    thread_local! {
        static WINDOW: RefCell<Option<Interval>> = const { RefCell::new(None) };
    }
    let sample = WINDOW.with(|local| {
        let mut state = local.borrow_mut();
        match state.as_mut() {
            Some(window) => window.record(now, frame, now.duration_since(start), source),
            None => {
                *state = Some(Interval::new(now, frame));
                None
            }
        }
    });
    if let Some(s) = sample {
        echo!(
            "[DSswap] thread={:?} start_frame={} end_frame={} guest_calls={} swaps={} ca={} eagl={} no_context={} synthetic={} wall_us={} swap_us={} max_swap_us={} max_gap_us={} over_240={} outside_over_240={} over_240_swap_ge_1ms={} max_outside_us={}",
            std::thread::current().id(), s.first_frame, s.last_frame,
            s.last_frame - s.first_frame, s.swaps, s.counts[Source::Composition as usize], s.counts[Source::Eagl as usize],
            s.counts[Source::NoContext as usize], s.counts[Source::Synthetic as usize], s.elapsed.as_micros(),
            s.inside_swap.as_micros(), s.longest_swap.as_micros(), s.longest_gap.as_micros(),
            s.over_240, s.outside_over_240, s.over_240_swap_ge_1ms, s.longest_outside.as_micros()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_gaps_attribute_only_the_current_swap_and_keep_long_stalls() {
        let t = Instant::now();
        let mut w = Interval::new(t, 0);
        let ns = Duration::from_nanos;
        let mut at = t;
        for (i, (gap, cost)) in [
            (4_166_666, 0),
            (4_166_667, 1),
            (5_000_000, 2_000_000),
            (6_000_000, 999_999),
        ].into_iter().enumerate() {
            at += ns(gap);
            assert!(w.record(at, 1 + i as u64, ns(cost), Source::Eagl).is_none());
        }
        let s = w.record(at + ns(2_000_000_000), 5, ns(200_000), Source::Eagl).unwrap();
        assert_eq!((s.over_240, s.outside_over_240, s.over_240_swap_ge_1ms), (4, 2, 1));
        assert_eq!(s.longest_outside, ns(1_999_800_000));
        assert_eq!(w.sample.over_240, 0);
    }

    #[test]
    fn counts_returned_swaps_independently_of_guest_calls() {
        let t = Instant::now();
        let mut w = Interval::new(t, 100);
        let ms = Duration::from_millis;
        assert!(w
            .record(t + ms(1000), 100, ms(9), Source::Composition)
            .is_none());
        let sample = w.record(t + ms(2000), 101, ms(2), Source::Eagl).unwrap();
        assert_eq!(
            (sample.first_frame, sample.last_frame, sample.swaps),
            (100, 101, 2)
        );
        assert_eq!(sample.counts, [1, 1, 0, 0]);
        assert_eq!(sample.inside_swap, ms(11));
        assert_eq!(sample.longest_swap, ms(9));
        let next = w
            .record(t + ms(5500), 108, ms(4), Source::NoContext)
            .unwrap();
        assert_eq!(
            (next.first_frame, next.last_frame, next.swaps),
            (101, 108, 1)
        );
        assert_eq!(next.counts, [0, 0, 1, 0]);
        assert_eq!(next.elapsed, ms(3500));
        assert_eq!(next.longest_gap, ms(3500));
        assert_eq!(next.inside_swap, ms(4));
    }

    #[test]
    fn counter_reset_starts_a_fresh_interval() {
        let t = Instant::now();
        let mut w = Interval::new(t, 20);
        let second = Duration::from_secs(1);
        assert!(w.record(t + second, 21, second, Source::Eagl).is_none());
        assert!(w
            .record(t + 2 * second, 0, second, Source::Composition)
            .is_none());
        let s = w
            .record(t + 4 * second, 3, second, Source::Synthetic)
            .unwrap();
        assert_eq!(s.counts, [0, 0, 0, 1]);
        assert_eq!((s.first_frame, s.last_frame, s.swaps), (0, 3, 1));
    }
}
