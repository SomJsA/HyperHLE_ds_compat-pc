"""Exploratory virtual-pad/keyboard stomp route on the real chapter-12 seed."""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, run_script

label = sys.argv[1]
mode = sys.argv[2] if len(sys.argv) > 2 else "stationary"
env = {}
if os.environ.get("PROBE_HD") == "1":
    env.update(TOUCHHLE_DS_CHAPTER_OVERLAY="1", TOUCHHLE_DS_SUBTITLE_OVERLAY="1", TOUCHHLE_DS_OBJECTIVE_OVERLAY="1", TOUCHHLE_DS_TUTORIAL_OVERLAY="1", TOUCHHLE_DS_QTE_OVERLAY="1")
if os.environ.get("PROBE_TRACE") == "1":
    env["TOUCHHLE_DS_FRONTEND_TRACE"] = "1"


def main():
    with Case(label, nav=True, text_language=os.environ.get("PROBE_TEXT_LANG", "en-original"),
              native_text_patch=False, env=env) as case:
        events = []
        def record(kind, value):
            events.append({"t": round(time.monotonic() - start, 3), "kind": kind, "value": value})
        start = time.monotonic()
        # Verified R86 chapter-12 navigation, stopping in playable state 0.
        case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSfrontendWidgets\] page=9 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=50)
        case.send("tap 240 299"); case.expect(r"DSstationState\].*state=0 ", timeout=25)
        time.sleep(2.0)
        case.capture("arrival")
        def probe(tag):
            mark = case.mark()
            case.send("probe")
            m = re.search(r"\[DSstationProbe\] player actor=0x[0-9a-f]+ world=0x[0-9a-f]+ pos=\[([^\]]+)\] right=\[([^\]]+)\] forward=\[([^\]]+)\]", case.log()[mark:])
            deadline = time.monotonic() + 4
            while not m and time.monotonic() < deadline and case.alive():
                time.sleep(0.1)
                m = re.search(r"\[DSstationProbe\] player actor=0x[0-9a-f]+ world=0x[0-9a-f]+ pos=\[([^\]]+)\] right=\[([^\]]+)\] forward=\[([^\]]+)\]", case.log()[mark:])
            if not m:
                raise RuntimeError("no player probe for " + tag)
            value = {"tag": tag, "pos": [float(x) for x in m[1].split(",")], "right": [float(x) for x in m[2].split(",")], "forward": [float(x) for x in m[3].split(",")]}
            record("probe", value)
            print("PROBE", tag, value, flush=True)
            return value
        def press(key, hold=0.11, after=0.3):
            mark = case.mark()
            case.send(f"pad {key} down"); time.sleep(hold); case.send(f"pad {key} up"); time.sleep(after)
            return mark
        def snapshot(tag):
            lines = [x for x in case.log().splitlines() if any(k in x for k in ("[DSpad]", "[DSqte]", "[DSnativeUI]", "[DSdeath]", "[DScombat]", "[DShud]", "[DSfire]", "DSstationState")) and "aim request ignored" not in x and "delayed aim release" not in x and "LT released" not in x]
            record("log", {"tag": tag, "lines": lines[-12:]})
            for line in lines[-8:]:
                print("  LOG", line[:220], flush=True)
        probe("arrival")
        # Attach the process-local SDL virtual pad with a release only.
        case.send("pad A up"); case.expect(r"\[DStestpad\] attached instance="); time.sleep(0.5)
        snapshot("after-attach")
        if mode in ("stationary", "stationary-e"):
            # Gamepad LB native stomp request while standing still in the store room.
            for n in range(3):
                mark = press("LB", 0.10, 0.0)
                time.sleep(0.22)
                case.capture(f"stomp-lb-{n+1}-early") if n == 0 else None
                time.sleep(0.9)
                snapshot(f"after LB {n+1}")
                probe(f"after-lb-{n+1}")
                time.sleep(0.6)
            # Keyboard E path through the ordinary action; no slash/stomp license expected here.
            mark = case.mark()
            case.send("action interact"); time.sleep(1.5)
            snapshot("after action interact")
            try:
                probe("after-interact")
            except Exception as error:
                record("probe-unavailable", str(error))
                print("  no player probe after interact (native modal may own input):", error, flush=True)
        elif mode == "map":
            # Walk away from the store and sample the real room/collision envelope.
            for t in (0.5, 1.0, 2.0, 3.0, 5.0, 7.0):
                case.send("stick 0 1")
                time.sleep(t if t == 0.5 else 0.5)
                case.send("stick 0 0")
                time.sleep(0.5)
                probe(f"back-hold-{t}")
                if t != 7.0:
                    # Re-apply backward input for the next increment; neutral
                    # between samples only so each probe is a settled position.
                    pass
            case.capture("back-end")
            case.send("stick 0 1"); time.sleep(1.5); case.send("stick 0 0"); time.sleep(0.6)
            probe("back-reapply")
        elif mode == "move":
            # Short controlled walks along each native axis, reporting real positions.
            for i, (x, y, hold) in enumerate([(0, -1, 0.6), (0, 1, 0.6), (1, 0, 0.5), (-1, 0, 0.5)]):
                case.send(f"stick {x} {y}"); time.sleep(hold); case.send("stick 0 0"); time.sleep(0.8)
                probe(f"walk-{x},{y}")
            case.capture("after-moves")
            snapshot("after-moves")
        result = case.finish()
        print("RESULT", result)
        (case.case / "events.json").write_text(json.dumps({"mode": mode, "events": events, "result": result}, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
