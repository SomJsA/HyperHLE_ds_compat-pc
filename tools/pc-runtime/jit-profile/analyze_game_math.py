"""Attribute 1.3.34 ARM samples from analyze_jit_samples to math functions.

Use with the original, unmodified armv7 manifest and image. No guest code runs.
A count is a sampled main-thread IP, including waits and preemption. Native
skinning, renderer work, and dispatcher time are outside the ARM histogram.
"""
import argparse
from bisect import bisect_right
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import struct

from analyze_jit_samples import join

MANIFEST_SHA = "198c39243ea43197144bafce36e0dbc0604f660f303647432f4b9ede04158769"
IMAGE_SHA = "4732db2574300a5407b783c72e0caa6002e961441379cbb86ef5780fa06d36f0"


def verified(path, expected):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"Unrecognized 1.3.34 input: {path.name}")
    return data


def load_text(path):
    manifest = json.loads(verified(path, MANIFEST_SHA))
    binary = verified(path.parent / "guest-armv7.macho", IMAGE_SHA)
    image = manifest["image"]
    text = next(s for s in image["executable_sections"] if s["name"] == "__text")
    low = text["vm_address"]
    high = low + text["size"]
    names = {}
    # ARM32 LC_SYMTAB, only after checking the exact slice above.
    offset = 28
    for _ in range(struct.unpack_from("<I", binary, 16)[0]):
        cmd, size = struct.unpack_from("<II", binary, offset)
        if cmd == 2:
            start, count, strings, _ = struct.unpack_from("<4I", binary, offset + 8)
            for index in range(count):
                key, kind, section, _, address = struct.unpack_from(
                    "<IBBHI", binary, start + 12 * index)
                if kind & 0xE0 or kind & 0x0E != 0x0E or section != text["section"]:
                    continue
                name = binary[strings + key:binary.index(b"\0", strings + key)]
                if name and not name.startswith((b"$", b"ltmp", b"Ltmp")):
                    names.setdefault(address & ~1, name.decode("utf8", "replace"))
            break
        offset += size
    if not names:
        raise ValueError("No text symbols")
    # Unnamed function starts are boundaries too. Never attribute them to
    # whichever named function happened to precede them.
    starts = set(names) | {pc & ~1 for pc in image["function_starts"]}
    return sorted(pc for pc in starts if low <= pc < high), high, names


def classify(name):
    if not name:
        return "unnamed_or_outside"
    if "OptimizedSkinningEngine" in name:
        return "skinning"
    if not re.match(r"^__ZNK?\d+bt[A-Z]", name):
        return "other_symbols"
    for part, group in (("VoronoiSimplexSolver", "simplex"),
                        ("SequentialImpulseConstraintSolver", "constraints"),
                        ("Support", "support"), ("Aabb", "aabb")):
        if part in name:
            return "bullet." + group
    return "bullet.other"


def summarize(report, text):
    starts, high, names = text
    matched = Counter()
    functions = Counter()
    count = report["samples"]
    jit = report["categories"].get("jit", 0)
    if report["map_limited"] or not 0 <= jit <= count or count == 0:
        raise ValueError("Truncated map or invalid sample count")
    for label, samples in report["arm_block_histogram"].items():
        if not re.fullmatch(r"0x[0-9A-Fa-f]{8}", label) or samples < 1:
            raise ValueError("Invalid ARM histogram")
        pc = int(label, 16) & ~1
        at = bisect_right(starts, pc) - 1
        address = starts[at] if at >= 0 and pc < high else None
        name = names.get(address)
        group = classify(name)
        matched[group] += samples
        if group.startswith("bullet."):
            functions[(address, name)] += samples
    if sum(matched.values()) > jit:
        raise ValueError("ARM histogram exceeds the number of JIT samples")
    return dict(pid=report["pid"], total=count, jit=jit, arm=sum(matched.values()),
                missing=report["missing_contexts"], per_group=dict(matched),
                bullet=sum(functions.values()), top=[
                    dict(address=f"0x{address:08x}", name=name, samples=n)
                    for (address, name), n in functions.most_common(12)
                ])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("record", type=Path)
    args = parser.parse_args()
    text = load_text(args.manifest)
    report = join(args.record / "jit-map.tsv", args.record / "jit-sample.bin")
    print(json.dumps(summarize(report, text), indent=2))


if __name__ == "__main__":
    main()
