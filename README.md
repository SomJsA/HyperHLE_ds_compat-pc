# DeadSpaceMobile-Restored · Windows x64

[下载安装包 / Downloads](https://github.com/SomJsA/HyperHLE_ds_compat-pc/releases/latest) · [如何获得 `vandal.marker` / Game data guide](如何获得vandal.marker.md) · [报告问题 / Report an issue](https://github.com/SomJsA/DeadSpaceMobile-Restored/issues/new/choose)

本项目使用 AI 辅助开发，部分可选高清纹理也使用了 AI 放大。[了解详情](#ai-use)  
I use AI to help develop this project and upscale some textures in the optional HD packs. [How I use AI](#ai-use)

[R8.9.0Q](https://github.com/SomJsA/HyperHLE_ds_compat-pc/releases/tag/20261228-r8.9.0q) · [源码与构建说明 / Source and build instructions](dev-docs/R8.9.0Q-SOURCE.md)

Windows 安装器不含游戏数据。首次安装时，从 Releases 下载 EXE 或 ZIP，任选其一。两者包含同一个安装器。升级前请备份存档，已有资源可留空来源栏。

The Windows installer requires game data. Download either the EXE or the ZIP from Releases. Both contain the same installer. Back up your saves before updating. If your data is already installed, leave the source field blank.

| 你想使用 / What you want | 安装时选择 / Select during setup |
| --- | --- |
| 高清纹理 / HD textures | [`vandal.marker`](如何获得vandal.marker.md) · 2× / 4× / 6× |
| 原版纹理 / Original textures | 原版 iPhone 1.3.34 IPA 或[其他兼容 IPA](ADAPTATION-STATUS.md) / Original iPhone 1.3.34 IPA or [another supported IPA](ADAPTATION-STATUS.md) |
| 复用手机安装包 / Reuse a mobile download | R8 支持从本项目的 iOS DATA IPA、Android DATA 或 HD APK 提取原版游戏。 / R8 can extract the original game from this project’s iOS DATA IPA or Android DATA or HD APK. |

[Google Drive · `vandal.marker`](https://drive.google.com/file/d/1Y3J_khnFwWAmIHUsF7dzpf3s2xiwsU7V/view?usp=sharing) · [资源镜像与 SHA-256 / Mirrors and checksums](https://github.com/SomJsA/DeadSpaceMobile-Restored/blob/main/%E5%A6%82%E4%BD%95%E8%8E%B7%E5%BE%97vandal.marker.md) · [R6 历史兼容表 / R6 compatibility matrix](ADAPTATION-STATUS.md) · [更新日志 / Changelog](CHANGES.md#pc-r6)

旧版 IPA 的测试范围因版本而异。请在反馈中附上 IPA 版本和遇到问题的步骤。

Test coverage varies for older IPAs. Please include the IPA version and steps to reproduce when reporting issues.

## R8.9.0Q · 额外内容 / Extras

在局内交易站打开 **额外内容**。进入 **内购模块** 可分别开关伤害、护甲和信用点模块。进入 **护甲换装** 可穿回已经购买的防护服。默认继承最高已购防护，关闭继承则按穿着的等级减伤。选择「应用」生效，应用前返回可取消。两个页面均可离线使用，无需付费。

Open **Extras** at an in-game store. Under **IAP modules**, toggle Damage, Armor and Credits independently. **Suit wardrobe** lets you wear any suit you already own. Keep your best protection by default, or turn off **Keep best armor stats** to use the protection of the suit you wear. Select **Apply** to save or go back to cancel. Both options work offline and are free.

换装后请等动画结束再离店。外观和护甲继承设置按档案保存在本机。换设备或导入存档后，可在「额外内容 → 护甲换装」重新选择。  
Wait for the fitting animation to finish before leaving. Suit and armor preferences are saved locally for each profile. After moving or importing a save, you can reselect them in **Extras → Suit wardrobe**.

本版已内置部分 MOD 扩展能力，敬请期待。  
This release lays the groundwork for future mod support. Stay tuned!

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

<a name="ai-use"></a>

## AI 使用说明 / How I use AI

**开发与文档**  
我大量使用 AI 编程助手来编写和重构兼容层代码、分析崩溃日志、排查性能瓶颈和编写自动化测试。AI 也协助我起草文档和更新说明。

**测试与发布**  
我决定采用哪些改动、发布哪些版本。我会在真机上试玩，社区玩家也会提供存档、报告问题并复测修复。自动化测试和模拟器可以复现部分问题，但无法覆盖每款设备或每个关卡。各平台的公开源码快照可能晚于发布包。

**原版游戏与高清纹理**  
本项目基于 touchHLE 和 HyperHLE，运行原版 iOS 游戏的代码和数据。可选高清包中的部分贴图由原版纹理经 AI 模型离线放大制成。想保留原版纹理，可以直接导入兼容的原版 IPA。

**Development and documentation**  
I use AI coding assistants extensively to write and refactor compatibility code, analyze crash logs, investigate performance bottlenecks and write automated tests. AI also helps me draft documentation and release notes.

**Testing and releases**  
I decide which changes to keep and which builds to release. I playtest on real devices, and community players share saves, report bugs and try out fixes. Automated tests and simulators help reproduce specific issues, but they don’t cover every device or chapter. Public source snapshots may lag behind releases.

**Original game and HD textures**  
This project builds on touchHLE and HyperHLE to run the original iOS game code and data. I used AI models to upscale selected original textures offline for the optional HD packs. To keep the original textures, import a compatible original IPA directly.

[查看各档高清纹理使用的模型 / See which models were used for each HD texture tier](https://github.com/SomJsA/DeadSpaceMobile-Restored#ai-use)
