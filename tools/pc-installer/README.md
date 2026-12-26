# DeadSpaceMobile-Restored Windows installer

The installer is a single self-contained Windows executable. It embeds the
program files. Game data is supplied separately.

The default program root is:

`%LOCALAPPDATA%\Programs\DeadSpaceLegacy`

The default game data root is:

`%LOCALAPPDATA%\DeadSpaceLegacy\GameData`

Both paths are user selectable. Documents remains reserved for launcher
configuration and the original three save slots. Program updates overwrite
program files but do not remove GameData, Documents configuration, saves or
unknown files in the selected program directory.

For a first install, select an original game IPA, vandal.marker, or a data-bearing
iOS IPA or Android DATA/HD APK from this project. The installer and launcher
look for one embedded original 1.3.34 IPA and check its accompanying receipt,
SHA-256, Info.plist and ARM32 executable. A renamed or re-signed outer package
can be read without executing it. Only the verified inner game is installed.
External HD textures still require a matching marker. An empty host, missing
receipt or ambiguous nested payload is rejected.

The silent installer accepts these packages via --resource. The launcher's
--install-resource command accepts --ipa or --apk for mobile releases and
--marker for a marker. Its result JSON records the source of that operation,
even if the game data is already cached.

A marker beside the
installer is detected and filled into the source field, but is not installed
until the user confirms. The source marker is opened read-only. After install,
the launcher reads the installed GameData and no longer needs the marker until
the selected resource generation is changed.

An existing installation can be upgraded or downgraded with only the new
installer EXE. Leave the resource source empty; the installer follows the
registered program and GameData roots, replaces program files, and preserves
the installed IPA, textures, configuration, saves and unknown files. A marker
is needed again only when adding or changing resource tiers.

R6 identifies applications by the SHA-256 of the uncompressed main executable
and Info.plist, plus the required standard / high-tier resource directories.
The source filename is never used as a version identifier. The installer and
launcher share `tools/pc-runtime/ResourceProfiles.cs`:

| Recognized application | Native lighting | External HD packs / enhanced text and controls |
| --- | --- | --- |
| 1.3.34 | Standard / advanced | Matching marker 2x / 4x / 6x; multilingual HD text and PC input supported |
| iPad 1.0.3 | Standard / advanced | Generic PC-to-touch compatibility path; language banks/host fonts load; binary-specific HD takeover and full gameplay controls still require verification; original textures only |
| iPad World 1.3.11 | Standard / advanced | Generic PC-to-touch compatibility path; language banks/host fonts load; binary-specific HD takeover and full gameplay controls still require verification; original textures only |
| iPad 1.0.3 (build 1.3.11) | Standard / advanced | Generic PC-to-touch compatibility path; language banks/host fonts load; binary-specific HD takeover and full gameplay controls still require verification; original textures only |
| iPhone 1.0.3 (build 1.3.8), World 1.0.1 | Standard only | Generic PC-to-touch compatibility path; language banks/host fonts load; binary-specific HD takeover and full gameplay controls still require verification; original textures only |
| Other fingerprints with standard published/stringdata layout | Unverified experimental path | HD text and compatible PC input are offered by default with a bilingual warning; lighting / external textures remain disabled and either trial can be turned off |
| Other fingerprints without the standard layout | Unverified native path | Disabled pending adaptation |

All four known applications can load the program-bundled language banks and host
fonts without an external marker. This does not mean that every old binary has a
verified chapter/subtitle/objective takeover or full in-game PC action mapping.
The marker is only needed for edition-specific external texture packs. Legacy E
interaction uses a compatibility prompt path rather than assuming the 1.3.34
action-forwarder layout. An unrecognized IPA with a
readable standard language layout receives an explicit bilingual warning; the
launcher tries the HD text and compatibility input paths by default, with a
user choice to disable them.
Resolution, MSAA and AF remain host controls; this is not a claim that every
hardware / high setting was validated. The recommendation and Community issue
entry are bilingual. 1.3.34 is the most fully adapted edition.

Selecting a different IPA or marker completely switches the active resource
selection and its graphics configuration. `GameData/active-resource.json` records
the selection explicitly, so reinstalling a previously cached marker works even
when another content directory has a newer timestamp. Failed selection keeps the
old pointer; invalid or escaping pointers do not fall back to another edition.
Old texture paths are replaced, unsupported components are disabled, and the
first-launch graphics review is reset on a resource change. Existing source
IPAs, markers, cached generations, personal bindings and saves are preserved.
This is an installation record, not a new marker format. A program-only upgrade
keeps the selected resources. `--no-register` updates isolated defaults only and
never the real user's Documents configuration.

Legacy launches keep progress under `legacy-ipa/<profile>` within the selected
save root. In particular, World 1.0.1 must not read 1.3.34's existing sandbox just
because both use `com.ea.deadspace.bv`. Switching back restores the current save
root without copying, overwriting or deleting progress. Unported legacy save
editing and transfer tools are disabled; native saving remains available.

Build:

```powershell
Build-Installer.ps1 `
  -ProgramDirectory E:/path/to/staged/program `
  -OutputDirectory E:/path/to/new-installer-output
```

The output directory contains internal build inputs and the final installer.
Only the final installer and `vandal.marker` belong in the user delivery.
