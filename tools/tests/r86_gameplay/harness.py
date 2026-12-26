"""Isolated Windows runtime harness for the R8.6 gameplay feedback round.

Only launches a copied runtime under the report evidence tree with a private
copy of a verified seed save. Inputs travel through the in-repo control inbox;
the only window operation is WM_CLOSE to the test process this harness spawned.
No host keyboard/mouse input and no writes to the original IPA, seed, R86 kit,
or any other worktree are performed here.
"""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

import psutil
import win32gui
import win32process
from PIL import Image

WORKTREE = Path(__file__).resolve().parents[3]
REPORT = WORKTREE / "target" / "r86-qa"
EVIDENCE = REPORT / "evidence"
RUNS = EVIDENCE / "runs"
RUNTIMES = EVIDENCE / "runtimes"
# The public repository contains no IPA, personal saves or local lab directory.
FIXTURES = EVIDENCE / "fixtures"
FORMAL_PROGRAM = Path(os.environ.get("DS_QA_GAME_DIR") or WORKTREE)
IPA = Path(os.environ.get("DS_QA_IPA") or FIXTURES / "game.ipa")
DEFAULT_EXE = WORKTREE / "target/release/touchHLE.exe"
SEEDS = {
    key: Path(os.environ.get(var) or FIXTURES / key / "var")
    for key, var in (
        ("ch12-store", "DS_QA_CH12_STORE"),
        ("ch1-bench", "DS_QA_CH1_BENCH"),
        ("ch1-tutorial", "DS_QA_CH1_TUTORIAL"),
    )
}
SUPPORTERS = ("res", "touchHLE_dylibs", "touchHLE_fonts")
BANK_DIRECTORIES = {"zh-tieba": "CHS_CN", "en-original": "ENG_US", "fr-original": "FRE_FR",
                    "de-original": "GER_DE", "it-original": "ITA_IT", "ja-original": "JPN_JP",
                    "ko-original": "KOR_KR", "es-original": "SPA_ES"}


def extract_overlay_banks(data_root: Path, language_id: str) -> tuple[Path, Path | None]:
    """Mirror OverlayLanguageBank.Prepare: read-only IPA -> private case data."""
    import zipfile
    directory = BANK_DIRECTORIES[language_id]
    target = data_root / "overlay-language"
    target.mkdir(parents=True, exist_ok=True)
    primary = target / (language_id + ".sbin")
    with zipfile.ZipFile(IPA) as archive:
        plists = [n for n in archive.namelist() if n.startswith("Payload/") and n.endswith(".app/Info.plist") and len(n.split("/")) == 3]
        if len(plists) != 1:
            raise RuntimeError("Ambiguous IPA app")
        prefix = plists[0][:-len("Info.plist")]
        def extract(code: str, dest: Path):
            raw = archive.read(prefix + "published/stringdata/" + code + "/deadspace_iphone.bin")
            if not raw or len(raw) > 2 * 1024 * 1024:
                raise RuntimeError("bad bank " + code)
            dest.write_bytes(raw)
        extract(directory, primary)
        fallback = None
        if directory != "ENG_US":
            fallback = target / "en-original.sbin"
            extract("ENG_US", fallback)
    return primary, fallback


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def dump(path: Path, value) -> None:
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def runtime_for(exe: Path) -> tuple[Path, str]:
    exe = exe.resolve()
    digest = sha256(exe)
    runtime = RUNTIMES / digest[:12]
    game = runtime / "Game"
    if not (game / "touchHLE.exe").is_file():
        if runtime.exists():
            raise RuntimeError(f"Incomplete runtime cache {runtime}")
        game.mkdir(parents=True)
        for support in SUPPORTERS:
            shutil.copytree(FORMAL_PROGRAM / support, game / support)
        shutil.copy2(FORMAL_PROGRAM / "touchHLE_default_options.txt", game)
        shutil.copyfile(exe, game / "touchHLE.exe")
        dump(runtime / "runtime.json", {"source_exe": str(exe), "sha256": digest, "kit": str(FORMAL_PROGRAM)})
    elif sha256(game / "touchHLE.exe") != digest:
        raise RuntimeError(f"Runtime cache hash mismatch {runtime}")
    return game, digest


class HarnessError(RuntimeError):
    pass


class Case:
    def __init__(self, label: str, *, exe: Path = DEFAULT_EXE, seed: str = "ch12-store",
                 env: dict[str, str | None] | None = None, extra_args: list[str] | None = None,
                 locale: str | None = None, play_language: str | None = None,
                 text_language: str | None = None, hd: bool = False, native_text_patch: bool | None = None,
                 text_bank: Path | None = None, text_fallback_bank: Path | None = None,
                 nav: bool = True, offline_store: bool = False, timeout_ready: float = 70,
                 ready_pattern: str = r"\[DSfrontendWidgets\] page=5 ",
                 rethrow_exceptions: bool = False):
        self.label = label
        self.case = RUNS / label
        if self.case.exists():
            raise HarnessError(f"Case already exists (use a new label): {self.case}")
        self.case.mkdir(parents=True)
        self.game, self.exe_sha = runtime_for(exe)
        self.exe = self.game / "touchHLE.exe"
        self.ready_pattern = ready_pattern
        seed_path = SEEDS[seed] if seed is not None else None
        self.var = self.case / "data/touchHLE_sandbox/com.ea.deadspace.bv/Documents/var"
        self.var.mkdir(parents=True)
        if seed_path is not None:
            for file in seed_path.iterdir():
                if file.is_file() and (file.suffix == ".sb" or file.name == "last_version.txt"):
                    shutil.copyfile(file, self.var / file.name)
        else:
            (self.var / "last_version.txt").write_text("1.3.34\n", encoding="ascii")
        self.before = {f.name: sha256(f) for f in sorted(self.var.glob("*.sb"))}
        dump(self.case / "before.json", self.before)
        self.inbox = self.case / "control.txt"
        self.inbox.write_text("0 checkpoint\n", encoding="ascii")
        self.trigger = self.case / "capture.txt"
        self.frame = self.case / "frame.ppm"
        self.log_path = self.case / "game.log"
        self.instructions = self.case / "capture-name.txt"
        self.sequence = 0
        self.offset = 0
        self.meta = {"label": label, "seed": seed, "seed_path": str(seed_path), "runtime": str(self.game),
                     "exe_sha256": self.exe_sha, "py": sys.version, "arguments": [], "environment": {}}
        env_out = {k: v for k, v in os.environ.items() if not k.upper().startswith("TOUCHHLE") and not k.upper().startswith("R86_")}
        env_out.update(TOUCHHLE_USER_DATA_DIR=str(self.case / "data"), TOUCHHLE_DS_BACKGROUND_TEST="1",
                       TOUCHHLE_DS_NOTICE="0", TOUCHHLE_DS_CONFIRM_QUIT="0", TOUCHHLE_DS_WINDOW_MODE="window",
                       TOUCHHLE_DS_OUTPUT_WIDTH="960", TOUCHHLE_DS_OUTPUT_HEIGHT="640",
                       TOUCHHLE_DS_CONTROL_INBOX=str(self.inbox), TOUCHHLE_DS_FRONTEND_NAV="1" if nav else "0",
                       TOUCHHLE_DS_LOG_LEVEL="normal", TOUCHHLE_DS_PRESENT_CAPTURE=str(self.frame),
                       TOUCHHLE_DS_PRESENT_CAPTURE_TRIGGER=str(self.trigger),
                       TOUCHHLE_DS_OFFLINE_STORE="1" if offline_store else "0", ALSOFT_DRIVERS="null")
        if nav:
            env_out.update(TOUCHHLE_DS_NATIVE_INPUTS="1", TOUCHHLE_DS_NATIVE_HUD="1",
                           TOUCHHLE_DS_STATION_TRACE="1", TOUCHHLE_DS_FRONTEND_TRACE="1")
        language = locale if locale is not None else (text_language or "native")
        if locale is not None:
            env_out["TOUCHHLE_DS_PLAY_LANGUAGE"] = play_language or ""
            env_out["TOUCHHLE_DS_TEXT_LANGUAGE"] = text_language or "native"
            env_out["LANG"] = locale
            env_out["LC_ALL"] = locale
        elif text_language is not None:
            env_out["TOUCHHLE_DS_TEXT_LANGUAGE"] = text_language
        if hd:
            for name in ("CHAPTER", "SUBTITLE", "OBJECTIVE", "TUTORIAL", "QTE"):
                env_out[f"TOUCHHLE_DS_{name}_OVERLAY"] = "1"
            env_out["TOUCHHLE_DS_GPU_TEXT_OVERLAY"] = "1"
            if text_bank is None and (text_language or "") in BANK_DIRECTORIES:
                primary, fallback = extract_overlay_banks(self.case / "data", text_language)
                text_bank = primary
                if text_fallback_bank is None:
                    text_fallback_bank = fallback
        if native_text_patch is not None:
            env_out["TOUCHHLE_DS_NATIVE_TEXT_PATCH"] = "1" if native_text_patch else "0"
        if text_bank is not None:
            env_out["TOUCHHLE_DS_TEXT_BANK"] = str(text_bank)
        if text_fallback_bank is not None:
            env_out["TOUCHHLE_DS_TEXT_FALLBACK_BANK"] = str(text_fallback_bank)
        for key, value in (env or {}).items():
            if value is None:
                env_out.pop(key, None)
            else:
                env_out[key] = value
        self.env = env_out
        preferred = self.env.get("TOUCHHLE_DS_TEXT_LANGUAGE", "native")
        if locale is not None:
            preferred = locale
        args = [str(self.exe), str(IPA), "--force-composition", "--landscape-right", "--scale-hack=2",
                "--fps-limit=30", f"--preferred-languages={preferred if preferred != 'native' else 'en-US,en'}",
                "--no-error-popup"]
        if extra_args:
            args.extend(extra_args)
        self.args = args
        self.meta["arguments"] = args
        self.meta["environment"] = {k: v for k, v in env_out.items() if k.upper().startswith(("TOUCHHLE", "LANG", "LC_", "ALSOFT"))}
        dump(self.case / "launch.json", self.meta)
        self.proc: subprocess.Popen | None = None
        self.log_stream = None
        self.timeout_ready = timeout_ready

    # ---- lifecycle -----------------------------------------------------
    def start(self) -> "Case":
        self.log_stream = self.log_path.open("wb")
        self.proc = subprocess.Popen(self.args, env=self.env, cwd=self.game, stdout=self.log_stream,
                                     stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW | subprocess.BELOW_NORMAL_PRIORITY_CLASS)
        deadline = time.monotonic() + self.timeout_ready
        while time.monotonic() < deadline and self.proc.poll() is None:
            text = self.log()
            if re.search(self.ready_pattern, text):
                break
            time.sleep(0.2)
        else:
            raise HarnessError(f"Main menu did not become ready in {self.timeout_ready}s; see {self.log_path}")
        data = str(self.case / "data").lower()
        if data not in self.log().lower():
            raise HarnessError("Game log does not name the private data root")
        handles = self.windows()
        if len(handles) != 1:
            raise HarnessError(f"Expected one test window, got {handles}")
        self.meta["pid"] = self.proc.pid
        self.meta["hwnd"] = handles[0]
        self.meta["hidden"] = not win32gui.IsWindowVisible(handles[0])
        time.sleep(1.5)
        dump(self.case / "ready.json", {"pid": self.proc.pid, "hidden": self.meta["hidden"], "exe_sha256": self.exe_sha})
        return self

    def windows(self):
        if self.proc is None:
            return []
        result = []
        def visit(hwnd, _):
            if win32process.GetWindowThreadProcessId(hwnd)[1] == self.proc.pid and win32gui.GetClassName(hwnd) == "SDL_app":
                result.append(hwnd)
        for thread in psutil.Process(self.proc.pid).threads():
            try:
                win32gui.EnumThreadWindows(thread.id, visit, None)
            except Exception:
                pass
        return result

    def log(self) -> str:
        return self.log_path.read_text(encoding="utf-8", errors="replace") if self.log_path.exists() else ""

    def alive(self) -> bool:
        return self.proc is not None and self.proc.poll() is None

    def wait_for(self, predicate, label: str, timeout: float = 25):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if not self.alive():
                raise HarnessError(f"Game exited during {label}: {self.proc.returncode if self.proc else None}")
            if predicate():
                return
            time.sleep(0.12)
        raise HarnessError(f"Timed out waiting for {label}")

    def expect(self, pattern: str, timeout: float = 25, start: int | None = None, flags: int = re.I):
        at = self.offset if start is None else start
        def found():
            match = re.search(pattern, self.log()[at:], flags)
            if match:
                self.last_match = match
                return True
            return False
        self.wait_for(found, pattern, timeout)
        return self.last_match

    def since(self, start: int) -> str:
        return self.log()[start:]

    def mark(self) -> int:
        return len(self.log())

    def send(self, command: str) -> int:
        self.sequence += 1
        step = self.case / "next-control.txt"
        step.write_text(f"{self.sequence} {command}\n", encoding="ascii")
        for attempt in range(40):
            try:
                step.replace(self.inbox)
                break
            except PermissionError:
                if attempt == 39:
                    raise
                time.sleep(0.02)
        self.wait_for(lambda: f"[DScontrol] sequence={self.sequence} queued " in self.log(), command, timeout=12)
        self.last_sent = (self.sequence, command)
        return self.sequence

    def pause(self, seconds: float) -> None:
        time.sleep(seconds)

    # ---- capture -------------------------------------------------------
    def capture(self, name: str, timeout: float = 10) -> Path:
        if not re.fullmatch(r"[a-z0-9-]+", name):
            raise ValueError(f"Bad capture name {name}")
        raw = self.case / (name + ".ppm")
        if raw.exists():
            raise HarnessError(f"Duplicate capture {name}")
        self.trigger.write_text("1\n", encoding="ascii")
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline and self.alive():
            if self.frame.exists() and not self.trigger.exists():
                time.sleep(0.15)
                self.frame.replace(raw)
                with Image.open(raw) as image:
                    self.meta.setdefault("captures", {})[name] = {"raw": raw.name, "size": list(image.size), "sha256": sha256(raw)}
                    image.convert("RGB").save(self.case / (name + ".jpg"), quality=90)
                    # Full-resolution PNG for text/crop inspection.
                    image.save(self.case / (name + ".png"))
                return raw
            time.sleep(0.08)
        raise HarnessError(f"Present capture unavailable: {name}")

    def request(self, name: str):
        self.instructions.write_text(name + "\n", encoding="ascii")

    # ---- shutdown ------------------------------------------------------
    def finish(self, close_timeout: float = 20.0) -> dict:
        result = {}
        try:
            if self.proc is not None and self.proc.poll() is None:
                (self.case / "close").touch()
                handles = self.windows()
                for hwnd in handles:
                    if win32process.GetWindowThreadProcessId(hwnd)[1] == self.proc.pid:
                        win32gui.PostMessage(hwnd, 0x10, 0, 0)
                try:
                    self.proc.wait(close_timeout)
                except subprocess.TimeoutExpired:
                    result["forced_terminate"] = True
                    self.proc.terminate()
                    try:
                        self.proc.wait(5)
                    except subprocess.TimeoutExpired:
                        self.proc.kill()
                        self.proc.wait(5)
            code = self.proc.returncode if self.proc is not None else None
            self.after = {f.name: sha256(f) for f in sorted(self.var.glob("*.sb"))}
            dump(self.case / "after.json", self.after)
            result.update({"exit": code, "forced_terminate": result.get("forced_terminate", False),
                           "saves_unchanged": self.before == self.after,
                           "changed_saves": sorted(k for k in set(self.before) | set(self.after) if self.before.get(k) != self.after.get(k)),
                           "log_sha256": sha256(self.log_path) if self.log_path.exists() else None,
                           "log_bytes": self.log_path.stat().st_size if self.log_path.exists() else None})
        finally:
            if self.log_stream is not None:
                self.log_stream.close()
            dump(self.case / "result.json", result)
        return result

    def __enter__(self):
        try:
            return self.start()
        except Exception:
            r = self.finish(close_timeout=5)
            raise

    def __exit__(self, exc_type, exc, tb):
        if self.proc is not None and self.proc.poll() is None or not (self.case / "result.json").exists():
            self.finish()
        elif self.proc is None:
            # start() failed before a process was created.
            pass
        return False


def advance_to_station(case: Case, resume: bool = False) -> None:
    """The verified R86 chapter-12 route to the stock store, driven by inbox touch."""
    if not resume:
        case.send("tap 65 287")
        case.expect(r"DSfrontendWidgets\] page=6 ")
        time.sleep(1.4)
        case.send("tap 420 295")
        case.expect(r"DSfrontendWidgets\] page=9 ")
        time.sleep(1.4)
        case.send("tap 420 295")
    case.expect(r"DSloadingUI\] owner=.* ready=true", timeout=45)
    case.send("tap 240 299")
    case.expect(r"DSstationState\].*state=0 ", timeout=25)
    case.send("probe")
    case.expect(r"DSstationProbe\] store actor=", timeout=15)
    case.send("action interact")
    time.sleep(2.2)


def run_script(main) -> int:
    try:
        main()
    except Exception as error:
        import traceback
        traceback.print_exc()
        print(f"HARNESS_FAILURE: {type(error).__name__}: {error}", file=sys.stderr)
        return 1
    return 0
