// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Optional Windows timing for one present thread. Thread cycles are raw
//! counters only. A wall-time spike without extra cycles may be a wait or
//! preemption, not proof of its cause. Do not score this diagnostic run.
use super::Source;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn GetCurrentProcessorNumber() -> u32;
    fn QueryThreadCycleTime(handle: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
}

#[derive(Clone, Copy)]
struct Stamp {
    when: Instant,
    cycles: Option<u64>,
    processor: u32,
}

impl Stamp {
    fn capture(when: Instant) -> Self {
        let mut count = 0;
        // SAFETY: same-thread pseudo handle, writable u64, no retained pointers.
        unsafe {
            let ok = QueryThreadCycleTime(GetCurrentThread(), &mut count);
            Self {
                when,
                cycles: (ok != 0).then_some(count),
                processor: GetCurrentProcessorNumber(),
            }
        }
    }

    fn cycles_since(self, before: Self) -> i128 {
        self.cycles
            .zip(before.cycles)
            .and_then(|(n, p)| n.checked_sub(p))
            .map(i128::from)
            .unwrap_or(-1)
    }
}

/// One invocation of the frame cap. These durations are nested in to_swap_ns.
/// A late arrival happens *before* sleep, a late wake requires an actual sleep.
#[derive(Default)]
struct Pacing {
    requested: Duration,
    slept: Duration,
    wake_late: Duration,
    arrived_late: Duration,
}

impl Pacing {
    fn observe(start: Instant, target: Instant, woke: Option<Instant>) -> Self {
        Self {
            requested: if woke.is_some() {
                target.saturating_duration_since(start)
            } else {
                Duration::ZERO
            },
            slept: woke
                .map(|v| v.saturating_duration_since(start))
                .unwrap_or_default(),
            wake_late: woke
                .map(|v| v.saturating_duration_since(target))
                .unwrap_or_default(),
            arrived_late: start.saturating_duration_since(target),
        }
    }
}

#[derive(Default)]
struct Period {
    last: Option<(u64, Stamp)>,
    present: Option<(u64, Stamp)>,
    poll_time: Duration,
    polls: u32,
    pacing: Pacing,
    guest: Pacing,
    host: Pacing,
    host_count: u32,
}

struct Row {
    frame: u64,
    stamps: [Stamp; 4],
    polls: u32,
    pacing: Pacing,
    guest: Pacing,
    host: Pacing,
    host_count: u32,
    poll_time: Duration,
}

impl Period {
    fn finish(&mut self, source: Source, frame: u64, start: Stamp, end: Stamp) -> Option<Row> {
        let old = std::mem::take(self);
        // Don't bridge over composition, synthetic swaps, mismatched
        // threads, repeated guest presents, or a failed/skipped swap.
        if !matches!(source, Source::Eagl) {
            return None;
        }
        let (id, present) = old.present?;
        if id != frame || present.when > start.when || start.when > end.when {
            return None;
        }
        self.last = Some((frame, end));
        let (prev_id, prev) = old.last?;
        if prev_id.checked_add(1) != Some(frame) || prev.when > present.when {
            return None;
        }
        Some(Row {
            frame,
            stamps: [prev, present, start, end],
            polls: old.polls,
            pacing: old.pacing,
            guest: old.guest,
            host: old.host,
            host_count: old.host_count,
            poll_time: old.poll_time,
        })
    }
}

struct Journal {
    period: Period,
    writer: BufWriter<File>,
    left: u32,
}

impl Journal {
    fn open() -> io::Result<Self> {
        let path = std::env::var_os("TOUCHHLE_DS_FRAME_PHASES").unwrap_or_default();
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        writeln!(writer, "frame,to_present_ns,to_swap_ns,swap_ns,polls,poll_ns,to_present_cycles,to_swap_cycles,swap_cycles,cpu_prev,cpu_present,cpu_submit,cpu_end,cap_request_ns,cap_actual_ns,cap_wake_late_ns,cap_arrival_late_ns,guest_request_ns,guest_yield_ns,guest_late_ns,guest_arrival_late_ns,host_sleeps,host_request_ns,host_slept_ns,host_wake_late_ns")?;
        writer.flush()?;
        Ok(Self {
            period: Period::default(),
            writer,
            left: 180_000,
        })
    }

    fn write(&mut self, row: Row) -> io::Result<()> {
        let [a, b, c, d] = row.stamps;
        writeln!(
            self.writer,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            row.frame,
            (b.when - a.when).as_nanos(),
            (c.when - b.when).as_nanos(),
            (d.when - c.when).as_nanos(),
            row.polls,
            row.poll_time.as_nanos(),
            b.cycles_since(a),
            c.cycles_since(b),
            d.cycles_since(c),
            a.processor,
            b.processor,
            c.processor,
            d.processor,
            row.pacing.requested.as_nanos(),
            row.pacing.slept.as_nanos(),
            row.pacing.wake_late.as_nanos(),
            row.pacing.arrived_late.as_nanos(),
            row.guest.requested.as_nanos(),
            row.guest.slept.as_nanos(),
            row.guest.wake_late.as_nanos(),
            row.guest.arrived_late.as_nanos(),
            row.host_count,
            row.host.requested.as_nanos(),
            row.host.slept.as_nanos(),
            row.host.wake_late.as_nanos()
        )?;
        self.left -= 1;
        if self.left % 256 == 0 {
            self.writer.flush()?;
        }
        Ok(())
    }
}

thread_local! {
    static JOURNAL: RefCell<Option<Journal>> = const { RefCell::new(None) };
}

#[inline]
fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| super::enabled() && std::env::var_os("TOUCHHLE_DS_FRAME_PHASES").is_some())
}

#[inline]
pub(crate) fn present(frame: u64, now: Instant) {
    #[cfg(feature = "r8-frame-costs")]
    super::costs::present(frame);
    if !enabled() {
        return;
    }
    // Only the first actual guest-present thread may open the file, once.
    static OPENED: std::sync::Once = std::sync::Once::new();
    JOURNAL.with(|slot| {
        OPENED.call_once(|| match Journal::open() {
            Ok(journal) => *slot.borrow_mut() = Some(journal),
            Err(err) => eprintln!("[DSphases] disabled: {}", err),
        });
        if let Some(j) = slot.borrow_mut().as_mut() {
            j.period.present = Some((frame, Stamp::capture(now)));
        }
    });
}

pub(crate) struct Poll(Instant);

#[inline]
pub(crate) fn poll(now: Instant) -> Option<Poll> {
    enabled().then(|| Poll(now))
}

impl Drop for Poll {
    fn drop(&mut self) {
        JOURNAL.with(|slot| {
            if let Some(j) = slot.borrow_mut().as_mut() {
                j.period.poll_time += self.0.elapsed();
                j.period.polls = j.period.polls.saturating_add(1);
            }
        });
    }
}

#[inline]
pub(crate) fn pacing(start: Instant, target: Instant, slept: bool) {
    if !enabled() {
        return;
    }
    let observed = Pacing::observe(start, target, slept.then(Instant::now));
    JOURNAL.with(|slot| {
        if let Some(j) = slot.borrow_mut().as_mut() {
            j.period.pacing = observed;
        }
    });
}

/// The normal CLI limiter yields a guest thread *after* its swap. Its
/// elapsed time includes running other guest threads. The next CSV row
/// covers that interval. Ignore nested presentation across the yield.
#[inline]
pub(crate) fn guest_pacing(frame: u64, start: Instant, target: Instant, yielded: bool) {
    if !enabled() {
        return;
    }
    let observed = Pacing::observe(start, target, yielded.then(Instant::now));
    JOURNAL.with(|slot| {
        if let Some(j) = slot.borrow_mut().as_mut() {
            if j.period.last.is_some_and(|(id, _)| id == frame) {
                j.period.guest = observed;
            }
        }
    });
}

/// A real OS sleep for the guest scheduler. This can overlap guest_yield_ns.
#[inline]
pub(crate) fn host_sleep_start() -> Option<Instant> {
    enabled().then(Instant::now)
}

pub(crate) fn host_sleep_end(start: Instant, delay: Duration) {
    let end = Instant::now();
    JOURNAL.with(|slot| {
        if let Some(j) = slot.borrow_mut().as_mut() {
            j.period
                .add_host_sleep(delay, end.saturating_duration_since(start));
        }
    });
}

impl Period {
    fn add_host_sleep(&mut self, delay: Duration, elapsed: Duration) {
        self.host_count = self.host_count.saturating_add(1);
        self.host.requested = self.host.requested.saturating_add(delay);
        self.host.slept = self.host.slept.saturating_add(elapsed);
        self.host.wake_late = self
            .host
            .wake_late
            .saturating_add(elapsed.saturating_sub(delay));
    }
}

pub(super) fn before_swap(now: Instant) -> impl FnOnce(Source, u64, Instant) {
    let start = enabled().then(|| Stamp::capture(now));
    move |source, frame, end| {
        let Some(start) = start else { return };
        JOURNAL.with(|slot| {
            let mut guard = slot.borrow_mut();
            let Some(j) = guard.as_mut() else { return };
            let row = j.period.finish(source, frame, start, Stamp::capture(end));
            if let Some(row) = row {
                if let Err(err) = j.write(row) {
                    eprintln!("[DSphases] stopped: {}", err);
                    *guard = None;
                } else if j.left == 0 {
                    *guard = None;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pacing_separates_late_arrival_late_wakeup_and_skipped_sleep() {
        let base = Instant::now();
        let delta = Duration::from_millis(10);
        let cap = base + delta;
        let p = Pacing::observe(base, cap, Some(cap + delta));
        assert_eq!(
            (p.requested, p.slept, p.wake_late, p.arrived_late),
            (delta, delta * 2, delta, Duration::ZERO)
        );
        let p = Pacing::observe(cap + delta, cap, None);
        assert_eq!(p.arrived_late, delta);
        assert!(p.slept.is_zero() && p.wake_late.is_zero() && p.requested.is_zero());
        let p = Pacing::observe(cap - Duration::from_micros(50), cap, None);
        assert!(p.requested.is_zero() && p.slept.is_zero() && p.arrived_late.is_zero());
    }

    #[test]
    fn nested_host_sleep_keeps_individual_late_wakes_and_resets() {
        let mut p = Period::default();
        let d = Duration::from_millis(3);
        p.add_host_sleep(d, d * 2);
        p.add_host_sleep(d, Duration::ZERO);
        assert_eq!(p.host_count, 2);
        assert_eq!(p.host.requested, d * 2);
        assert_eq!(p.host.slept, d * 2);
        assert_eq!(p.host.wake_late, d);
        let _ = std::mem::take(&mut p);
        assert_eq!(p.host_count, 0);
        assert!(p.host.wake_late.is_zero());
    }

    #[test]
    fn only_pair_consecutive_guest_returns_and_do_not_add_nested_poll() {
        let start = Instant::now();
        let at = |t| Stamp {
            when: start + Duration::from_nanos(t),
            cycles: Some(t * 2),
            processor: 1,
        };
        let mut w = Period::default();
        for f in 1..=7 {
            w.present = Some((f, at(10 * f + 1)));
            w.poll_time = Duration::from_nanos(4);
            w.polls = 1;
            if f == 2 || f == 6 {
                w.pacing.slept = Duration::from_nanos(1);
            }
            let source = if f == 3 {
                Source::Synthetic
            } else {
                Source::Eagl
            };
            let row = w.finish(
                source,
                if f == 5 { 4 } else { f },
                at(10 * f + 2),
                at(10 * f + 4),
            );
            assert_eq!(row.is_some(), matches!(f, 2 | 7));
            if let Some(row) = row {
                let [a, b, c, d] = row.stamps;
                assert_eq!((d.when - a.when).as_nanos(), 10);
                assert_eq!(
                    (b.cycles_since(a), c.cycles_since(b), d.cycles_since(c)),
                    (14, 2, 4)
                );
                assert_eq!(row.poll_time.as_nanos(), 4);
                assert_eq!(row.polls, 1);
                assert_eq!(row.pacing.slept.as_nanos(), u128::from(f == 2));
            }
        }
    }

    #[test]
    fn unknown_or_decreasing_cycles_are_not_treated_as_zero_work() {
        let t = Stamp {
            when: Instant::now(),
            processor: 0,
            cycles: Some(9),
        };
        assert_eq!(Stamp { cycles: None, ..t }.cycles_since(t), -1);
        assert_eq!(
            Stamp {
                cycles: Some(8),
                ..t
            }
            .cycles_since(t),
            -1
        );
        assert_eq!(t.cycles_since(t), 0);
    }
}
