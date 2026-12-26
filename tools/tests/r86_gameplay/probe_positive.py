"""Positive-route exploration on private copies of the verified R86 seed.

Existing original slots in that seed are never changed in place. PROBE_EXE may
select one of our cached self-built runtimes; inputs are inbox/virtual pad only.
Usage: python probe_positive.py <label> <profile:1|2|3> [menu-only]
"""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, WORKTREE, run_script

label = sys.argv[1]
profile = int(sys.argv[2])
menu_only = len(sys.argv) > 3 and sys.argv[3] == "menu-only"
exe = Path(os.environ.get("PROBE_EXE", str(WORKTREE / "target/release/touchHLE.exe")))
trace = os.environ.get("PROBE_TRACE") == "1"


def main():
    env = {}
    if trace:
        env.update(TOUCHHLE_DS_FRONTEND_TRACE="1", TOUCHHLE_DS_STATION_TRACE="1")
    with Case(label, exe=exe, nav=True, text_language="native", native_text_patch=False, env=env) as case:
        start = time.monotonic()
        report = {"label": label, "profile": profile, "exe": case.exe_sha, "events": []}
        def event(kind, value):
            report["events"].append({"t": round(time.monotonic() - start, 2), "kind": kind, "value": value})
            print(kind, value, flush=True)
        time.sleep(1.0)
        case.capture("menu")
        case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.5)
        case.capture("profiles")
        x = {1: 88, 2: 240, 3: 390}[profile]
        before = case.mark()
        case.send(f"tap {x} 150")
        time.sleep(1.2)
        # A non-default card may need a second tap to open the mode page.
        if "page=9 " not in case.log()[before:]:
            case.send(f"tap {x} 150")
        deadline = time.monotonic() + 8
        while time.monotonic() < deadline and "page=9 " not in case.log()[before:]:
            time.sleep(0.3)
        time.sleep(1.4)
        log = case.log()
        pages = re.findall(r"\[DSfrontendWidgets\] page=(\d+) ", log)
        event("pages-after-profile", pages[-6:])
        case.capture("after-profile")
        if menu_only:
            report["result"] = case.finish(); print("RESULT", report["result"]); (case.case / "positive.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8"); return
        # Same native mode confirm as the verified R86 route.
        if "page=9 " in log:
            case.send("tap 420 295")
        tapped_continue = 0
        deadline = time.monotonic() + 75
        while time.monotonic() < deadline and case.alive():
            log = case.log()
            states = re.findall(r"\[DSstationState\][^\n]+state=(\d+)", log)
            ready = re.search(r"DSloadingUI\] owner=.* ready=true", log)
            if ready and states == [] and tapped_continue < 4 and time.monotonic() > start + 14:
                # Wait for the native continue prompt to settle, then single tap.
                time.sleep(1.0)
                case.send("tap 240 299"); tapped_continue += 1; event("continue-tap", tapped_continue)
            if states:
                break
            time.sleep(0.4)
        states = re.findall(r"\[DSstationState\][^\n]+state=(\d+)", case.log())
        event("states", states[-8:])
        event("pages", pages[-8:])
        time.sleep(1.2)
        case.capture("arrival")
        case.send("probe"); time.sleep(1.0)
        for line in [x for x in case.log().splitlines() if "DSstationProbe" in x or "DSstationState" in x or "DShudState" in x][-12:]:
            event("log", line[:260])
        event("tail", [x[:200] for x in case.log().splitlines() if any(k in x for k in ("DSloadingUI", "DSfrontendWidgets] page=", "DSnativeUI"))][-8:])
        case.capture("probed")
        report["result"] = case.finish()
        print("RESULT", report["result"], flush=True)
        (case.case / "positive.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
