"""Compare adjacent composed frames from the Windows F10 pixel dump.

python Compare-FrameDump.py pixels-000012345.csv [--roi left,top,right,bottom]
Requires NumPy. ROI is in pixels relative to the top-left of the game viewport.
The measured interval includes GL readback, not the subsequent BMP writes.
"""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct

import numpy as np


def load_bmp(path, width, height):
    # Read only the recorder's bottom-up, uncompressed 32-bit format.
    if not (0 < width <= 8192 and 0 < height <= 8192 and width * height <= 33554432):
        raise ValueError("invalid dimensions")
    size = 54 + width * height * 4
    if path.stat().st_size != size:
        raise ValueError(f"invalid BMP size: {path}")
    raw = path.read_bytes()
    fields = struct.unpack_from("<2sI4xIIIIHHI", raw)
    if fields != (b"BM", size, 54, 40, width, height, 1, 32, 0):
        raise ValueError(f"unsupported BMP header: {path}")
    # Alpha is not visible. Reversing RGB channel order doesn't change deltas.
    return np.frombuffer(raw, np.uint8, offset=54).reshape(height, width, 4)[::-1, :, :3]


def compare(index, roi=None):
    with index.open(encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f))
    if not 2 <= len(rows) <= 16384:
        raise ValueError("expected 2 to 16384 frames")
    previous = None
    last_ns = last_id = gaps = changed = significant = 0
    unique = set()
    pairs = []
    for row in rows:
        frame, ns, delta, x, y, w, h = (int(row[key]) for key in
            ("game_frame", "elapsed_ns", "delta_ns", "x", "y", "width", "height"))
        if previous is None:
            viewport = (x, y, w, h)
            left, top, right, bottom = roi or (0, 0, w, h)
            if not (0 <= left < right <= w and 0 <= top < bottom <= h):
                raise ValueError("ROI outside viewport")
        if (x, y, w, h) != viewport:
            raise ValueError("viewport changed during capture")
        if frame <= last_id or ns < last_ns or ns - last_ns != delta or (previous is None and ns):
            raise ValueError("invalid frame sequence or timestamps")
        image = load_bmp(index.parent / f"frame-{frame:09d}.bmp", w, h)
        image = np.ascontiguousarray(image[top:bottom, left:right])
        unique.add(hashlib.sha256(image).digest())
        if previous is not None:
            gaps += frame - last_id - 1
            diff = np.abs(image.astype(np.int16) - previous).max(axis=2)
            exact = int(np.count_nonzero(diff))
            strong = int(np.count_nonzero(diff >= 4))
            changed += int(exact > 0)
            significant += int(strong >= 32)
            pairs.append((last_id, frame, delta, exact, strong))
        last_id, last_ns, previous = frame, ns, image
    if last_ns <= 0:
        raise ValueError("empty time range")
    seconds = last_ns / 1e9
    return dict(viewport=viewport, roi=(left, top, right, bottom), frames=len(rows),
                seconds=seconds, missing_frame_ids=gaps, unique_rgb=len(unique),
                repeats=len(pairs)-changed, adjacent_changes=changed,
                substantial_changes=significant, captured_per_s=len(pairs)/seconds,
                changes_per_s=changed/seconds, substantial_per_s=significant/seconds), pairs


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv", type=Path)
    parser.add_argument("--roi", type=lambda s: tuple(map(int, s.split(","))))
    parser.add_argument("--pairs", type=Path, help="new per-pair CSV, never overwrite")
    args = parser.parse_args()
    summary, pairs = compare(args.csv, args.roi)
    if args.pairs:
        with args.pairs.open("x", newline="", encoding="utf-8") as f:
            writer = csv.writer(f)
            writer.writerow(["prev_frame", "frame", "delta_ns", "changed_pixels", "pixels_delta_ge_4"])
            writer.writerows(pairs)
    print(json.dumps(summary, indent=2))
