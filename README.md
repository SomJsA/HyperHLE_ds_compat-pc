# Dead Space Mobile Compatibility Edition · Windows

死亡空间移动版 · Windows 兼容版

## PC R6

R6 增加常见旧 IPA 的兼容，已有原版 IPA 的用户可直接导入。首选资源仍是匹配 1.3.34 的 `vandal.marker`。逐版本的已验项目、局限和待测项目见兼容表。

R6 adds support for common older IPAs. You can import your own original IPA directly. The matching 1.3.34 `vandal.marker` remains the recommended option.

[R6 正式发布 / Stable release](https://github.com/SomJsA/HyperHLE_ds_compat-pc/releases/tag/20261208-r6) · [IPA 兼容表 / Compatibility matrix](ADAPTATION-STATUS.md) · [更新日志 / Changelog](CHANGES.md#pc-r6)

Release 提供 Windows x64 安装器 EXE、同一安装器的无密码 ZIP、兼容表和 SHA-256 校验清单。EXE 与 ZIP 任选其一。首次安装时提供自己的原版 IPA 或匹配的 marker。覆盖升级时可留空资源来源，保留已安装的资源、配置和存档。

The Release includes the Windows x64 installer, the same installer in a password-free ZIP, the compatibility matrix, and SHA-256 checksums. Choose either installer download. Supply your own original IPA or a matching marker on first install. Leave the resource field blank when upgrading an existing installation to keep its resources, settings, and saves.

R6 之后，其他 IPA 不再随每个版本逐版做专项回归。仍接受 Issue 和相关发布帖评论区里的适配请求。此次适配与验证花了约一周，部分用例更久，后续没有 24 小时修复承诺。

After R6, additional IPAs will no longer receive dedicated regression testing for every release. Compatibility requests are welcome in Issues or the comments on the relevant release post. This pass took about a week, with some cases taking longer. Future requests have no 24-hour turnaround commitment.

[Community 问题反馈 / Report an issue](https://github.com/SomJsA/DeadSpaceMobile-Community/issues/new/choose)

## HyperHLE 基础项目 / Upstream project

**HyperHLE** is an independent fork of the touchHLE project. To avoid any confusion with the upstream repository, please review the key characteristics and context of this fork below.

---

Hey everyone, HyperHLE hasn't received any updates for three months now, but KlugKlugTG has picked up where I left off—games run better there. Here is the link to his fork https://github.com/KlugKlugTG/HyperHLE-Fork

## Key Features
* **Clean Codebase:** Developed completely independently without using or copying any code from touchHLE's GerritHub.
* **Completely Independent:** HyperHLE is a standalone project. It is **not** supported, endorsed, or maintained by the original touchHLE developers.

---

## Community

Join the [HyperHLE Discord server](discord.gg/ZpEkAV47H9) to discuss the project and get involved.

---

## Thanks

We stand on the shoulders of giants. Even despite our past differences and the strict boundaries between our communities, we still acknowledge the foundational work done by the creators. Thank you to:

* **The original touchHLE project contributors** (including **hikari_no_yume/ciciplusplus**), who designed the codebase, frameworks, and architecture that made early iOS emulation a reality.
* Everyone who has contributed to the original project or supported its contributors financially.
* The authors of and contributors to the many libraries used by this ecosystem: [dynarmic](https://github.com/merryhime/dynarmic), [rust-macho](https://github.com/flier/rust-macho), [SDL](https://libsdl.org/), [rust-sdl2](https://github.com/Rust-SDL2/rust-sdl2), [stb\_image](https://github.com/nothings/stb), Imagination Technologies' [PVRTC decompressor](https://github.com/powervr-graphics/Native_SDK/blob/master/framework/PVRCore/texture/PVRTDecompress.cpp), [openal-soft](https://github.com/kcat/openal-soft), [hound](https://github.com/ruuda/hound), [caf](https://github.com/rustaudio/caf), [Symphonia](https://github.com/pdeljanov/Symphonia), [RustType](https://gitlab.redox-os.org/redox-os/rusttype), [the Liberation fonts](https://github.com/liberationfonts/liberation-fonts), [the Noto CJK fonts](https://github.com/googlefonts/noto-cjk), [rust-plist](https://github.com/ebarnard/rust-plist), [nibarchive](https://github.com/michaelwright235/nibarchive), [quick-xml](https://github.com/tafia/quick-xml), [gl-rs](https://github.com/brendanzab/gl-rs), [cargo-license](https://github.com/onur/cargo-license), [cc-rs](https://github.com/rust-lang/cc-rs), [cmake-rs](https://github.com/rust-lang/cmake-rs), [cargo-ndk](https://github.com/bbqsrc/cargo-ndk), [cargo-ndk-android-gradle](https://github.com/willir/cargo-ndk-android-gradle), [md-5 and sha1](https://github.com/RustCrypto/hashes), [yore](https://github.com/bonega/yore), [encoding_rs](https://github.com/hsivonen/encoding_rs), [corosensei](https://github.com/Amanieu/corosensei) and the Rust standard library.
* The Skyline emulator project (RIP), for writing the file management workaround for newer Android versions.
* The [Rust project](https://www.rust-lang.org/) generally.
* The various people out there who've documented the iPhone OS platform, officially or otherwise.
* The iOS hacking/jailbreaking community.
* The Free Software Foundation, for making libgcc and libstdc++ copyleft.
* The National Security Agency of the United States of America, for [Ghidra](https://ghidra-sre.org/).
* [GerritForge](http://www.gerritforge.com/) for providing free Gerrit hosting.
* The many contributors to [Gerrit](https://www.gerritcodereview.com/); and all friends who took an interest in the project.
* Developers of early iPhone OS apps and Apple/NeXT for creating such fantastic platforms.

---

## About this fork (`HyperHLE_ds_compat`)

This repository is an **unofficial fork** of
[HyperHLE](https://github.com/HyperHLE/HyperHLE) (commit `2281c14`), which is
itself an independent fork of [touchHLE](https://github.com/touchHLE/touchHLE).
It carries **Dead Space 1.3.34 compatibility work** on top of that base.

- **Not affiliated with or endorsed by** the touchHLE project, the HyperHLE
  project, or Electronic Arts.
- **"Dead Space" is a trademark of Electronic Arts** and is used here only
  descriptively, to identify the application this fork targets.
- Both upstreams are **MPL-2.0**; see `LICENSE` and `NOTICE`.
- A complete list of changes is in `CHANGES.md`.

**No game data is included.** You need your own legally obtained copy of the
application; this repository contains only emulator source code, patches and
documentation.

### Building

See `BUILDING.md`. In short: initialise the git submodules, then build the
vendored `vendor/rust-sdl2` as a `[patch]` dependency (see `Cargo.toml`).

### Running Dead Space

The option `--force-composition` is enabled by default for
`com.ea.deadspace.bv` (see `touchHLE_default_options.txt`), matching upstream
touchHLE v0.3.0's own entry for this app.
