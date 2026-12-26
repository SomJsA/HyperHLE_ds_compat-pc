"""Smoke: enter the real chapter-12 stock store and capture without editing."""
from harness import Case, advance_to_station, run_script
import sys


def main():
    label = sys.argv[1] if len(sys.argv) > 1 else "smoke-baseline-zh"
    with Case(label, nav=True, text_language="zh-CN", native_text_patch=False) as case:
        case.capture("menu")
        advance_to_station(case)
        case.capture("station")
        case.capture("station-stable")
        case.send("probe")
        case.expect(r"\[DSstationProbe\] store actor=.*state=Some\(0\)")
        result = case.finish()
        print("RESULT", result)


if __name__ == "__main__":
    sys.exit(run_script(main))
