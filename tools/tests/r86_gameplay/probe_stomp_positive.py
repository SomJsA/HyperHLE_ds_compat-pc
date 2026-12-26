"""Licensed stomp on a real native GameObjectStompBox (private R86 seed copy).

The diagnostic stick only walks the character into range. The attack itself is
dispatched by a process-local SDL virtual LB or the normal E/interact action.
Usage: python probe_stomp_positive.py <label> <lb|e> [exe-key: diag|baseline]
"""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, RUNTIMES, WORKTREE, run_script

label, mode = sys.argv[1:3]
exe_key = sys.argv[3] if len(sys.argv) > 3 else "diag"
exe = {
    "diag": WORKTREE / "target/release/touchHLE.exe",
    "baseline": RUNTIMES / "86770a8fe3a4/Game/touchHLE.exe",
    "previous": RUNTIMES / "2783ab339fd7/Game/touchHLE.exe",
}[exe_key]


def main():
    with Case(label, exe=exe, nav=True, text_language="native", native_text_patch=False, env={}) as case:
        start = time.monotonic()
        report = {"label": label, "mode": mode, "exe_sha256": case.exe_sha, "events": []}
        def record(kind, value):
            report["events"].append({"t": round(time.monotonic() - start, 3), "kind": kind, "value": value})
        def lines_since(mark, needles):
            return [x[:360] for x in case.log()[mark:].splitlines() if any(k in x for k in needles)]
        case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSfrontendWidgets\] page=9 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=50)
        time.sleep(1.2); case.send("tap 240 299"); case.expect(r"DSstationState\].*state=0 ", timeout=25)
        time.sleep(2.0); case.capture("arrival")
        case.send("pad A up"); case.expect(r"\[DStestpad\] attached instance="); time.sleep(0.4)

        def sample(tag, capture=True, wait=0.75):
            mark = case.mark(); case.send("probe"); time.sleep(wait)
            block = case.log()[mark:]
            pos = re.search(r"\[DSstationProbe\] player actor=0x[0-9a-f]+ world=0x[0-9a-f]+ pos=\[([^\]]+)\] right=\[([^\]]+)\] forward=\[([^\]]+)\]", block)
            combat = re.search(r"\[DSstationProbe\] combat ([^\n]+)", block)
            world = re.search(r"\[DSstationProbe\] world=0x[0-9a-f]+ enemies_active=(\d+)", block)
            boxes = re.findall(r"\[DSactorProbe\] stompbox ([^\n]+)", block)
            value = {"tag": tag, "pos": [float(x) for x in pos[1].split(",")] if pos else None,
                     "forward": [float(x) for x in pos[3].split(",")] if pos else None,
                     "combat": combat[1] if combat else None, "enemies_active": int(world[1]) if world else None,
                     "stompboxes": sorted(set(boxes))}
            record("probe", value); print("PROBE", tag, value, flush=True)
            if capture:
                case.capture(tag)
            return value

        sample("arrival-probe", capture=False)
        samples = []
        for i in range(8):
            case.send("stick -1 0"); time.sleep(0.2); case.send("stick 0 0"); time.sleep(0.7)
            current = sample(f"approach-{i+1}")
            samples.append(current)
            if exe_key == "baseline" and i == 3:
                break
            if current["combat"] and "stomp_enabled=1" in current["combat"]:
                break
        if exe_key != "baseline" and not (samples and samples[-1]["combat"] and "stomp_enabled=1" in samples[-1]["combat"]):
            raise RuntimeError("real StompBox did not publish stomp_enabled=1 at this position")
        before = sample("before-action", capture=False)
        mark = case.mark(); press_t = time.monotonic()
        if mode == "lb":
            case.send("pad LB down"); time.sleep(0.11); case.send("pad LB up")
        elif mode == "e":
            case.send("action interact")
        else:
            raise ValueError(mode)
        # Observe native transitions while the animation is in flight; no input
        # is sent in this window other than read-only probes/screenshots.
        time.sleep(0.12); case.capture("action-early")
        time.sleep(0.20)
        seen = {}
        for _ in range(16):
            for line in case.log()[mark:].splitlines():
                m = re.search(r"\[DSstationState\] frame=(\d+) player=\S+ hud=\d+ state=(\d+)", line)
                if m:
                    seen[m[1]] = {"frame": int(m[1]), "state": int(m[2]), "t": round(time.monotonic() - press_t, 3)}
            time.sleep(0.1)
        during = sample("after-early-window", capture=False)
        time.sleep(1.2)
        after = sample("settled")
        transitions = [seen[k] for k in sorted(seen, key=int)]
        record("during", {"transitions": transitions, "probe": during})
        record("after", after)
        # Prove the avatar still accepts ordinary movement after the animation.
        case.send("stick 1 0"); time.sleep(0.2); case.send("stick 0 0"); time.sleep(0.7)
        moved = sample("walk-away")
        relevant = lines_since(mark, ["[DScontrol]", "[DSpad]", "[DSqte]", "[DSe]", "[DSstationState]", "[DScombat]", "[DSdeath]", "[DShud]", "[DSgauge]"])
        record("native_lines", relevant)
        print("DISPATCH", {"transitions": transitions, "before": before, "during": during, "after": after, "moved": moved}, flush=True)
        for line in relevant[:18]:
            print("  NATIVE", line[:280], flush=True)
        result = case.finish(); record("result", result); print("RESULT", result, flush=True)
        (case.case / "positive-stomp.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
