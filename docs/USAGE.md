<p align="center">
  <b>English</b> · <a href="USAGE.vi.md">Tiếng Việt</a> · <a href="../README.md">Back to README</a>
</p>

# OrbiBar Usage Guide

A complete guide to installing, controlling, and customizing every feature in **OrbiBar** across **Windows 10/11, macOS, and Linux**.

> **Contents**
> 1. [Launch & Basic Controls](#1-launch--basic-controls)
> 2. [6 Expanded Bar Views](#2-6-expanded-bar-views)
> 3. [Top-Right Utility Buttons](#3-top-right-utility-buttons)
> 4. [OrbiBar Studio Reference](#4-orbibar-studio-reference)
> 5. [Optional Browser Extension (OrbiBar Media Bridge)](#5-optional-browser-extension-orbibar-media-bridge)
> 6. [Config Paths & Quick Troubleshooting](#6-config-paths--quick-troubleshooting)

---

## 1. Launch & Basic Controls

### Starting the App
- **Windows:** Run `OrbiBar-*-windows-x64.exe` directly (portable, no installer needed) or install the `OrbiBar-*-x64.msix` package.
- **macOS:** Open the `.dmg` and drag `OrbiBar.app` to **Applications**. On first launch if Gatekeeper warns on unsigned builds, right-click → **Open** (or run `xattr -dr com.apple.quarantine /Applications/OrbiBar.app`).
- **Linux:** Extract the `.tar.gz` archive and run `./orbibar` (`chmod +x orbibar`).

### Quick Interaction Cheat Sheet

| Action | Result |
| :--- | :--- |
| **Hover over the bar** | Smoothly expands the interactive control panel |
| **Move cursor outside** | Collapses back to the compact pill (unless pinned) |
| **Double-click bar / click album art** | Jumps directly to the playing app or active browser media tab |
| **Middle-click** | Quick Play / Pause |
| **Scroll wheel while collapsed** (or on volume slider) | Adjusts system volume |
| **Scroll wheel while expanded** | Cycles across the 6 expanded views |
| **Click / scroll the `1/N` source switcher** | Switches between active desktop media apps (Spotify, browsers, VLC, etc.) |
| **Click / scroll the `1/N` browser tab pill** | Switches directly between playing and paused media tabs in the active Windows browser |
| **Click a previous/next lyric line** | Instantly snaps & saves per-song lyric sync offset to the live playback clock |
| **Drag empty area on bar** | Reposition anywhere or drag onto the Windows taskbar to auto-dock (hold **`Shift`** to bypass magnetic snap) |
| **Hold `Ctrl` + hover** | Temporary click-through to windows underneath |
| **Right-click tray icon** | Show/Hide OrbiBar, open **OrbiBar Studio**, or **Quit** |

---

## 2. 6 Expanded Bar Views

When the bar is expanded, **scroll the mouse wheel** or click the **vertical dot rail** on the right edge to switch views:

### 1. Media & Live Synced Lyrics
- Automatically connects to **Spotify**, **YouTube / YouTube Music**, **Apple Music**, **SoundCloud**, **VLC**, and any SMTC/MPRIS player.
- Control **Play/Pause**, **Previous/Next**, interactive wavy seekbar, **Shuffle**, **Repeat**, and **Like**.
- **Quick Audio Output Switcher:** Click the **speaker/headphone** icon in the top-right bar (visible only on the Media view) to switch between Speakers, Headphones, Monitors, and Bluetooth devices in one click.
- **Multi-App Switcher (`1/N`):** Click or scroll over the source switcher to cycle across desktop apps and browsers.
- **Native Browser Tab Switcher (`1/N`, Zero Extension Required):** When your active Windows browser has 2 or more open media tabs (audio-playing or paused tabs on **YouTube, YouTube Music, Spotify Web, SoundCloud, Apple Music**), a stacked-tab **`1/N`** pill appears beside the artist line. Click or scroll over it to cycle tabs with instant cached track/artwork previews; press **Play** while previewing a paused tab to jump directly to that tab and start playback (`K` on YouTube / YT Music, `Space` elsewhere).
- **Live Synced Lyrics & 1-Click Line Sync:** Queries **Unison**, **LRCLIB**, and **NetEase Cloud Music**, cross-aligns LRC timelines with YouTube captions (when the extension is installed) and SponsorBlock MV intros, caches 24 tracks in RAM for instant switching, and supports **clicking any previous/next lyric line** (or scrolling over the lyrics stage) to lock per-song sync immediately (an amber `~sync` badge appears whenever timeline confidence is uncertain).

### 2. Customizable Focus Timer (`1s – 24h`)
- Choose quick presets (`5m` / `15m` / `25m`) or **set any custom duration from 1 second to 24 hours**:
  - **`−` / `+` circular steppers:** Adjust by 1 minute (or 10 seconds when under 1 minute).
  - **Mouse wheel:** Hover over the duration pill, large countdown clock, or `−`/`+` buttons and scroll to adjust directly without switching pages.
  - **Direct typing:** Click the **top-right duration pill** or **large countdown display**, type any format, and press `Enter` (or click **Start** to save and run immediately; `Esc` cancels):
    - Minutes: `10`, `45`, `90`, `1.5` (`01:30`), `0.5` (`00:30`)
    - Clock format: `MM:SS` (`12:30`, `0:45`) or `HH:MM:SS` (`1:30:00`)
    - Units: `30s`, `45m`, `2h`, `1h30m`, `2m 30s`, `1h30`
- Your custom duration is **saved automatically** across restarts.

### 3. File Drop Shelf
- Drag files from Explorer onto the Island to pin quick references.
- Click a file name to open it, drag the handle on the right to drop it into another app (Chrome, Zalo, Messenger, Discord, etc.), click `×` to remove an item, or click **Clear All** to empty the shelf.

### 4. Multi-GPU System Monitor
- Displays real-time **CPU %**, **RAM %**, and **every physical GPU** on your system (both integrated iGPU and discrete dGPU) with utilization `%` and Dedicated/Shared VRAM usage.

### 5. Notifications Center
- Stores up to **25 recent notifications** (Zalo, Messenger, Facebook, Instagram, Threads, Discord, Windows system notifications, etc.) with unread dot indicators.
- Scroll the list with your mouse wheel when more than 4 items are stored.
- Click any notification to jump to its source app or browser tab; click `×` to dismiss one item or **Clear All** to clear everything (automatically synced with Windows Action Center).

### 6. Built-In Standalone VPN (Windows)
- Runs 100% standalone using Windows built-in SSTP/L2TP (`rasdial`) with live VPNGate relays — no third-party VPN client needed.
- **`AUTO` mode:** Probes low-latency relays, configures `1.1.1.1` DNS, and verifies **Steam Store & Workshop** reachability automatically — dropping and failing over to the next clean relay if Steam is blocked.
- **Live Steam Status Pill:** Shows live reachability (`Steam OK`, `Steam...`, `Workshop ✕`, `Steam ✕`) directly on the VPN card; click to re-verify or auto-switch to a working relay.
- Supports manual **Country** or specific **Server IP** selection with live public IP/country readout.

---

## 3. Top-Right Utility Buttons

- **Pin (`Keep Expanded`):** Keeps the Island open even when your cursor moves away.
- **Lock Position (`Lock`):**
  - Locks the Island in place to prevent accidental drags.
  - When docked inside the **Windows Taskbar** and locked, automatically detects existing taskbar widgets (Clock, Battery, Mic/Camera privacy, CPU/RAM) and hides duplicates on the Island. Unlocking or dragging out of the taskbar restores them immediately.
- **Audio Output:** Quick-switches the active output device (shown exclusively on the Media view).
- **OrbiBar Studio (`⚙`):** Opens the live customization window.

---

## 4. OrbiBar Studio Reference

Click **⚙** inside the expanded bar (or right-click the tray icon → **OrbiBar Studio**). Every numeric control supports both **slider dragging** and **clicking the value to type exact numbers**.

| Tab | Key Settings |
| :--- | :--- |
| **Engine & Font** | Target Refresh Rate (`Auto` or `30–500Hz`), Hit-Test Rate, RAM Mode (`Ultra-Low` / `Balanced` / `Perf`), Animation Speed, VSync, Reduce Motion, Live FPS, Font Family (`Inter`, `Plus Jakarta Sans`, `Segoe UI Variable Text`, or any installed font), Scale, Weight & DirectWrite Rendering |
| **Liquid Glass** | 4 Glass Presets (`Liquid`, `Crystal`, `Frosted`, `Smoked`), Glass Opacity, Specular Rim, Soft Drop Shadow, Album-Art Ambient Glow, and 8 Accent Colors |
| **Island Behavior** | Language (**English / Tiếng Việt / 中文**), Docking & **Magnetic Auto-Snap**, **Auto-Hide at Top Edge**, Hover Delay & Collapse Timing, Vector Scale (`85%–125%`), **Live Synced Lyrics**, **Web Browsing Mode** (auto-ignore TikTok, Reels, Shorts), **Hide Windows Volume / Brightness Flyout**, Idle Clock, Battery, CPU/RAM/GPU Telemetry, Camera/Mic Privacy Dots, Notifications & Hide Native Windows Popups, Fullscreen Auto-Hide, Ctrl Click-Through, Ghost Mode (hide from screen capture/OBS), Start with Windows (`StartupTask` on MSIX / Registry on portable), Reset All |

---

## 5. Optional Browser Extension (OrbiBar Media Bridge)

Multi-tab browser media switching works natively on Windows without any extension. Installing the optional companion extension **OrbiBar Media Bridge** (`browser-extension/`) additionally unlocks:
- **Live Shuffle, Repeat & Like Sync:** Real-time control on YouTube, YouTube Music, SoundCloud, and Spotify Web (including Free accounts).
- **YouTube Caption Cross-Alignment:** Streams YouTube manual/ASR captions over localhost (`127.0.0.1:27184`) so OrbiBar can automatically align LRC lyrics across MV intros, skits, and tempo differences.

*(Note: The in-app YouTube AdBlock toggle is temporarily disabled in `v2.0.1`.)*

### Installation (Chrome / Edge / Brave / Cốc Cốc)
1. Download and extract `OrbiBar-Browser-Extension-*.zip` from Releases (or use the `browser-extension/` folder from this repository).
2. Open `chrome://extensions` (Chrome) or `edge://extensions` (Edge).
3. Enable **Developer mode** in the top-right corner.
4. Click **Load unpacked** and select the `browser-extension` folder.
5. Click the extension icon to verify **Connected**, then refresh any open YouTube/Spotify Web tab.

---

## 6. Config Paths & Quick Troubleshooting

### Configuration & Lyrics Cache Locations
- **Windows:** `%APPDATA%\DynamicRust\` *(preserved for seamless upgrades)*
- **macOS:** `~/Library/Application Support/DynamicRust/`
- **Linux:** `~/.config/DynamicRust/`

### Quick Troubleshooting
- **Extension shows `Offline`:** Make sure **OrbiBar** is running, then click **Reconnect** inside the extension popup.
- **Browser tab switcher (`1/N`) doesn't appear:** Make sure at least 2 media tabs (audio-playing or paused YouTube / YT Music / Spotify Web / SoundCloud / Apple Music tabs) are open in the active Windows browser.
- **Lyrics feel slightly early/late on a music video:** Click the line currently being sung on the expanded lyrics stage to snap sync in 1 click, or scroll over the lyrics stage to nudge by `±0.5s`.
- **Notifications not appearing in the Notifications view:** Check that **Notifications** is enabled in **OrbiBar Studio → Island Behavior**, and verify Windows Notification access permissions are enabled.
- **VPN relay connected but Steam/Workshop shows blocked:** Click the **Steam status pill** inside the VPN panel to re-check or automatically rotate to a clean relay.
- **Reset everything to defaults:** Open **OrbiBar Studio → Island Behavior → Reset** at the bottom.
