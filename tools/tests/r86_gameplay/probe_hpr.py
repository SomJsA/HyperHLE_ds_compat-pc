"""Heavy Pulse Rifle native store comparison: before, buy attempts, exit, reload.

Runs two isolated processes over a private copy of the verified R86 chapter-12
seed. The second process copies the first process's post-run saves. Uses only
the verified route, process-local SDL virtual pad and read-only SBIN parsing.
"""
import json
import os
from pathlib import Path
import re
import sys
import time
from harness import Case, advance_to_station, run_script, SEEDS, WORKTREE, RUNS
sys.path.insert(0, str(WORKTREE / "tools/save-lab"))
from sbin import Document


def save_state(var: Path):
    out = {}
    for name in ("00_CheckpointSave.sb", "00_LevelSave.sb", "settings.sb", "AchievementsSave.sb", "Core.sb"):
        path = var / name
        if not path.exists():
            continue
        try:
            values = Document(path.read_bytes()).walk()
        except Exception as error:
            out[name] = {"error": str(error)}
            continue
        fields = {}
        for key, value in values.items():
            raw = getattr(value, "value", value)
            if key in ("player/inventory/credits", "player/inventory/nodes", "player/weapons/burst_rifle/clip",
                       "player/weapons/burst_rifle/available", "player/weapons/burst_rifle/current",
                       "creditsSpent", "weaponsPurchased", "itemsPurchased") or ("burst" in key.lower()) or (key.startswith("player/inventory/items") and key.endswith("/type")):
                fields[key] = raw
        # Limit inventory type list to counts by type.
        counts = {}
        for key in list(fields):
            if key.startswith("player/inventory/items"):
                counts[str(fields.pop(key))] = counts.get(str(fields.get(key)), 0) + 1
        if counts:
            fields["inventory_types"] = counts
        out[name] = fields
    return out


def main():
    label = sys.argv[1]
    hd = os.environ.get("PROBE_HD") == "1"
    from harness import EVIDENCE
    seed_name = os.environ.get("PROBE_SEED", "ch12-store")
    if seed_name in ("hpr-unowned", "hpr-unowned-rich"):
        SEEDS[seed_name] = EVIDENCE / "fixtures" / seed_name / "var"
    exe = Path(os.environ.get("PROBE_EXE", str(WORKTREE / "target/release/touchHLE.exe")))
    with Case(label, seed=seed_name, exe=exe, nav=True, locale="en-US,en", play_language="ENG_US", text_language="en-original",
              hd=hd, offline_store=False) as case:
        report = {"label": label, "hd": hd, "steps": []}
        t0 = time.monotonic()
        def step(kind, value):
            report["steps"].append({"t": round(time.monotonic() - t0, 2), "kind": kind, "value": value})
            print(kind, json.dumps(value, ensure_ascii=False)[:500], flush=True)
        report["before"] = save_state(case.var)
        step("save-before", report["before"]["00_CheckpointSave.sb"])
        case.capture("menu")
        advance_to_station(case)
        time.sleep(1.2)
        case.capture("shop-before")
        case.send("pad A up"); case.expect(r"\[DStestpad\] attached instance="); time.sleep(0.6)
        def press(key, hold=0.12, after=0.5, label_=None):
            mark = case.mark()
            case.send(f"pad {key} down"); time.sleep(hold); case.send(f"pad {key} up"); time.sleep(after)
            lines = [x for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSnativeUI]", "[DSpad]", "[DSstationState]", "[DSshop]", "[DSpurchase]", "[DSstore]")) and "aim request ignored" not in x and not x.startswith("[DSnativeUI] controls [")]
            lines = [x[:220] for x in lines if not x.startswith("[DSnativeUI] controls [")]
            return mark, lines
        # The native shop row triggers the purchase callback directly.
        for n in (1, 2, 3):
            _, lines = press("A", after=2.0)
            step(f"shop-A-{n}", lines)
            time.sleep(1.0)
            case.capture(f"shop-after-a{n}")
            time.sleep(0.4)
        case.capture("shop-after-repeats")
        # Re-select a different row and return to HPR to force native redraw.
        _, lines = press("DOWN", after=0.8); step("shop-down", lines)
        case.capture("shop-row2")
        _, lines = press("UP", after=0.8); step("shop-up", lines)
        case.capture("shop-hpr-reselected")
        _, lines = press("RIGHT", after=1.2); step("shop-to-inventory", lines)
        case.capture("inventory-after-attempts")
        # Exit the native store with B from inventory (no popup open).
        mark, lines = press("B", after=3.0); step("exit-store", lines)
        step("exit-log", [x[:220] for x in case.log()[mark:].splitlines() if any(k in x for k in ("[DSnativeUI]", "[DSpad]", "[DSstationState]", "[DSshop]", "[DSpurchase]", "[DSstore]")) and "aim request ignored" not in x and not x.startswith("[DSnativeUI] controls [")][-10:])
        case.capture("after-exit")
        # Give native save time before closing normally.
        time.sleep(1.5)
        result = case.finish()
        report["first_result"] = result
        report["after_exit"] = save_state(case.var)
        step("save-after-exit", report["after_exit"].get("00_CheckpointSave.sb"))
        step("achievements", report["after_exit"].get("AchievementsSave.sb"))
        step("result", result)
        (case.case / "hpr-report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    SEEDS["hpr-after"] = RUNS / label / "data/touchHLE_sandbox/com.ea.deadspace.bv/Documents/var"
    label2 = label + "-reload"
    with Case(label2, seed="hpr-after", exe=exe, nav=True, locale="en-US,en", play_language="ENG_US", text_language="en-original",
              hd=hd, offline_store=False) as case2:
        report2 = {"label": label2, "hd": hd, "steps": [], "before": save_state(case2.var)}
        t0 = time.monotonic()
        def step2(kind, value):
            report2["steps"].append({"t": round(time.monotonic() - t0, 2), "kind": kind, "value": value})
            print("RELOAD", kind, json.dumps(value, ensure_ascii=False)[:500], flush=True)
        step2("save-reloaded", report2["before"]["00_CheckpointSave.sb"])
        case2.capture("menu-reload")
        advance_to_station(case2)
        time.sleep(1.2)
        case2.capture("shop-reload")
        case2.send("pad A up"); case2.expect(r"\[DStestpad\] attached instance="); time.sleep(0.5)
        case2.send("pad RIGHT down"); time.sleep(0.12); case2.send("pad RIGHT up"); time.sleep(1.4)
        case2.capture("inventory-reload")
        # Attempt another purchase after reload to see owned-state still offered.
        case2.send("pad LEFT down"); time.sleep(0.12); case2.send("pad LEFT up"); time.sleep(1.2)
        case2.capture("shop-reload-return")
        case2.send("pad A down"); time.sleep(0.12); case2.send("pad A up"); time.sleep(2.5)
        case2.capture("shop-reload-after-a")
        result2 = case2.finish()
        report2["result"] = result2
        report2["after"] = save_state(case2.var)
        step2("save-after", report2["after"].get("00_CheckpointSave.sb"))
        (case2.case / "hpr-reload-report.json").write_text(json.dumps(report2, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print("RESULT2", result2, flush=True)


if __name__ == "__main__":
    sys.exit(run_script(main))
