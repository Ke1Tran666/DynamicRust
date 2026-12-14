<p align="center">
  <b>English</b> · <a href="README.vi.md">Tiếng Việt</a>
</p>

<p align="center">
  <img src="icons/icon.png" width="108" alt="DynamicRust">
</p>

<h1 align="center">DynamicRust</h1>

<p align="center">
  <b>Native pure-Rust Liquid Glass Dynamic Island for Windows 10/11, macOS, and Linux.</b><br>
  ~1.6 MB · ~11 MB RAM · 0.00% Idle CPU · 60Hz–360Hz+ · Open source under GPL-3.0.
</p>

<p align="center">
  <a href="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml"><img src="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><img src="https://img.shields.io/github/v/release/Ke1Tran666/DynamicRust?label=latest%20release&color=10b981" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-1e293b" alt="Windows | macOS | Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-0ea5e9" alt="License GPL-3.0"></a>
</p>

<p align="center">
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Download for Windows</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Download for macOS</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Download for Linux</b></a>
</p>

<p align="center">
  <img src="docs/screenshots/dynamic-expansion.png" width="880" alt="DynamicRust Expanded Liquid Glass Island">
</p>

> **Community Fork Notice (GPL-3.0):** This repository is an unofficial community fork / custom build based on **[Rustamic (Dynamic Rust)](https://github.com/AndrewQng/DynamicRust)** originally created by **AndrewNg (AndrewQng)** (Copyright © 2026 AndrewNg). Distributed under **GNU General Public License v3.0 (`GPL-3.0-only`)** — see [LICENSE](LICENSE), [NOTICE](NOTICE), and [CHANGELOG.md](CHANGELOG.md). Not an official Rustamic release.

---

## Desktop overlays shouldn't eat 200 MB of RAM or drain your CPU.

Most desktop widgets and media overlays bundle Chromium or WebView2, spawning half a dozen background processes, stuttering on high-refresh monitors, and polling the OS nonstop even when nothing is playing.

**DynamicRust** is written in **100% pure native Rust** with frame-rate-independent Liquid Glass spring physics (`60Hz–360Hz+`), event-driven kernel sleep (`0.00%` idle CPU), and deep OS integration across **Windows, macOS, and Linux** — combining media controls, live synced lyrics, a multi-tab browser bridge with YouTube AdBlock, a custom focus timer, file shelf, multi-GPU monitor, notifications center, and standalone Windows VPN in a single ~1.6 MB binary.

---

## Key Features

### 1. Media Controls, Live Synced Lyrics & Multi-Tab Browser Bridge
- **Universal Media Controls:** Syncs with **Spotify** (including OAuth PKCE Like), **YouTube / YouTube Music**, **Apple Music** (Windows UIA Shuffle/Repeat), **SoundCloud**, and **VLC** — with album-art adaptive Liquid Glass tinting, interactive wavy seekbar, real-time WASAPI loopback spectrum visualizer, 1-click audio output switcher, and mouse-wheel multi-source switching (`1/N`).
- **Multi-Tab Browser Bridge & YouTube AdBlock ([`browser-extension/`](browser-extension/) v1.2.0):** Pure Vanilla JS Manifest V3 extension over localhost (`127.0.0.1:27184`) providing multi-tab media isolation (**YouTube, YouTube Music, Facebook, Spotify Web, SoundCloud**), primary/standby browser profile coordination, Shuffle/Repeat/Like sync, focus/close active tab actions, and 3-layer **YouTube AdBlock** synced with **Web Browsing Mode**.
- **Beat-Accurate Live Synced Lyrics:** Queries Unison (`videoId`), **LRCLIB**, and **NetEase Cloud Music** with automatic **SponsorBlock** MV intro alignment, speed-edit (`Slowed` / `Sped Up` / `Nightcore`) retiming, 24-track instant RAM LRU + atomic disk cache, wired/Bluetooth & per-song offsets, and automatic filtering of social/Shorts clips.

### 2. Productivity, Hardware Telemetry, Notifications & Built-In VPN
- **Customizable Focus Timer (`1s – 24h`):** Quick presets plus direct typed durations (`10`, `1.5`, `12:30`, `1:30:00`, `45s`, `1h30m`), circular `−`/`+` steppers, mouse-wheel adjustment, `H:MM:SS` readout, and persistent config storage.
- **File Drop Shelf:** Drag files into the Island to pin references and drag them back out into any app via native OLE drag-and-drop.
- **Multi-GPU System Monitor:** Enumerates all physical GPUs (iGPU + dGPU) via DXGI + Windows PDH (`%` utilization & Dedicated/Shared VRAM GB) alongside live CPU & RAM metrics.
- **Notifications Center & Native Toast Interception:** Keeps a 25-item history with unread indicators, click-to-open source app/tab, per-item dismiss, **Clear All** synced directly with Windows Action Center, and native Windows toast popup suppression.
- **Standalone Built-In VPN (Windows):** Zero third-party VPN client required — uses native Windows SSTP/L2TP (`rasdial`) with live VPNGate relays, `AUTO` fastest route with **Steam Store & Workshop verification (`1.1.1.1` DNS)**, automatic failover if a relay is blocked, live Steam status pill, country/IP picker, and public IP readout.
- **Smart Positioning & Taskbar Auto-Dock:** Free drag with magnetic auto-snap (hold `Shift` to bypass), top-edge auto-hide, **Keep Expanded** pin mode, **Ctrl+Hover** click-through, and Windows `taskbar-left` auto-dock with live taskbar widget deduplication.

| Expanded Liquid Glass Island | Compact Idle Pill (Album Art · EQ · Clock) |
| :---: | :---: |
| <img src="docs/screenshots/dynamic-expansion.png" alt="DynamicRust Expanded Island"> | <img src="docs/screenshots/collapsed-dynamic.png" alt="DynamicRust Compact Idle Pill"> |

---

## Island Views & Studio

Use the mouse wheel or the vertical dot rail inside the expanded Island to cycle across 6 views, or open **Settings Studio (`⚙`)** for live EN / VI / 中文 customization:

| Section | View | Purpose |
| :--- | :--- | :--- |
| **Expanded Island** | **Media & Lyrics** | Playback controls, wavy seekbar, 3-line synced lyrics stage, audio output & `1/N` source switcher |
| | **Focus Timer** | Custom `1s–24h` Pomodoro/countdown timer with direct typing, steppers, and scroll tuning |
| | **File Shelf** | Drag-in temporary file pinning and drag-out sharing to Explorer, browsers, or chat apps |
| | **System Monitor** | Real-time CPU, RAM, and all physical GPUs (iGPU + dGPU utilization & VRAM) |
| | **Notifications** | 25-item notification history with unread badge, click-to-open, and Windows Action Center sync |
| | **Built-In VPN** | Standalone Windows SSTP/L2TP VPN with `AUTO` Steam/Workshop check, country picker & live IP |
| **Settings Studio** | **Engine & Font** | Refresh rate (`Auto` / `30–500Hz`), RAM mode, VSync, DirectWrite rendering, custom fonts & weight |
| | **Liquid Glass** | 4 GPU presets (`Liquid`, `Crystal`, `Frosted`, `Smoked`), opacity, rim glow, album tint & 8 accents |
| | **Island Behavior** | Language (`EN` / `VI` / `中文`), docking, auto-hide, scale (`85%–125%`), Lyrics, Web Browsing + YT AdBlock & Notifications |

---

## Privacy & Local-First Design

DynamicRust is built to stay private, transparent, and local-first ([PRIVACY.md](PRIVACY.md)):

- **Zero telemetry & no accounts:** No sign-in, no analytics, no advertising or crash-reporting SDKs, and no tracking headers.
- **Self-hosted embedded fonts:** `Inter` and `Plus Jakarta Sans` are bundled directly inside the binary.
- **Opt-in network features only:** Live Synced Lyrics (LRCLIB / NetEase / privacy-preserving SponsorBlock 4-hex SHA-256 k-anonymity lookup) and VPN server list refreshes are completely optional; disable Lyrics for 100% offline operation.
- **Hardened localhost bridge:** The extension bridge on `127.0.0.1:27184` enforces strict `Host` DNS-rebinding protection, extension-only `Origin`/CORS allowlists, and bounded concurrent connections ([src/browser_bridge.rs](src/browser_bridge.rs)).
- **Local storage only:** Settings and cached lyrics live strictly in `%APPDATA%\DynamicRust\` (Windows), `~/Library/Application Support/DynamicRust/` (macOS), or `~/.config/DynamicRust/` (Linux).

---

## Lightweight & Native Performance

Compiled with Rust release `LTO + opt-level="s" + strip` and zero browser runtimes, measured live on Windows 11 (x64, 240Hz display):

| Metric | Legacy WebView2 / Chromium | **DynamicRust (Native GPU)** | Improvement |
| :--- | :---: | :---: | :---: |
| **Standalone `.exe` Size** | `3.64 MB` *(+ Edge WebView2)* | **`~1.6 MB`** *(all-in-one binary)* | **~2.3× smaller** |
| **Total Real RAM (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 14 MB`** *(1 process)* | **~76% less RAM** |
| **Active Music / 240Hz CPU** | `24.9%` | **`~0.22% – 0.56%`** | **~44–100× lower CPU** |
| **Idle CPU Usage** | `1–4%` | **`0.00%`** *(0-polling kernel sleep)* | **Zero idle drain** |
| **Browser Helper Processes** | `5–7 processes` | **`0`** | **100% Native** |
| **Cold Startup Time** | `~600 ms` | **`< 20 ms`** | **Instant launch** |

| Package | Supported OS | Formats | Notes |
| :--- | :--- | :--- | :--- |
| **Windows** | Windows 10, 11 (x64) | `.exe` (Portable) · `.msix` · `Extension .zip` | **~1.6 MB** standalone executable |
| **macOS** | macOS 13+ (Apple Silicon & Intel) | `.dmg` (`Universal aarch64 + x86_64`) | Built via GitHub Actions |
| **Linux** | Ubuntu & x86_64 distros (Wayland / X11) | `.tar.gz` (Portable) | Built via GitHub Actions |

### Installation & Extension Notes
*(For step-by-step controls, shortcuts, and troubleshooting, see the [Usage Guide](docs/USAGE.md).)*
- **Windows:**
  - Run `DynamicRust-*-windows-x64.exe` directly (portable) or install the `.msix` package. If SmartScreen prompts on unsigned community builds, click **More info → Run anyway** (or inspect and build from source).
  - **Optional Browser Extension (YouTube AdBlock & Multi-Tab Bridge):** Open `chrome://extensions` (or `edge://extensions`), enable **Developer mode**, click **Load unpacked**, and select the [`browser-extension/`](browser-extension/) folder (or extract `Rustamic-Browser-Extension-*.zip`). Enable **YT AdBlock (`Chặn QC YT`)** in **Settings Studio → Island Behavior → Web Browsing Mode**.
- **macOS:**
  - Open the `.dmg` and drag `Rustamic.app` to **Applications**. On unsigned builds blocked by Gatekeeper, run `xattr -dr com.apple.quarantine /Applications/Rustamic.app`.
- **Linux:**
  - Extract the archive and run `./rustamic` (`chmod +x rustamic`).

---

## Architecture & Tech Stack

DynamicRust shares a single event-driven UI & state engine ([src/ui.rs](src/ui.rs)) across native OS backends with zero Electron or WebView dependencies:

- **Windows Backend:** Pure Rust [`windows`](https://crates.io/crates/windows) (`0.58`) — Direct3D 11, Direct2D 1, DirectWrite, `Windows.UI.Composition` HostBackdrop blur, WIC, WinRT SMTC & `UserNotificationListener`, WASAPI CoreAudio, DXGI/PDH Multi-GPU, WinHTTP, and native RAS SSTP/L2TP.
- **macOS Backend:** Pure Rust [`objc2`](https://crates.io/crates/objc2) (`AppKit`, `Foundation`, `CoreGraphics`, `QuartzCore`) + [`tiny-skia`](https://crates.io/crates/tiny-skia) + [`swash`](https://crates.io/crates/swash).
- **Linux Backend:** Pure Rust [`wayland-client`](https://crates.io/crates/wayland-client) (`wlr`/`plasma` layer-shell protocols) + [`x11rb`](https://crates.io/crates/x11rb) + [`zbus`](https://crates.io/crates/zbus) (MPRIS2) + `tiny-skia` + `swash`.
- **Browser Bridge:** Zero-dependency Rust HTTP long-poll server ([src/browser_bridge.rs](src/browser_bridge.rs)) paired with a Manifest V3 Vanilla JS extension ([browser-extension/](browser-extension/)).

---

## Build from Source

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (stable) & Cargo
- Target OS: **Windows 10/11 (x64)**, **macOS 13+ (Apple Silicon / Intel)**, or **Linux (x86_64 — Wayland / X11)**

### Development & Testing
```bash
# Run unit tests and strict Clippy lints (mirrors CI)
cargo test
cargo clippy --all-targets -- -D warnings

# Run in debug mode
cargo run
```

### Packaging
```bash
# Build optimized release binary
cargo build --release
```

```text
Windows: target/release/dynamic-rust.exe  (or ./packaging/build-msix.ps1)
macOS:   ./packaging/build-macos-dmg.sh v1.7.2
Linux:   target/release/dynamic-rust
```

Pushing a `v*.*.*` tag triggers [.github/workflows/release.yml](.github/workflows/release.yml) to automatically build release artifacts for **Windows, macOS (Universal), and Linux**, plus the companion Browser Extension archive.

---

## Documentation, Credits & License

- **Usage Guide (English):** [docs/USAGE.md](docs/USAGE.md)
- **Browser Extension Guide:** [browser-extension/README.md](browser-extension/README.md)
- **Full Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **Privacy Policy:** [PRIVACY.md](PRIVACY.md)
- **Upstream Attribution Notice:** [NOTICE](NOTICE)
- **Community Credits:** Huge thanks to upstream creator **AndrewNg (AndrewQng)** ([github.com/AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)), **@Imaginalities** (cross-platform `swash` & optimization overhaul), and all community contributors listed in [CHANGELOG.md](CHANGELOG.md).
- **License:** Original work Copyright © 2026 **AndrewNg (AndrewQng)**; community fork modifications Copyright © 2026 **Ke1Tran666**. Licensed under **GNU General Public License v3.0 (`GPL-3.0-only`)** — see [LICENSE](LICENSE) and [NOTICE](NOTICE).
