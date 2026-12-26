"""Exploratory same-scene native Italian route; configurable HD text and font roles.

Usage: python probe_italian.py <label> <hd-on|hd-off> <roles-default|roles-off> [menu-only]
Captures native menu/chapter pages, chapter-12 arrival, native Italian store, and
the stock sell confirmation plus offline tab if reachable.
"""
import sys
import time
from harness import Case, run_script

argv = sys.argv[1:]
label, hd_mode, roles_mode = argv[:3]
menu_only = "menu-only" in argv
import os
locale = os.environ.get("PROBE_LOCALE", "it-IT,it")
play_language = os.environ.get("PROBE_PLAY_LANG", "ITA_IT")
text_language = os.environ.get("PROBE_TEXT_LANG", "it-original")
hd = hd_mode == "hd-on"
env = {}
if roles_mode == "roles-off":
    env["TOUCHHLE_DS_FONT_ROLES"] = "0"
elif roles_mode == "trace":
    env["TOUCHHLE_DS_FONT_ROLE_TRACE"] = "1"


def main():
    with Case(label, nav=True, locale=locale, play_language=play_language, text_language=text_language,
              hd=hd, env=env) as case:
        time.sleep(1.0)
        case.capture("menu")
        log = case.log()
        for key in ["[DSlanguage]", "[DSoverlay-language]", "[DSfont-overlay]", "[DSresource-overlay]", "[DSfont-key]", "[DSfont-role]"]:
            lines = [x for x in log.splitlines() if key in x]
            print(key, len(lines), lines[:6])
        case.send("tap 65 287")
        case.expect(r"DSfrontendWidgets\] page=6 ")
        time.sleep(1.5)
        case.capture("profiles")
        case.send("tap 420 295")
        case.expect(r"DSfrontendWidgets\] page=9 ")
        time.sleep(1.5)
        case.capture("play")
        if menu_only:
            result = case.finish()
            print("RESULT", result)
            return
        case.send("tap 420 295")
        case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=45)
        time.sleep(0.8)
        case.capture("loading")
        case.send("tap 240 299")
        case.expect(r"DSstationState\].*state=0 ", timeout=25)
        time.sleep(1.2)
        case.capture("arrival")
        case.send("probe")
        case.expect(r"DSstationProbe\] store actor=", timeout=15)
        m = case.expect(r"\[DSstationProbe\] store actor=.*native_can_interact=\d+ state=Some\(\d+\)")
        print("STORE", m.group(0))
        case.send("action interact")
        time.sleep(2.2)
        case.capture("station")
        time.sleep(1.0)
        case.capture("station-stable")
        log = case.log()
        for key in ["[DSfont-key]", "[DSfont-role]", "[DSlanguage]", "[DSoverlay-language]", "[DSnativeUI]", "[DSOfflineStation]"]:
            lines = [x for x in log.splitlines() if key in x]
            print(key, len(lines), lines[-4:])
        # Enter the stock sell confirmation with the process-local virtual pad.
        case.send("pad A up")  # attach only
        case.expect(r"\[DStestpad\] attached instance=")
        time.sleep(0.35)
        case.send("pad RIGHT down"); time.sleep(0.12); case.send("pad RIGHT up"); time.sleep(0.5)
        case.capture("store-inventory")
        case.send("pad DOWN down"); time.sleep(0.12); case.send("pad DOWN up"); time.sleep(0.4)
        case.capture("store-row")
        case.send("pad A down"); time.sleep(0.12); case.send("pad A up"); time.sleep(1.2)
        case.capture("store-popup")
        case.send("pad B down"); time.sleep(0.12); case.send("pad B up"); time.sleep(0.8)
        case.capture("store-after-cancel")
        result = case.finish()
        print("RESULT", result)


if __name__ == "__main__":
    sys.exit(run_script(main))
