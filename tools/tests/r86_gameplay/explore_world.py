"""Exploratory navigation on the original early-game profile (private copy).

Diagnostic `look`/`stick` vectors orient and walk the character to locate a real
StompBox/corpse area. They are NOT used as proof of licensed LB/E dispatch;
that evidence is captured by probe_melee.py with virtual LB/E only.
Usage: python explore_world.py <label> <exe-key: probe|baseline> <plan>
"""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, WORKTREE, RUNTIMES, run_script

label, exe_key, plan = sys.argv[1:4]
EXES = {
    "probe": RUNTIMES / "2783ab339fd7/Game/touchHLE.exe",
    "diag": WORKTREE / "target/release/touchHLE.exe",
    "baseline": RUNTIMES / "86770a8fe3a4/Game/touchHLE.exe",
}


def main():
    env = {}
    if os.environ.get("FORWARDERS") == "1":
        env["TOUCHHLE_DS_LOG_FORWARDERS"] = "1"
    with Case(label, exe=EXES[exe_key], nav=True, text_language="native", native_text_patch=False, env=env) as case:
        start = time.monotonic()
        log = []
        def say(*args):
            msg = " ".join(str(x) for x in args)
            log.append({"t": round(time.monotonic() - start, 2), "msg": msg})
            print(msg, flush=True)
        time.sleep(1.0)
        case.send("tap 65 287"); case.expect(r"DSfrontendWidgets\] page=6 "); time.sleep(1.4)
        before = case.mark()
        profile = int(os.environ.get("PROFILE", "3"))
        card_x = {1: 88, 2: 240, 3: 390}[profile]
        case.send(f"tap {card_x} 150"); time.sleep(1.2)
        if "page=9 " not in case.log()[before:]:
            case.send(f"tap {card_x} 150")
        case.expect(r"DSfrontendWidgets\] page=9 ", start=before, timeout=10)
        time.sleep(1.4)
        case.send("tap 420 295")
        case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=40)
        time.sleep(1.2); case.send("tap 240 299")
        case.expect(r"DSstationState\].*state=0 ", timeout=25, start=before)
        time.sleep(2.0)
        case.capture("start")
        case.send("pad A up"); case.expect(r"\[DStestpad\] attached instance="); time.sleep(0.4)
        def probe(tag, capture=True):
            mark = case.mark(); case.send("probe")
            time.sleep(0.8)
            block = case.log()[mark:]
            m = re.search(r"\[DSstationProbe\] player actor=0x[0-9a-f]+ world=0x[0-9a-f]+ pos=\[([^\]]+)\] right=\[([^\]]+)\] forward=\[([^\]]+)\]", block)
            c = re.search(r"\[DSstationProbe\] combat [^\n]+", block)
            st = re.findall(r"\[DSstationState\] frame=\d+ player=\S+ hud=\d+ state=(\d+)[^\n]*", block)
            if m:
                say("PROBE", tag, "pos", m[1], "forward", m[3], "state", st[-1] if st else None, "combat", c.group(0) if c else None)
            else:
                say("PROBE", tag, "NO_PLAYER", c.group(0) if c else None)
            if capture:
                case.capture(tag)
        def axis(name, value, hold=None):
            case.send(f"pad-axis {name} {value}")
            if hold is not None:
                time.sleep(hold); case.send(f"pad-axis {name} 0"); time.sleep(0.4)
        def look(x, y=0.0):
            case.send(f"look {x} {y}"); time.sleep(0.6)
        def stick(x, y, seconds):
            case.send(f"stick {x} {y}"); time.sleep(seconds); case.send("stick 0 0"); time.sleep(0.7)
        def press(key, hold=0.12, after=0.3):
            mark = case.mark(); case.send(f"pad {key} down"); time.sleep(hold); case.send(f"pad {key} up"); time.sleep(after)
            lines = [x[:260] for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSpad]", "[DSqte]", "[DShud]", "[DScombat]", "[DSdeath]", "DSstationState")) and "aim request ignored" not in x and "delayed aim" not in x and "LT released" not in x]
            for line in lines: say("  LOG", line)
            return mark
        probe("arrive0")
        if plan == "orient":
            # Try a modest right-stick-equivalent diagnostic look; record forward.
            case.send("look 30 0"); time.sleep(0.8)
            probe("look-pos30")
            case.send("look -30 0"); time.sleep(0.8)
            probe("look-back-neg30", capture=False)
            # Try right vertical look slightly.
            case.send("look 0 15"); time.sleep(0.8)
            probe("look-y-pos15")
            case.send("look 0 -15"); time.sleep(0.8)
            probe("look-y-back", capture=False)
            # Walk backward away from control panel with native stick diagnostic.
            stick(0, 1, 1.2)
            probe("walk-backward")
            # Use virtual pad axis for real controller movement check.
            axis("LY", 32767, 0.8)
            probe("pad-back-0.8")
        elif plan == "turn":
            n = int(sys.argv[4]) if len(sys.argv) > 4 else 4
            step = float(sys.argv[5]) if len(sys.argv) > 5 else 30.0
            for i in range(n):
                case.send(f"look {step} 0"); time.sleep(0.9)
                probe(f"turn-{i+1}")
        elif plan in ("interact-route", "interact-route-tour"):
            # args: look-steps, forward chunks. First activate the nearby native panel with E action.
            n = int(sys.argv[4]); holds = [float(x) for x in sys.argv[5:]]
            mark = case.mark(); case.send("action interact"); time.sleep(3.0)
            for line in [x[:260] for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSpad]", "[DSqte]", "[DShud]", "[DSstationState]", "[DSfade]", "[DStransition]", "interact")) and "aim request" not in x][-10:]: say("  ACT", line)
            probe("after-interact")
            for i in range(n):
                case.send("look 30 0"); time.sleep(0.35)
            case.send("look 0 0"); time.sleep(0.5)
            probe("heading")
            for i, seconds in enumerate(holds):
                stick(0, -1, seconds)
                probe(f"forward-{i+1}")
            if plan == "interact-route-tour":
                steps = int(os.environ.get("TOUR_STEPS", "16")); step = float(os.environ.get("TOUR_STEP", "30"))
                for i in range(steps):
                    case.send(f"look {step} 0"); time.sleep(0.9)
                    probe(f"tour-{i+1}")
            if os.environ.get("LOCATE") == "1":
                case.send("action locator"); time.sleep(1.0)
                case.capture("locator"); probe("locator", capture=False)
                time.sleep(2.0)
            if os.environ.get("POST_HOLDS"):
                for i, seconds in enumerate(float(x) for x in os.environ["POST_HOLDS"].split(",")):
                    stick(0, -1, seconds)
                    probe(f"post-{i+1}")
                    if os.environ.get("EACH_POST") == "1":
                        m0 = case.mark(); case.send("action interact"); time.sleep(1.6)
                        for line in [x[:230] for x in case.log()[m0:].splitlines() if "[DSe]" in x or "[DSstationState]" in x]:
                            say("  EACH", f"post-{i+1}", line)
            if os.environ.get("EXTRA_VECS"):
                for i, item in enumerate(os.environ["EXTRA_VECS"].split(";")):
                    x, y, seconds = (float(v) for v in item.split(","))
                    stick(x, y, seconds)
                    probe(f"extra-{i+1}")
                    if os.environ.get("EACH_EXTRA") == "1":
                        m0 = case.mark(); case.send("action interact"); time.sleep(1.6)
                        for line in [x2[:240] for x2 in case.log()[m0:].splitlines() if "[DSe]" in x2 or "[DSstationState]" in x2]:
                            say("  EACH", f"extra-{i+1}", line)
            if os.environ.get("END_LOOK"):
                for i, step in enumerate(float(v) for v in os.environ["END_LOOK"].split(",")):
                    case.send(f"look {step} 0"); time.sleep(0.9)
                    probe(f"look-{i+1}")
                    if os.environ.get("END_INTERACT") == "1":
                        m0 = case.mark(); case.send("action interact"); time.sleep(1.6)
                        for line in [x[:240] for x in case.log()[m0:].splitlines() if "[DSe]" in x or "[DSstationState]" in x]:
                            say("  END", f"look-{i+1}", line)
            if os.environ.get("AFTER_LOOK_HOLDS"):
                for i, seconds in enumerate(float(v) for v in os.environ["AFTER_LOOK_HOLDS"].split(",")):
                    stick(0, -1, seconds)
                    probe(f"after-look-{i+1}")
            if os.environ.get("FINAL_INTERACT") == "1":
                case.send("action interact"); time.sleep(3.0)
                for line in [x[:280] for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSe]", "[DShud]", "[DSpad]", "DSstationState")) and "aim request" not in x and "interact via engine: code=0x10 fwd=0x32053da0" not in x][-10:]: say("  FINAL", line)
                probe("after-final-interact")
        elif plan == "route":
            # args: look-steps (each +30), then forward-walk chunks in seconds.
            n = int(sys.argv[4]); holds = [float(x) for x in sys.argv[5:]]
            for i in range(n):
                case.send("look 30 0"); time.sleep(0.35)
            case.send("look 0 0"); time.sleep(0.5)
            probe("heading")
            for i, seconds in enumerate(holds):
                stick(0, -1, seconds)
                probe(f"forward-{i+1}")
        elif plan == "walk":
            # pairs encoded via remaining args x,y,seconds
            args = [float(x) for x in sys.argv[4:]]
            for i in range(0, len(args), 3):
                stick(args[i], args[i + 1], args[i + 2])
                probe(f"walk-{i//3+1}")
        result = case.finish()
        say("RESULT", result)
        (case.case / "explore.json").write_text(json.dumps({"plan": plan, "log": log, "result": result}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run_script(main))
