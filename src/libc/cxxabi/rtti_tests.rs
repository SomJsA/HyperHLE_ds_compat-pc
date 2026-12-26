/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use super::{rtti_kind, rtti_offsets, RttiKind};
use crate::dyld::Dyld;
use crate::mem::{Mem, MutPtr};

const VT: [u32; 3] = [0x2000, 0x3000, 0x4000];
const DERIVED: u32 = 0x5010;
const CHILD: u32 = 0x5100;
const LEFT: u32 = 0x5200;
const RIGHT: u32 = 0x5300;
const OTHER: u32 = 0x5400;

fn words(mem: &mut Mem, base: u32, data: &[u32]) {
    for (i, &v) in data.iter().enumerate() {
        mem.write(MutPtr::<u32>::from_bits(base + i as u32 * 4), v);
    }
}

// Original single-target traversal, independent of the paired search.
fn one(mem: &Mem, ti: u32, target: u32, depth: u32) -> Option<i32> {
    if depth > 16 || ti == 0 {
        return None;
    }
    if ti == target {
        return Some(0);
    }
    match rtti_kind(mem, VT, ti) {
        RttiKind::Si(b) => one(mem, b, target, depth + 1),
        RttiKind::Vmi(bases) => {
            for (b, flags) in bases {
                if flags & 2 != 0 && flags & 1 == 0 {
                    if let Some(d) = one(mem, b, target, depth + 1) {
                        return Some((flags >> 8).wrapping_add(d));
                    }
                }
            }
            None
        }
        _ => None,
    }
}

#[test]
fn rtti_paired_walk_preserves_first_public_path_and_live_memory() {
    let mut mem = Mem::new();
    mem.set_null_segment_size(0x1000);
    // Private and virtual appearances of OTHER must both be ignored.
    // The first public path to LEFT goes through CHILD, not the last slot.
    words(
        &mut mem,
        DERIVED,
        &[
            VT[2] + 8,
            0,
            0,
            5,
            OTHER,
            0,
            OTHER,
            3,
            CHILD,
            0x1002,
            RIGHT,
            0xfffff802,
            LEFT,
            0x2002,
        ],
    );
    words(&mut mem, CHILD, &[VT[1], 0, LEFT]);
    words(&mut mem, LEFT, &[VT[0] + 8]);
    words(&mut mem, RIGHT, &[VT[0]]);
    words(&mut mem, OTHER, &[0]);
    assert_eq!(
        rtti_offsets(&mem, VT, DERIVED, [LEFT, RIGHT]),
        [Some(16), Some(-8)]
    );
    assert_eq!(
        rtti_offsets(&mem, VT, DERIVED, [OTHER, DERIVED]),
        [None, Some(0)]
    );
    for src in [LEFT, RIGHT, CHILD, OTHER, DERIVED, 0] {
        for dst in [LEFT, RIGHT, CHILD, OTHER, DERIVED, 0] {
            assert_eq!(
                rtti_offsets(&mem, VT, DERIVED, [src, dst]),
                [one(&mem, DERIVED, src, 0), one(&mem, DERIVED, dst, 0)]
            );
        }
    }
    words(&mut mem, CHILD + 8, &[OTHER]);
    assert_eq!(
        rtti_offsets(&mem, VT, DERIVED, [LEFT, OTHER]),
        [Some(32), Some(16)]
    );
    words(&mut mem, DERIVED + 12, &[65]);
    assert_eq!(rtti_offsets(&mem, VT, DERIVED, [LEFT, OTHER]), [None, None]);
}

#[test]
fn rtti_table_belongs_to_linker_and_depth_is_bounded() {
    let mut linked = Dyld::new();
    linked.rtti_vtables = VT;
    let fresh = Dyld::new();
    let mut mem = Mem::new();
    mem.set_null_segment_size(0x1000);
    for i in 0..=17 {
        let ti = LEFT + i * 16;
        words(&mut mem, ti, &[VT[1] + 8, 0, ti + 16]);
    }
    let targets = [LEFT + 16 * 16, LEFT + 17 * 16];
    assert_eq!(
        rtti_offsets(&mem, linked.rtti_vtables, LEFT, targets),
        [Some(0), None]
    );
    assert_eq!(
        rtti_offsets(&mem, fresh.rtti_vtables, LEFT, targets),
        [None, None]
    );
    words(&mut mem, LEFT + 8, &[LEFT]);
    assert_eq!(rtti_offsets(&mem, VT, LEFT, targets), [None, None]);
    assert_eq!(rtti_offsets(&mem, VT, 0, [0, 0]), [None, None]);
}
