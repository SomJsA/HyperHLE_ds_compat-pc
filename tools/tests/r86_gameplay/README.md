# R8.6 Windows gameplay feedback harness (2026-12-22)

Isolated, black-box runtime evidence harness for the `pc-gameplay` dispatch.
It copies a verified read-only R86 seed into a fresh case under
`target/r86-qa/evidence/runs/<label>`, extracts HD language
banks from the original read-only IPA into that case's private data directory,
and launches a copied runtime in a hidden background window.

Input classes are kept separate:

- `tap/down/move/up` and `pad*` are virtual SDL inputs injected through
  `TOUCHHLE_DS_CONTROL_INBOX` (touch events or the process-local virtual pad).
  No host/global keyboard or mouse input is sent.
- `action ...`, `probe`, `stick` are diagnostic inbox commands. `action combat`
  reaches the same native context request as virtual LB; `stick` is a direct
  diagnostic vector, used only to sample the room envelope.
- Rust unit tests exercise pure HUD licence and prompt placement helpers; they
  are not presented as gameplay.

Each run records `launch.json`, `before.json`, `after.json`, `result.json`,
`game.log`, raw PPM and converted PNG/JPG captures. The only window operation
is `WM_CLOSE` to the hidden `SDL_app` window owned by that spawned process.
Exit is normally recorded as 0; no force terminate was needed for the
candidate runs in the final report.

## Local inputs

Use a private test copy of your own data. Input files and saves are not included.
Put the original 1.3.34 IPA in `target/r86-qa/evidence/fixtures/game.ipa` or
set `DS_QA_IPA` to its path. Seed folders default to
`target/r86-qa/evidence/fixtures/<name>/var`. Each folder can be set independently.

| Seed name | Environment variable |
| --- | --- |
| `ch12-store` | `DS_QA_CH12_STORE` |
| `ch1-bench` | `DS_QA_CH1_BENCH` |
| `ch1-tutorial` | `DS_QA_CH1_TUTORIAL` |

Set `DS_QA_GAME_DIR` to use a different support directory containing `res`,
`touchHLE_dylibs`, `touchHLE_fonts` and `touchHLE_default_options.txt`.
It defaults to the repository root. The probes expect `target/release/touchHLE.exe`.
Choose a new label for each run. All probe outputs stay under `target/r86-qa`.

## Entry points

Run from this directory with Python 3.10+ (psutil, pywin32, Pillow):

```powershell
python probe_italian.py <new-label> hd-on roles-default
python probe_offline.py <new-label> hd-on cycle    # stock cancel, open, draft, discard, reopen
python probe_offline.py <new-label> hd-on apply    # apply all three modules, native RIG refresh, back
$env:PROBE_SEED='hpr-unowned-rich'; python probe_hpr.py <new-label>; Remove-Item Env:PROBE_SEED
python probe_stomp_walls.py <new-label>
```

`hd-off` is the HD subtitle-off profile. Italian uses the real native
language view (`ITA_IT`, `it-original`, extracted `ITA_IT`/`ENG_US` banks).
`PROBE_LOCALE`, `PROBE_PLAY_LANG`, `PROBE_TEXT_LANG` select English, French or
the R86 Chinese route for `probe_offline.py`.

`probe_hpr.py` reads the synthetic isolated fixtures under
`evidence/fixtures/hpr-unowned*`; they were created by editing copies of the
verified seed's checkpoint/level saves with `tools/save-lab/sbin.py`. They are
never original saves. The unmodified R86 store seed already owns the weapon.

`probe_ch1.py` / `probe_ch1_play.py` document the first-chapter tutorial seed
exploration. That historical seed reached the opening cinematic (state 29) but
not playable state 0 within the bounded probe; do not treat it as chapter-1
gameplay acceptance.

## Candidate fixes exercised

- Italian/R86 native store: `Scegli` and directional legend no longer cover
  the right-aligned price/last row; Q and E/Enter legends sit beside native
  footer buttons instead of over the last row.
- Offline module page: the synthetic tab no longer receives duplicate native
  confirm/directional prompts; while open, the host page draws its own
  `A/B` or `E/Q` footer and generic native prompts are suppressed.
- LB context attack only reaches native `StartStomp`/`StartSlash` through the
  HUD prompt licence shared with E. Actual map-exit and licensed corpse/crate
  stomp were not reproduced in the store-room seed; see the report.
