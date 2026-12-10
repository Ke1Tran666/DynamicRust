<div align="center">

<img src="icons/icon.png" alt="Dynamic Rust Logo" width="88" height="88" />

# DynamicRust (Custom Fork of Rustamic)

**A ~1.6 MB, 100% Pure Native Rust Liquid Glass Dynamic Island for Windows 10/11, macOS & Linux**  
*Live Synced Lyrics · Multi-GPU Monitor · Notifications Center · Custom Focus Timer · Standalone VPN · Web Browsing Mode + YouTube AdBlock · Adaptive 60Hz–360Hz+ · EN / VI / 中文*

<p>
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases">
    <img src="https://img.shields.io/badge/Fork-v1.7.2--custom-38bdf8?style=for-the-badge&logo=github&logoColor=white" alt="Fork v1.7.2-custom" />
  </a>
  <a href="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml">
    <img src="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI Status" height="28" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-GPL--3.0-ef4444?style=for-the-badge&logo=gnu&logoColor=white" alt="License GPL-3.0" />
  </a>
  <img src="https://img.shields.io/badge/Pure%20Rust-Win%20%7C%20macOS%20%7C%20Linux-f97316?style=for-the-badge&logo=rust&logoColor=white" alt="Pure Rust Cross-Platform" />
  <img src="https://img.shields.io/badge/RAM-~11%20MB-a78bfa?style=for-the-badge" alt="11 MB RAM" />
  <img src="https://img.shields.io/badge/Idle%20CPU-0.0%25-22c55e?style=for-the-badge" alt="0% Idle CPU" />
  <img src="https://img.shields.io/badge/Refresh-60Hz--360Hz%2B-60a5fa?style=for-the-badge" alt="60Hz-360Hz+" />
</p>

<p>
  <a href="#-preview">Preview</a> ·
  <a href="docs/USAGE.md">Hướng dẫn sử dụng</a> ·
  <a href="#-whats-new-in-this-fork">Fork Highlights</a> ·
  <a href="#-features">Features</a> ·
  <a href="#-browser-extension-youtube-adblock--media-bridge">Browser Extension</a> ·
  <a href="#-benchmarks">Benchmarks</a> ·
  <a href="#-architecture">Architecture</a> ·
  <a href="#-build-from-source">Build</a> ·
  <a href="#-community-credits">Credits</a>
</p>

</div>

---

> **Community Fork Notice (GPL-3.0 Attribution)**  
> This repository is an **unofficial community fork / custom build** based on **[Rustamic (Dynamic Rust)](https://github.com/AndrewQng/DynamicRust)** originally created by **AndrewNg (AndrewQng)** (Copyright © 2026 AndrewNg).  
> Distributed under the same **GNU General Public License v3.0 (`GPL-3.0-only`)** — see [LICENSE](LICENSE), [NOTICE](NOTICE), and [CHANGELOG.md](CHANGELOG.md). This fork is **not** an official Rustamic release.

---

## 🖼️ Preview

<div align="center">

| **Expanded Liquid Glass Now Playing** | **Compact Idle Pill (Album Art · EQ · Clock)** |
| :---: | :---: |
| <img src="docs/screenshots/island-expanded.jpg" alt="Expanded Liquid Glass Dynamic Island" width="100%" /> | <img src="docs/screenshots/island-collapsed.jpg" alt="Compact Idle Pill" width="100%" /> |

</div>

---

## 🚀 What's New in This Fork

All modifications on top of upstream `v1.7.2` *(full technical changelog in [CHANGELOG.md](CHANGELOG.md))*:

- **🛡️ Web Browsing Mode + YouTube AdBlock (`browser-extension/` v1.1.0)**:
  - Dedicated **`YT AdBlock` / `Chặn QC YT`** toggle right inside **Settings Studio → Web Browsing Mode**, synced live over `127.0.0.1:27184` to the companion Manifest V3 extension.
  - 3-layer ad blocking on **YouTube** (`www.youtube.com`) and **YouTube Music** (`music.youtube.com`): `MAIN`-world player response ad stripping (`adPlacements` / `playerAds` / `adSlots`), cosmetic CSS banner/feed hiding, and an instant mute + fast-forward + auto-skip fallback that restores your exact volume/mute & playback speed afterward.
  - Filters out ad titles (`Advertisement`, `Quảng cáo`, `Sponsored`) and short social feed clips (TikTok, Facebook, Threads, Shorts) so your music card and lyrics stay uninterrupted.
- **⏱️ Customizable Focus Timer (`1s – 24h`)**:
  - No longer restricted to fixed presets — click the duration pill or the large countdown clock to type any custom duration (`10`, `1.5`, `12:30`, `1:30:00`, `45s`, `1h30m`, `2m 30s`).
  - Pixel-centered vector `−` / `+` circular stepper buttons and direct mouse-wheel adjustment over the timer, `H:MM:SS` formatting on both expanded & compact views, and persistent `focus_duration_secs` saved in config.
- **🔔 Notifications Panel & Windows Action Center Sync**:
  - Dedicated **Notifications** page with 25-item history, unread dot indicator, scroll thumb, click-to-open source app/tab, per-item dismiss, and reliable **Clear All** (with viewport-clipped scroll hitboxes so scrolled rows never shadow header controls).
  - Syncs **Clear All** and single-item dismissal directly with Windows Action Center (`UserNotificationListener::ClearNotifications` / `RemoveNotification`) and clears pending queues, alongside native Windows toast popup suppression.
- **📊 Multi-GPU System Monitor**:
  - Enumerates all physical GPUs (iGPU + dGPU) via DXGI + Windows PDH (`%` utilization & Dedicated/Shared VRAM GB) with dynamically sized cards and uniform spacing.
- **🧲 Taskbar-Left Auto-Dock & Smart Deduplication**:
  - Dragging the Island onto the Windows taskbar docks cleanly to `taskbar-left`; while locked inside the taskbar, detects live taskbar widgets (Clock, Battery, Mic/Camera privacy, CPU/RAM) and hides duplicates on the Island until unlocked or moved away.
- **🌐 Standalone Built-in VPN Page (Windows)**:
  - Zero third-party VPN client required — uses native Windows SSTP/L2TP (`rasdial`) with live VPNGate servers, `AUTO` fastest-route failover, Country & Server IP picker, and live public IP readout.
- **✨ Cleaner Expanded Utility Bar**:
  - Displays the Audio Output device button exclusively on the Media page and keeps Pin, Lock, and Studio aligned cleanly across all other pages.

---

## ✨ Features

### ⚡ Event-Driven High-Refresh-Rate Engine (`60Hz – 360Hz+`)
- **100% Native Rust, Zero Browser Runtime**: Direct3D 11, Direct2D 1, DirectWrite, `Windows.UI.Composition` GPU HostBackdrop blur, WIC, WinHTTP, and Win32/WinRT on **Windows**; pure Rust `objc2` AppKit + CoreAudio on **macOS (Universal)**; pure Rust Wayland/X11 + `swash` + MPRIS2 + PipeWire/PulseAudio on **Linux**.
- **Frame-Rate-Independent Spring Physics**: Critically-damped exponential transitions (`1 - e^(-k·dt)`) scale across 60Hz–360Hz+ displays.
- **Zero-Polling Kernel Architecture**: Hybrid Raw Input (`WM_INPUT`) hit-testing with 0 idle wakeups (`0.00%` idle CPU), event-driven SMTC/WinRT/CoreAudio/Registry/WinEvent hooks, and DXGI `Present1` dirty-rect rendering.

### 🎶 Native Live Synced Lyrics & Media Controls
- **Beat-Accurate Sync & SponsorBlock MV Alignment**: Queries **LRCLIB** + **NetEase Cloud Music** with persistent atomic disk cache, automatic SponsorBlock (`music_offtopic`) MV intro/skit alignment, and speed-edit (`Slowed` / `Sped Up` / `Nightcore`) consensus retiming.
- **Flexible Lyric Pill & Expanded Stage**: 1/2/3 compact lines, Auto-Fit or Fixed width, Left/Center/Right alignment, Fade/Slide/Karaoke/Off transitions, wired/Bluetooth/per-song sync offsets, and a 3-line Liquid Glass expanded lyrics stage.
- **Universal Media Controls**: Spotify (including OAuth PKCE Like sync), YouTube / YouTube Music, Apple Music (with UIA Shuffle/Repeat), SoundCloud, and VLC — with album-art adaptive Liquid Glass tinting, interactive seek timeline, multi-session switcher, audio output switcher, and double-click to jump to the active app/tab.

### 🎛️ Built-In Settings Studio (EN / VI / 中文)
Click **⚙** inside the expanded Island (or right-click the tray icon) to customize every option live — every numeric control supports both sliders and direct typing:

| Tab | Controls |
| :--- | :--- |
| **Engine & Font** | Target Refresh Rate (`Auto` or `30–500Hz`) · Hit-Test Rate · RAM Mode (`Ultra-Low` / `Balanced` / `Perf`) · Animation Speed · VSync / Reduce Motion / Live FPS · DirectWrite Rendering, Font Family (`Inter`, `Plus Jakarta Sans`, `Segoe UI Variable Text`, or any installed font), Scale & Weight |
| **Liquid Glass** | 4 GPU Glass Presets (`Liquid`, `Crystal`, `Frosted`, `Smoked`) · Glass Opacity · Specular Rim · Soft Drop Shadow · Ambient Album-Art Glow · 8 Accent Colors |
| **Island Behavior** | Language (`EN` / `VI` / `中文`) · Free Drag, Magnetic Auto-Snap & Multi-Monitor Presets · Auto-Hide at Top Edge · Keep Expanded · Hover Delay & Instant `0ms` Collapse · Vector Scale (`85%–125%`) · Live Synced Lyrics · **Web Browsing Mode + YT AdBlock** · Idle Clock · Battery · CPU/RAM/GPU Telemetry · Privacy Dots · Notifications & Native Toast Hiding · Fullscreen Auto-Hide · Ctrl Click-Through · Ghost Mode · Start with Windows · Reset |

---

## 🧩 Browser Extension (YouTube AdBlock & Media Bridge)

The optional Manifest V3 companion extension in [`browser-extension/`](browser-extension/) (~15 KB, pure Vanilla JS) powers:
- **YouTube & YouTube Music AdBlock** (automatically synced with **Settings Studio → Web Browsing Mode → YT AdBlock / Chặn QC YT**)
- **Real-time Shuffle, Repeat / Loop, and Like / Favorite** sync & control on YouTube, YouTube Music, SoundCloud, and Spotify Web (including Free accounts)

### Install in Chrome / Edge / Brave / Cốc Cốc
1. Open `chrome://extensions` (or `edge://extensions`).
2. Enable **Developer mode** (*Chế độ dành cho nhà phát triển*).
3. Click **Load unpacked** (*Tải tiện ích đã giải nén*) and select the [`browser-extension`](browser-extension/) folder.
4. In DynamicRust, open **Settings Studio → Island Behavior → Web Browsing Mode** and enable **YT AdBlock (`Chặn QC YT`)**, then refresh any already-open YouTube tab.

---

## 📊 Benchmarks

Measured live on Windows 11 (x64, 240Hz display):

| Metric | Legacy WebView2 / Chromium | **DynamicRust (Native GPU)** | Improvement |
| :--- | :---: | :---: | :---: |
| **Standalone `.exe` Size** | `3.64 MB` *(+ Edge WebView2)* | **`~1.6 MB`** *(all-in-one, 2 fonts + VPN + lyrics)* | **~2.3× smaller** |
| **Total Real RAM (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 14 MB`** *(1 process)* | **~76% less RAM** |
| **Active Music / 240Hz CPU** | `24.9%` | **`~0.22% – 0.56%`** | **~44–100× lower CPU** |
| **Idle CPU Usage** | `1–4%` | **`0.00%`** *(0-polling kernel sleep)* | **Zero idle drain** |
| **WebView2 / Browser Processes** | `5–7 processes` | **`0`** | **100% Native** |
| **Cold Startup Time** | `~600 ms` | **`< 20 ms`** | **Instant launch** |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    subgraph OS["OS Native APIs & Companion Bridge"]
        SMTC["WinRT SMTC & Toasts<br/>Action Center Sync + TabStrip UIA"]
        LYR["Native HTTP Lyrics<br/>LRCLIB + NetEase + SponsorBlock"]
        WASAPI["COM Core Audio<br/>Volume & Output Devices"]
        SYS["Hardware & System<br/>DXGI/PDH Multi-GPU · VPN · Privacy"]
        EXT["Browser Bridge (127.0.0.1:27184)<br/>Media Controls + YouTube AdBlock"]
    end

    subgraph CORE["DynamicRust (Single Native Process)"]
        BG["Event-Driven Workers<br/>(0.00% Idle CPU)"]
        LOOP["Demand-Driven UI Loop<br/>(MsgWaitForMultipleObjectsEx + Raw Input)"]
        UI["Spring Physics, Focus Timer, Notifications,<br/>VPN, Lyrics & Studio UI (ui.rs)"]
        GPU["D3D11 · D2D1 · DirectWrite · WIC<br/>(AppKit on macOS · Wayland/X11 + swash on Linux)"]
    end

    SMTC --> BG
    LYR --> BG
    WASAPI --> BG
    SYS --> BG
    EXT --> BG
    BG --> LOOP
    LOOP --> UI
    UI --> GPU
```

---

## 🛠️ Build From Source

### Prerequisites
- **Windows 10 / 11 (x64)**, **macOS 13+ (Apple Silicon / Intel)**, or **Linux (x86_64 — Wayland / X11)**
- [Rust toolchain](https://rustup.rs/) (stable)

### Test, Lint & Compile Release Binary
```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Output binaries:
```text
Windows: target/release/dynamic-rust.exe
macOS:   ./packaging/build-macos-dmg.sh v1.7.2
Linux:   target/release/dynamic-rust
```

> Settings & cached lyrics are stored locally in `%APPDATA%\DynamicRust\` (Windows), `~/Library/Application Support/DynamicRust/` (macOS), or `~/.config/DynamicRust/` (Linux).

---

## 🙏 Community Credits

Huge thanks to upstream creator **AndrewNg (AndrewQng)** and everyone who contributed reports and suggestions to the upstream project (see full details in [CHANGELOG.md](CHANGELOG.md)):

- **AndrewNg (AndrewQng)** — original creator of [Rustamic (Dynamic Rust)](https://github.com/AndrewQng/DynamicRust)
- **@Imaginalities** — cross-platform `swash` font pipeline, 10 MB Linux RSS & rendering/audio/lyrics optimization overhaul (`v1.6.0`, PR #14)
- **sicula.mint3**, **nld_1.12**, **hoangf._.cun**, **adsk043**, **alt.dxdiag**, **odd.ynd**, **buh_buh.dark**, **inshostline**, **dinbatrenxega**, **_baothanhbin_**, **norsche.33**, **t_hoang487**, **quativated**, **mduc_28** — community bug reports & feature suggestions

---

## 📜 License & Attribution

Original work Copyright © 2026 **AndrewNg (AndrewQng)**.  
Community fork modifications Copyright © 2026 **Ke1Tran666**.

This project is licensed under the **[GNU General Public License v3.0 (GPL-3.0-only)](LICENSE)**.

If you fork, clone, modify, extend, or redistribute this project (in source or binary form), you **must**:
1. **Credit the original author**: Preserve [LICENSE](LICENSE) and [NOTICE](NOTICE) and visibly attribute **AndrewNg (AndrewQng)** with a link to [github.com/AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust).
2. **State your changes**: Clearly document modifications made to the original source code.
3. **Keep it open under GPLv3**: Release any derivative work under the same **GNU GPL v3.0** license with full corresponding source code publicly available.
4. **Respect branding**: Do not use the **Rustamic** name or official logos to impersonate an official release.
