"""Near-wall/corner virtual controller LB matrix on the real chapter-12 seed.

Everything here is the process-local SDL test pad (ControllerButton/Axis
handling) or the diagnostic action request; no physical/host input is used.
"""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, run_script

label = sys.argv[1]
extra_pairs = int(os.environ.get("PROBE_REPEAT", "6"))


def main():
    with Case(label, nav=True, text_language="native", native_text_patch=False) as case:
        start = time.monotonic()
        events = []
        def record(kind, value):
            events.append({"t": round(time.monotonic() - start, 3), "kind": kind, "value": value})
        case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSfrontendWidgets\] page=9 "); time.sleep(1.4)
        case.send("tap 420 295"); case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=50)
        case.send("tap 240 299"); case.expect(r"DSstationState\].*state=0 ", timeout=25)
        time.sleep(1.8)
        case.send("pad A up"); case.expect(r"\[DStestpad\] attached instance="); time.sleep(0.4)
        def axis(name, value):
            case.send(f"pad-axis {name} {value}")
        def press(key, hold=0.10, after=0.22):
            mark = case.mark()
            case.send(f"pad {key} down"); time.sleep(hold); case.send(f"pad {key} up"); time.sleep(after)
            return mark
        def state_lines(mark):
            return [x for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSpad]", "[DSqte]", "[DSpadMove]", "[DScontrol] direction", "[DSdeath]")) and "aim request ignored" not in x and "delayed aim release" not in x and "LT released" not in x]
        def probe(tag):
            mark = case.mark()
            case.send("probe")
            pat = r"\[DSstationProbe\] player actor=0x[0-9a-f]+ world=0x[0-9a-f]+ pos=\[([^\]]+)\] right=\[([^\]]+)\] forward=\[([^\]]+)\]"
            m = None
            deadline = time.monotonic() + 4
            while time.monotonic() < deadline and case.alive():
                m = re.search(pat, case.log()[mark:])
                if m: break
                time.sleep(0.1)
            val = None if not m else {"pos": [float(x) for x in m[1].split(",")], "forward": [float(x) for x in m[3].split(",")]}
            record("probe", {"tag": tag, "value": val})
            print("PROBE", tag, val, flush=True)
            return val
        def log_events(tag, mark):
            lines = state_lines(mark)
            record("events", {"tag": tag, "lines": lines})
            for line in lines: print("  LOG", line[:230], flush=True)
        def hold_axis(name, value, seconds, settle=0.5):
            axis(name, value); time.sleep(seconds); axis(name, 0); time.sleep(settle)

        probe("start")
        # 1. Move to the rear wall with the virtual left stick; sample collision.
        hold_axis("LY", 32767, 3.0, 0.8)
        probe("rear-wall")
        case.capture("rear-wall")
        # 2. Stationary LB on the rear wall.
        for i in range(3):
            mark = press("LB", 0.10, 0.95)
            probe(f"rear-lb-{i+1}")
            log_events(f"rear-lb-{i+1}", mark)
            time.sleep(0.5)
        # 3. Keyboard-context E at the same wall (no HUD stomp/slash prompt).
        mark = case.mark(); case.send("action interact"); time.sleep(1.0)
        log_events("rear-interact", mark); probe("rear-after-interact")
        # 4. Strafe right into the side wall/corner, then LB.
        hold_axis("LX", 32767, 2.0, 0.8)
        probe("right-wall")
        case.capture("right-wall")
        for i in range(2):
            mark = press("LB", 0.10, 0.95)
            probe(f"right-lb-{i+1}"); log_events(f"right-lb-{i+1}", mark); time.sleep(0.4)
        # 5. Cross to the other side wall with held stick and repeated LB.
        axis("LX", -32767); time.sleep(2.2)
        probe("moving-left-mid")
        for i in range(extra_pairs):
            mark = press("LB", 0.08, 0.12)
            if i in (0, extra_pairs - 1):
                probe(f"moving-left-lb-{i+1}"); log_events(f"moving-left-lb-{i+1}", mark)
        axis("LX", 0); time.sleep(1.2)
        probe("left-wall-after-repeat")
        case.capture("left-wall-after-repeat")
        # 6. Repeated LB while moving forward along the wall into the corner.
        axis("LY", -32767); time.sleep(0.25)
        for i in range(extra_pairs):
            mark = press("LB", 0.08, 0.12)
            if i in (0, extra_pairs - 1):
                probe(f"moving-forward-lb-{i+1}"); log_events(f"moving-forward-lb-{i+1}", mark)
        axis("LY", 0); time.sleep(1.0)
        probe("after-forward-repeat")
        case.capture("after-forward-repeat")
        # 7. Legitimate idle recovery window.
        time.sleep(2.0)
        probe("recovered")
        case.capture("recovered")
        result = case.finish()
        print("RESULT", result)
        (case.case / "events.json").write_text(json.dumps({"events": events, "result": result}, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
