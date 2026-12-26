// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Windows-only diagnostic. Wall times of *synchronous host calls*, not
//! GPU time. The JIT row measures emulator execution up to its next exit.
//! Rows cover consecutive guest present entries on this OS thread. They
//! include the preceding presentation work, unlike the swap return journal.
//! No guest data, file names, forced flushes or readbacks are captured.
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Jit,
    Sleep,
    Open,
    Read,
    Write,
    Sweep,
    Buffer,
    Draw,
    Upload,
    Compile,
    Readback,
    Resolve,
    Copy,
    GuestTextures,
    GuestDraw,
    Cast,
    TextureSync,
    PvCacheRead,
    PvCacheWrite,
    PvDecode,
    PvSoftware,
    OpeningMip,
    Thread3Yield,
}

const LABELS: [&str; Kind::Thread3Yield as usize + 1] = [
    "jit", "sleep", "open", "read", "write", "sweep", "buffer", "draw", "upload", "compile",
    "readback", "resolve", "copy",
    // Outer wall times can include the inner GL counters. Never sum them.
    "guest_tex", "guest_draw", "dynamic_cast",
    "tex_sync", "pv_read", "pv_write", "pv_decode", "pv_software", "opening_mip", "tid3_yield",
];

#[derive(Default, Clone, Copy)]
struct Cost {
    calls: u64,
    total: u64,
    peak: u64,
    detail: u32,
}

impl Cost {
    fn record(&mut self, ns: u64, detail: u32) {
        self.calls += 1;
        self.total = self.total.saturating_add(ns);
        if ns > self.peak {
            self.peak = ns;
            self.detail = detail;
        }
    }
}

// The guest PC after an ARM SVC points at the following instruction.
// Count by dispatch site *and* return site. A single fast import can have
// many unrelated callers, and the same thunk can resume many functions.
#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
struct ExitKey {
    tid: usize,
    code: i32,
    site: u32,
    lr: u32,
}
#[derive(Default, Copy, Clone)]
struct Bucket {
    key: ExitKey,
    count: u64,
    first_entry: u32,
    ns: u64,
    symbol: &'static str,
}
const CAP: usize = 8192;
struct Exits {
    bins: Vec<Bucket>,
    active: Vec<usize>,
    missed: u64,
    recorded: usize,
}
impl Exits {
    fn new() -> Self {
        Self {
            bins: vec![Bucket::default(); CAP],
            active: Vec::with_capacity(CAP),
            missed: 0,
            recorded: 0,
        }
    }
    #[inline]
    fn hit(&mut self, key: ExitKey, entry: u32, ns: u64, symbol: &'static str) {
        let hash =
            key.site.rotate_left(13) ^ key.lr ^ (key.code as u32).rotate_left(8) ^ key.tid as u32;
        let base = (hash.wrapping_mul(0x9e3779b9) >> (32 - CAP.trailing_zeros())) as usize;
        for i in 0..16 {
            let index = (base + i) & (CAP - 1);
            let bin = &mut self.bins[index];
            if bin.count == 0 {
                self.active.push(index);
                *bin = Bucket {
                    key,
                    count: 1,
                    first_entry: entry,
                    ns,
                    symbol,
                };
                return;
            }
            if bin.key == key {
                bin.count += 1;
                bin.ns = bin.ns.saturating_add(ns);
                return;
            }
        }
        self.missed += 1;
    }

    fn end(
        &mut self,
        out: &mut impl Write,
        frame: u64,
        contiguous: bool,
        calls: u64,
    ) -> io::Result<()> {
        // Bound the artifact even for a pathologically slow scene. Retain
        // the total and collision count separately from the top 32 bins.
        if contiguous && calls > 0 && (calls >= 10_000 || frame % 128 == 0) && self.recorded < 2048
        {
            let bins = &self.bins;
            self.active
                .sort_unstable_by_key(|&i| (std::cmp::Reverse(bins[i].count), i));
            for &i in self.active.iter().take(32) {
                let b = &bins[i];
                let s = b.symbol.replace('"', "\"\"").replace(['\n', '\r'], " ");
                writeln!(
                    out,
                    "{frame},{calls},{},{},{},0x{:08x},0x{:08x},0x{:08x},{},{},\"{s}\"",
                    self.missed,
                    b.key.tid,
                    b.key.code,
                    b.key.site,
                    b.key.lr,
                    b.first_entry,
                    b.count,
                    b.ns
                )?;
            }
            self.recorded += 1;
            if calls >= 10_000 {
                out.flush()?;
            }
        }
        for i in self.active.drain(..) {
            self.bins[i].count = 0;
        }
        self.missed = 0;
        Ok(())
    }
}

struct Journal {
    exits: Exits,
    detail: BufWriter<File>,
    previous: u64,
    costs: [Cost; LABELS.len()],
    file: BufWriter<File>,
    left: usize,
}

impl Journal {
    fn open(frame: u64) -> io::Result<Self> {
        let path = std::env::var_os("TOUCHHLE_DS_FRAME_COSTS").unwrap_or_default();
        let mut file = BufWriter::with_capacity(
            128 * 1024,
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path)?,
        );
        write!(file, "frame")?;
        for name in LABELS {
            write!(file, ",{name}_calls,{name}_ns,{name}_peak_ns,{name}_arg")?;
        }
        writeln!(file)?;
        file.flush()?;
        let mut detail = BufWriter::with_capacity(
            64 * 1024,
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(std::path::Path::new(&path).with_extension("exits.csv"))?,
        );
        writeln!(
            detail,
            "frame,total,dropped,tid,code,site,lr,first_entry,count,jit_ns,symbol"
        )?;
        detail.flush()?;
        Ok(Self {
            exits: Exits::new(),
            detail,
            previous: frame,
            costs: Default::default(),
            file,
            left: 180_000,
        })
    }

    fn next(&mut self, frame: u64) -> io::Result<()> {
        let start = std::mem::replace(&mut self.previous, frame);
        let costs = std::mem::take(&mut self.costs);
        let contiguous = start.checked_add(1) == Some(frame);
        self.exits.end(
            &mut self.detail,
            frame,
            contiguous,
            costs[Kind::Jit as usize].calls,
        )?;
        if !contiguous {
            return Ok(());
        }
        write!(self.file, "{frame}")?;
        for c in costs {
            write!(
                self.file,
                ",{},{},{},{}",
                c.calls, c.total, c.peak, c.detail
            )?;
        }
        writeln!(self.file)?;
        self.left -= 1;
        if self.left % 256 == 0 {
            self.file.flush()?;
            self.detail.flush()?;
        }
        Ok(())
    }
}

thread_local! {
    static JOURNAL: RefCell<Option<Journal>> = const { RefCell::new(None) };
}

#[inline]
fn enabled() -> bool {
    static YES: OnceLock<bool> = OnceLock::new();
    *YES.get_or_init(|| std::env::var_os("TOUCHHLE_DS_FRAME_COSTS").is_some())
}

pub(crate) fn present(frame: u64) {
    if !enabled() {
        return;
    }
    static OPEN: std::sync::Once = std::sync::Once::new();
    JOURNAL.with(|slot| {
        let mut journal = slot.borrow_mut();
        OPEN.call_once(|| match Journal::open(frame) {
            Ok(j) => *journal = Some(j),
            Err(e) => eprintln!("[DScost] not recording: {e}"),
        });
        if let Some(j) = journal.as_mut() {
            if let Err(e) = j.next(frame) {
                eprintln!("[DScost] stopped: {e}");
                *journal = None;
            } else if j.left == 0 {
                *journal = None;
            }
        }
    });
}

pub(crate) struct Sample(Kind, u32, Instant, Option<u64>);

#[inline]
pub(crate) fn start(kind: Kind, detail: u32) -> Option<Sample> {
    enabled().then(|| Sample(kind, detail, Instant::now(), None))
}

impl Sample {
    pub(crate) fn stop_timer(&mut self) {
        self.3 = Some(self.2.elapsed().as_nanos() as u64);
    }

    pub(crate) fn exit(&self, tid: usize, code: i32, site: u32, lr: u32, symbol: &'static str) {
        let ns = self.3.unwrap_or_default();
        JOURNAL.with(|slot| {
            if let Some(j) = slot.borrow_mut().as_mut() {
                j.exits.hit(
                    ExitKey {
                        tid,
                        code,
                        site,
                        lr,
                    },
                    self.1,
                    ns,
                    symbol,
                );
            }
        });
    }
}
impl Drop for Sample {
    fn drop(&mut self) {
        let dt = self.3.unwrap_or_else(|| self.2.elapsed().as_nanos() as u64);
        JOURNAL.with(|slot| {
            if let Some(j) = slot.borrow_mut().as_mut() {
                j.costs[self.0 as usize].record(dt, self.1);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exits_keep_callers_distinct_and_drop_partial_intervals() {
        let k = ExitKey {
            tid: 3,
            code: 11,
            site: 4096,
            lr: 8192,
        };
        let mut exits = Exits::new();
        let mut csv = Vec::new();
        exits.hit(k, 1234, 99, "partial");
        exits.end(&mut csv, 128, false, 1).unwrap();
        assert!(csv.is_empty());
        for i in 0..10_001 {
            exits.hit(
                ExitKey {
                    lr: 8192 + (i % 2),
                    ..k
                },
                3456,
                1,
                "a\"b",
            );
        }
        exits.end(&mut csv, 129, true, 10_001).unwrap();
        let csv = String::from_utf8(csv).unwrap();
        let rows: Vec<_> = csv.lines().collect();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].contains(",0x00002000,0x00000d80,5001,5001,\"a\"\"b\""));
        assert!(rows[1].contains(",0x00002001,0x00000d80,5000,5000,"));
        assert!(exits.active.is_empty());
    }

    #[test]
    fn exit_collisions_are_never_assigned_to_an_unrelated_site() {
        let mut exits = Exits::new();
        for tid in 0..20 {
            exits.hit(
                ExitKey {
                    tid,
                    lr: tid as u32,
                    ..ExitKey::default()
                },
                0,
                0,
                "",
            );
        }
        assert_eq!((exits.active.len(), exits.missed), (16, 4));
        assert!(exits.active.iter().all(|&i| exits.bins[i].count == 1));
    }

    #[test]
    fn only_the_largest_call_supplies_the_detail() {
        let mut c = Cost::default();
        for (dt, arg) in [(0, 1), (90, 2), (30, 3)] {
            c.record(dt, arg);
        }
        assert_eq!((c.calls, c.total, c.peak, c.detail), (3, 120, 90, 2));
    }
}
