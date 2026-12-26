"""Reach playable state 0 in the chapter-1 tutorial from the historical seed."""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, run_script

label = sys.argv[1]
env = {}
if os.environ.get("PROBE_ASSIST") == "1":
    env["TOUCHHLE_DS_TEST_ASSIST"] = "1"


def main():
    with Case(label, seed="ch1-tutorial", nav=True, text_language="native", native_text_patch=False, env=env,
              ready_pattern=r"\[DSfrontendWidgets\] page=(?:5|7) ") as case:
        start = time.monotonic()
        events = []
        def record(kind, value):
            events.append({"t": round(time.monotonic() - start, 3), "kind": kind, "value": value})
        case.pause(1)
        case.capture("menu")
        case.send("tap 240 177")  # BTN_NORMAL
        time.sleep(0.8)
        case.send("tap 420 295")  # BTN_OK
        # Poll the state log; the intro cinematic is state 29, not playable.
        seen = []
        deadline = time.monotonic() + 50
        while time.monotonic() < deadline and case.alive():
            m = re.findall(r"\[DSstationState\] frame=\d+ player=\S+ hud=\d+ state=(\d+)", case.log())
            seen = m
            if m and int(m[-1]) in (0,):
                break
            if m and len(m) >= 1 and int(m[-1]) == 29:
                # A touch during the opening cinematic; keep a bounded cadence.
                case.sequence += 1
                seq = case.sequence
                step = case.case / "next-control.txt"
                step.write_text(f"{seq} tap 240 299\n", encoding="ascii")
                try: step.replace(case.inbox)
                except PermissionError: time.sleep(.1)
                time.sleep(2.5)
            else:
                time.sleep(.3)
        record("states", seen)
        print("STATES", seen, flush=True)
        time.sleep(1.0)
        case.capture("after-cinematic")
        case.send("probe"); time.sleep(1.0)
        lines = [x for x in case.log().splitlines() if "DSstationProbe" in x or "DSstationState" in x]
        for line in lines[-8:]: print("  LOG", line[:240])
        state = re.findall(r"\[DSstationState\][^\n]+", case.log())
        record("final", state[-3:])
        result = case.finish()
        print("RESULT", result)
        (case.case / "events.json").write_text(json.dumps({"events": events, "result": result}, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
