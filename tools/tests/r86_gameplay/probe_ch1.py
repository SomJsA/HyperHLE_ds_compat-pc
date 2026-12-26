"""Exploratory chapter-1 tutorial/first-enemy seed with virtual inputs."""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, run_script

label = sys.argv[1]
mode = sys.argv[2] if len(sys.argv) > 2 else "view"
env = {}
if os.environ.get("PROBE_TRACE") == "1":
    env.update(TOUCHHLE_DS_FRONTEND_TRACE="1", TOUCHHLE_DS_STATION_TRACE="1")


def main():
    with Case(label, seed="ch1-tutorial", nav=True, text_language="native", native_text_patch=False, env=env,
              ready_pattern=r"\[DSfrontendWidgets\] page=(?:5|7) ") as case:
        events = []
        start = time.monotonic()
        def record(kind, value):
            events.append({"t": round(time.monotonic() - start, 3), "kind": kind, "value": value})
        case.pause(1)
        case.capture("menu")
        if "page=7 " in case.log():
            # The historical tutorial seed lands on the difficulty choices.
            case.send("tap 240 177")  # BTN_NORMAL
            time.sleep(0.8)
            case.capture("difficulty-normal")
            case.send("tap 420 295")  # BTN_OK
        else:
            case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.5); case.capture("profiles")
            case.send("tap 420 295"); case.expect(r"DSfrontendWidgets\] page=9 "); time.sleep(1.5); case.capture("play")
            case.send("tap 420 295")
        if mode != "menu":
            # Loading may present a Continue prompt without DSloadingUI ready.
            deadline = time.monotonic() + 35
            while time.monotonic() < deadline and "DSloadingUI" not in case.log() and not re.search(r"DSstationState\].*state=\d", case.log()):
                time.sleep(0.2)
            record("loading-markers", [x[:220] for x in case.log().splitlines() if "DSloadingUI" in x][:5])
            time.sleep(2.0)
            case.capture("after-wait")
            # If the loading UI confirms it is ready, click its native continue position.
            if "ready=true" in case.log() or True:
                case.send("tap 240 299")
            time.sleep(3.0)
            case.capture("play-arrival")
            log = case.log()
            print("TAIL", [x[:200] for x in log.splitlines() if re.search(r"DSstationState|DSloadingUI|DSnativeUI|DShud|DScontrol", x)][-10:])
            case.send("probe")
            time.sleep(1.0)
            case.capture("probe-view")
            lines = [x for x in case.log().splitlines() if "DSstationProbe" in x or "DSstationState" in x]
            for line in lines[-8:]:
                print("  LOG", line[:240])
            log = case.log()
            print("DInput", [x[:160] for x in log.splitlines() if "DSfont-key" in x or "DSfont-role" in x or "DSinput-atlas" in x][-8:])
        result = case.finish()
        print("RESULT", result)
        (case.case / "events.json").write_text(json.dumps({"mode": mode, "events": events, "result": result}, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
