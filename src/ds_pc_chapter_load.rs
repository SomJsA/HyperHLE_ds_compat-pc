//! Bounded chapter-load fixes for the original 1.3.34 executable on Win64.
//! No write to guest state, no completion shortcut, no changes to the clock.
use crate::Environment;
use std::cell::Cell;
use std::time::Duration;

thread_local! {
    // HLE calls and guest coroutines run on the thread entering Environment::run.
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static PARALLEL_PVRTC: Cell<bool> = const { Cell::new(false) };
}

// Only missing overrides enable the verified default. Reject invalid and
// non-Unicode values rather than accidentally turning the path on.
fn switch_enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_none_or(|v| v == "1")
}

pub(crate) fn requested(name: &str) -> bool {
    switch_enabled(std::env::var_os(name).as_deref())
}

pub(crate) fn arm(env: &Environment) {
    let verified = env.bins.first().and_then(|bin| bin.executable_sha256)
        == Some(crate::ds_pc_jit_prewarm::ORIGINAL_1_3_34_SHA256);
    let on = verified && requested("TOUCHHLE_DS_PC_LOAD_PACING");
    ACTIVE.set(on);
    let rows = on && requested("TOUCHHLE_DS_PC_PVRTC_ROWS");
    PARALLEL_PVRTC.set(rows);
    if verified {
        echo!("[DSload-pacing] verified=1.3.34 enabled={} pvrtc_rows={}", on, rows);
    }
}

pub(crate) fn parallel_pvrtc() -> bool {
    PARALLEL_PVRTC.get()
}

pub(crate) fn active() -> bool {
    ACTIVE.get()
}

// On this route, opening hundreds of individual tiny files serially costs
// more than decoding these levels from the original data. Do not evict or
// rewrite the existing cache entries. Large image levels still use disk.
pub(crate) fn small_level(width: u32, height: u32) -> bool {
    width > 0 && height > 0 && width <= 256 && height <= 256
}

// 1.3.34 LoadTaskGameWorld::UpdateRender calls im::Task::UpdateRender.
// Only its idle (ThreadMonitor::Poll returned false) branch reaches this
// exact call to IThread::Sleep. Distinguish the separate cache task, audio,
// and ordinary waits even when they use the same nanosleep stub.
fn world_idle_chain(fp: u32, lr: u32, read: impl Fn(u32) -> Option<u32>) -> Option<()> {
    if fp < 0x1000 || fp & 3 != 0 || lr != 0x0047_47d4 {
        return None;
    }
    let caller = read(fp)?;
    if caller <= fp || caller & 3 != 0 || caller - fp > 256 {
        return None;
    }
    (read(fp.checked_add(4)?)? == 0x0047_afd8
        && read(caller.checked_add(4)?)? == 0x000d_3b6c
        && read(0x0047_47d0)? == 0xeb11_2272
        && read(0x0047_afd4)? == 0xebff_e5ed
        && read(0x000d_3b68)? == 0xeb0e_9cff)
        .then_some(())
}

pub(crate) fn world_idle_wait(env: &mut Environment, duration: Duration) -> Duration {
    if !active() || !(49_999_990..=50_000_010).contains(&duration.as_nanos()) {
        return duration;
    }
    let regs = *env.cpu.regs();
    let read = |at| {
        let bytes = env
            .mem
            .get_bytes_fallible(crate::mem::ConstVoidPtr::from_bits(at), 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    if world_idle_chain(regs[7], regs[14], read).is_none() {
        return duration;
    }
    // Still yield to the loader. It owns all progress and readiness checks.
    static LOG: std::sync::Once = std::sync::Once::new();
    LOG.call_once(|| {
        echo!(
            "[DSload-pacing] verified world idle poll {}ns -> 4000us frame={}",
            duration.as_nanos(),
            crate::window::DS_FRAME_COUNTER.load(std::sync::atomic::Ordering::Relaxed)
        )
    });
    Duration::from_millis(4)
}

// Only used by the controller handoff, after the world has a non-null
// player. Look for the exact same aligned words as ds_sweep_vptr, but do
// one bounds check per live range. The order matters to the original lookup.
// No addresses survive this synchronous invocation.
pub(crate) fn handoff_candidates(env: &Environment, want: u32) -> Option<Vec<u32>> {
    if !active() || want != 0x00a7_d1e8 {
        return None;
    }
    #[cfg(feature = "r8-frame-costs")]
    let _cost = crate::ds_swap_trace::costs::start(crate::ds_swap_trace::costs::Kind::Sweep, want);
    let mut hits = Vec::new();
    let mut end = 0u64;
    for (base, count) in env.mem.iter_used_ranges() {
        if u64::from(base) < end {
            return None;
        }
        end = u64::from(base) + u64::from(count);
        let ptr = crate::mem::ConstVoidPtr::from_bits(base);
        let bytes = env.mem.get_bytes_fallible(ptr, count)?;
        if bytes.len() != count as usize || end > (1u64 << 32) {
            return None;
        }
        gather_words(bytes, base, want, &mut hits);
        if hits.len() == 512 {
            break;
        }
    }
    Some(hits)
}

fn gather_words(bytes: &[u8], base: u32, want: u32, hits: &mut Vec<u32>) {
    let needle = want.to_le_bytes();
    let mut groups = bytes.chunks_exact(16);
    for (i, b) in groups.by_ref().enumerate() {
        // Bitwise OR lets LLVM check all four candidates together.
        if (b[0..4] == needle) | (b[4..8] == needle) | (b[8..12] == needle) | (b[12..16] == needle)
        {
            for (lane, v) in b.chunks_exact(4).enumerate() {
                if v == needle {
                    hits.push(base + (i * 16 + lane * 4) as u32);
                    if hits.len() == 512 {
                        return;
                    }
                }
            }
        }
    }
    let tail = groups.remainder();
    for (lane, v) in tail.chunks_exact(4).enumerate() {
        if v == needle {
            hits.push(base + (bytes.len() - tail.len() + lane * 4) as u32);
            if hits.len() == 512 {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_chain_tests_verified_defaults_and_rollback() {
        use std::ffi::OsStr;
        assert!(switch_enabled(None));
        assert!(switch_enabled(Some(OsStr::new("1"))));
        for value in ["0", "", "on", "true", " 1", "10"] {
            assert!(!switch_enabled(Some(OsStr::new(value))));
        }
    }

    #[test]
    fn loading_chain_tests_only_verified_world_poll() {
        let frame = [
            (0x3000, 0x301c),
            (0x3004, 0x47afd8),
            (0x3020, 0xd3b6c),
            (0x4747d0, 0xeb112272),
            (0x47afd4, 0xebffe5ed),
            (0xd3b68, 0xeb0e9cff),
        ];
        let read = |at| frame.iter().find(|&&(a, _)| a == at).map(|&(_, x)| x);
        assert!(world_idle_chain(0x3000, 0x4747d4, read).is_some());
        assert!(world_idle_chain(0x3000, 0x4747d0, read).is_none());
        for (bad, _) in frame {
            assert!(
                world_idle_chain(0x3000, 0x4747d4, |a| if a == bad { None } else { read(a) })
                    .is_none()
            );
            assert!(world_idle_chain(0x3000, 0x4747d4, |a| if a == bad {
                Some(0xee9ac)
            } else {
                read(a)
            })
            .is_none());
        }
        assert!(world_idle_chain(u32::MAX - 7, 0x4747d4, |_| Some(u32::MAX - 3)).is_none());
    }

    #[test]
    fn loading_chain_tests_word_order_and_boundaries() {
        let needle = 0x00a7_d1e8u32;
        let mut data = vec![0u8; 8261];
        for offset in [0, 4, 8, 12, 19, 44, 4092, 4096, 8188, 8192, 8256] {
            data[offset..offset + 4].copy_from_slice(&needle.to_le_bytes());
        }
        for size in [
            0, 1, 3, 4, 7, 11, 15, 16, 17, 18, 47, 48, 4095, 4096, 4097, 4100, 8191, 8196, 8259,
            8261,
        ] {
            let mut got = Vec::new();
            gather_words(&data[..size], 0x3000, needle, &mut got);
            let expected: Vec<u32> = data[..size]
                .chunks_exact(4)
                .enumerate()
                .filter(|(_, q)| *q == needle.to_le_bytes())
                .map(|(i, _)| 0x3000 + (i * 4) as u32)
                .collect();
            assert_eq!(got, expected);
        }
        let mut full = vec![0x2000];
        gather_words(&needle.to_le_bytes().repeat(513), 0x3000, needle, &mut full);
        assert_eq!(full.len(), 512);
        assert_eq!(full[511], 0x3000 + 510 * 4);
    }

    #[test]
    fn loading_chain_tests_small_texture_boundary() {
        for dim in [1, 2, 8, 128, 256] {
            assert!(small_level(dim, dim));
        }
        for dim in [0, 257, 512, u32::MAX] {
            assert!(!small_level(dim, 64));
            assert!(!small_level(64, dim));
        }
    }
}
