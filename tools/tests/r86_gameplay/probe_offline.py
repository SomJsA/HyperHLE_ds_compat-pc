"""Exploratory offline module station on the real chapter-12 stock store.

Uses the verified R86 route: process-local SDL virtual pad, inventory tab,
stock confirm cancel, move focus to the offline tab, open, toggle draft.
"""
import os
import re
import sys
import time
from harness import Case, advance_to_station, run_script, sha256

argv = sys.argv[1:]
label, hd_mode = argv[0], argv[1]
action = argv[2] if len(argv) > 2 else "view"
locale = os.environ.get("PROBE_LOCALE", "it-IT,it")
play_language = os.environ.get("PROBE_PLAY_LANG", "ITA_IT")
text_language = os.environ.get("PROBE_TEXT_LANG", "it-original")
hd = hd_mode == "hd-on"
env = {}
if os.environ.get("PROBE_ROLES") == "off":
    env["TOUCHHLE_DS_FONT_ROLES"] = "0"


def main():
    with Case(label, nav=True, locale=locale, play_language=play_language, text_language=text_language,
              hd=hd, env=env, offline_store=True) as case:
        case.capture("menu")
        advance_to_station(case)
        case.capture("station")
        case.send("pad A up")  # attach process-local layout without pressing
        case.expect(r"\[DStestpad\] attached instance=")
        time.sleep(0.5)
        def press(key, wait=0.45):
            case.send(f"pad {key} down")
            time.sleep(0.12)
            case.send(f"pad {key} up")
            time.sleep(wait)
        def axis(axis, value, wait=0.3):
            case.send(f"pad-axis {axis} {value}")
            time.sleep(wait)
        mark = case.mark()
        press("RIGHT")
        case.expect(r"activated Store BTN_INVENTORY", start=mark)
        time.sleep(0.7)
        case.capture("inventory")
        # Stock store sell/purchase confirmation, then explicit cancel. This is
        # the verified R86 entry which restores native focus to the item row.
        mark = case.mark()
        press("DOWN")
        press("A")
        case.expect(r"owner Popup .* mode=2", start=mark)
        time.sleep(1.2)
        case.capture("stock-popup")
        mark = case.mark()
        press("B")
        case.expect(r"activated Popup BTN_NO", start=mark)
        case.expect(r"ready Store mode=1", start=mark)
        time.sleep(0.8)
        case.capture("stock-after-cancel")
        mark = case.mark()
        press("RIGHT")
        case.expect(r"Store focus BTN_OFFLINE_CONTENT", start=mark)
        time.sleep(0.5)
        case.capture("offline-focus")
        mark = case.mark()
        press("A")
        case.expect(r"\[DSOfflineStation\] opened store=", start=mark)
        time.sleep(1.2)
        case.capture("offline-ready")
        print("STATUS opened", [x for x in case.log()[mark:].splitlines() if any(k in x for k in ("DSOfflineStation", "DStestpad"))][:12])
        if action == "view":
            result = case.finish()
            print("RESULT", result)
            return
        settings = case.var / "settings.sb"
        if action == "cycle":
            # Draft one toggle, leave without Apply, verify the same file bytes
            # and that reopening reads the unchanged native settings.
            original = settings.read_bytes()
            mark = case.mark()
            press("A")           # draft Damage ON only
            time.sleep(0.6)
            case.capture("offline-draft-one")
            press("B")
            case.expect(r"pad back to native store=", start=mark)
            time.sleep(0.8)
            case.capture("closed-without-apply")
            unchanged_after_discard = settings.read_bytes() == original
            opened = case.log().count("[DSOfflineStation] opened store=")
            mark = case.mark()
            press("A")
            case.expect(r"\[DSOfflineStation\] opened store=", start=mark)
            time.sleep(1.4)
            case.capture("reopened-after-discard")
            lines = [x for x in case.log()[mark:].splitlines() if "DSOfflineStation" in x]
            print("CYCLE", {"settings_unchanged_after_discard": unchanged_after_discard, "opens": case.log().count("[DSOfflineStation] opened store="), "second_open_lines": lines})
            press("B")
            time.sleep(0.8)
            result = case.finish()
            print("RESULT", result)
            return
        # Draft: toggle row 0 (A on row 0), move down, turn row 1 on with RIGHT, etc.
        mark = case.mark()
        press("A")           # Damage ON in draft only
        press("DOWN")
        press("RIGHT")       # Armor ON in draft only
        press("DOWN")
        press("A")           # Credits ON in draft only
        time.sleep(0.6)
        case.capture("offline-draft111")
        print("DRAFT", [x for x in case.log()[mark:].splitlines() if "DSOfflineStation" in x][:8])
        if action == "draft":
            result = case.finish()
            print("RESULT", result)
            return
        # Apply: focus is row 2; DOWN -> Apply row 3, A.
        mark = case.mark()
        press("DOWN")
        press("A", 0.8)
        case.expect(r"\[DSOfflineStation\] player=.* live .* -> \[true, true, true\]; native RIG refreshed", start=mark, timeout=15)
        time.sleep(1.2)
        case.capture("offline-applied111")
        print("APPLIED", [x for x in case.log()[mark:].splitlines() if "DSOfflineStation" in x][:8])
        # Axis and triggers are held inert while in the offline page; BACK returns.
        mark = case.mark()
        axis("LT", 31000); axis("RT", 31000); press("RB")
        press("B")
        case.expect(r"pad back to native store=", start=mark)
        time.sleep(1.0)
        case.capture("back-native-store")
        axis("RT", -32768); axis("LT", -32768)
        case.send("probe")
        time.sleep(0.5)
        result = case.finish()
        print("RESULT", result)


if __name__ == "__main__":
    sys.exit(run_script(main))
