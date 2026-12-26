/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! This is separated out into its own package so that we can avoid rebuilding
//! PVRTDecompress more often than necessary, and to improve build-time
//! parallelism.

// Allow the crate to have a non-snake-case name (touchHLE).
// This also allows items in the crate to have non-snake-case names.
#![allow(non_snake_case)]

use std::ffi::c_void;

// See build.rs, lib.cpp and ../../../vendor/PVRTDecompress/PVRTDecompress.h
extern "C" {
    pub fn touchHLE_decompress_pvrtc(
        pvrtc_data: *const c_void,
        is_2bit: bool,
        width: u32,
        height: u32,
        rgba_data: *mut u8,
    ) -> u32;
}

#[cfg(all(windows, target_arch = "x86_64"))]
extern "C" {
    pub fn touchHLE_decompress_pvrtc_rows(
        pvrtc_data: *const c_void,
        is_2bit: bool,
        width: u32,
        height: u32,
        rgba_data: *mut u8,
    ) -> u32;
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod tests {
    use super::*;

    #[test]
    fn compare_rows_to_vendor() {
        let mut state = 0x2b15_ea13u32;
        for two in [false, true] {
            for (w, h) in [
                (1u32, 1u32), (4, 8), (16, 16), (64, 128), (128, 128),
                (256, 64), (1024, 32), (32, 512), (256, 256), (512, 1024),
                (4096, 64), (1024, 1024),
            ] {
                let size = w.max(if two { 16 } else { 8 }) * h.max(8) / if two { 4 } else { 2 };
                let input: Vec<u32> = (0..size / 4).map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state
                }).collect();
                let mut reference = vec![0x51ac_9001u32; (w * h + 2) as usize];
                let mut split = reference.clone();
                split[1..=w as usize * h as usize].fill(0x7cad_5d54);
                // Fresh input, disjoint output and a sentinel on each end.
                unsafe {
                    assert_eq!(touchHLE_decompress_pvrtc(
                        input.as_ptr().cast(), two, w, h, reference.as_mut_ptr().add(1).cast(),
                    ), size);
                    assert_eq!(touchHLE_decompress_pvrtc_rows(
                        input.as_ptr().cast(), two, w, h, split.as_mut_ptr().add(1).cast(),
                    ), size);
                }
                let first = split.iter().zip(&reference).position(|(a, b)| a != b);
                assert_eq!(first, None, "two={two} {w}x{h}");
                assert_eq!(split[0], 0x51ac_9001);
                assert_eq!(*split.last().unwrap(), 0x51ac_9001);
            }
        }
    }
}
