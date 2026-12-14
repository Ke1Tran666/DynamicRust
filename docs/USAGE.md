<p align="center">
  <b>English</b> · <a href="USAGE.vi.md">Tiếng Việt</a> · <a href="../README.md">Back to README</a>
</p>

# DynamicRust Usage Guide

A complete guide to installing, controlling, and customizing every feature in **DynamicRust** across **Windows 10/11, macOS, and Linux**.

> **Contents**
> 1. [Launch & Basic Controls](#1-launch--basic-controls)
> 2. [6 Expanded Island Views](#2-6-expanded-island-views)
> 3. [Top-Right Utility Buttons](#3-top-right-utility-buttons)
> 4. [Settings Studio Reference](#4-settings-studio-reference)
> 5. [Browser Extension (Multi-Tab Bridge & YouTube AdBlock)](#5-browser-extension-multi-tab-bridge--youtube-adblock)
> 6. [Config Paths & Quick Troubleshooting](#6-config-paths--quick-troubleshooting)

---

## 1. Launch & Basic Controls

### Starting the App
- **Windows:** Run `DynamicRust-*-windows-x64.exe` directly (portable, no installer needed) or install the `.msix` package.
- **macOS:** Open the `.dmg` and drag `Rustamic.app` to **Applications**. On first launch if Gatekeeper warns on unsigned builds, right-click → **Open** (or run `xattr -dr com.apple.quarantine /Applications/Rustamic.app`).
- **Linux:** Extract the `.tar.gz` archive and run `./rustamic` (`chmod +x rustamic`).

### Quick Interaction Cheat Sheet

| Action | Result |
| :--- | :--- |
| **Hover over the Island** | Smoothly expands the interactive control panel |
| **Move cursor outside** | Collapses back to the compact pill (unless pinned) |
| **Double-click Island / click album art** | Jumps directly to the playing app or active browser media tab |
| **Middle-click** | Quick Play / Pause |
| **Scroll wheel while collapsed** (or on volume slider) | Adjusts system volume |
| **Scroll wheel while expanded** | Cycles across the 6 expanded views |
| **Scroll wheel over the `1/N` source switcher** | Switches between active media apps and browser tabs |
| **Drag empty area on Island** | Reposition anywhere or drag onto the Windows taskbar to auto-dock (hold **`Shift`** to bypass magnetic snap) |
| **Hold `Ctrl` + hover** | Temporary click-through to windows underneath |
| **Right-click tray icon** | Show/Hide Island, open **Settings Studio**, or **Quit** |

---

## 2. 6 Expanded Island Views

When the Island is expanded, **scroll the mouse wheel** or click the **vertical dot rail** on the right edge to switch views:

### 1. Media & Live Synced Lyrics
- Automatically connects to **Spotify**, **YouTube / YouTube Music**, **Apple Music**, **SoundCloud**, **VLC**, and any SMTC/MPRIS player.
- Control **Play/Pause**, **Previous/Next**, interactive wavy seekbar, **Shuffle**, **Repeat**, and **Like**.
- **Quick Audio Output Switcher:** Click the **speaker/headphone** icon in the top-right bar (visible only on the Media view) to switch between Speakers, Headphones, Monitors, and Bluetooth devices in one click.
- **Multi-Source Switcher (`1/N`):** Click or scroll over the `1/N` pill to switch across desktop players and individual browser media tabs (when the Browser Extension is installed). You can also focus or close the active browser media tab directly from the Island.
- **Live Synced Lyrics:** Automatically fetches beat-synced lyrics with SponsorBlock MV intro alignment, 24-track instant RAM LRU cache, wired/Bluetooth offsets, per-song offsets, and automatic filtering of social clips/Shorts.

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
- **Settings Studio (`⚙`):** Opens the live customization window.

---

## 4. Settings Studio Reference

Click **⚙** inside the expanded Island (or right-click the tray icon → **Settings Studio**). Every numeric control supports both **slider dragging** and **clicking the value to type exact numbers**.

| Tab | Key Settings |
| :--- | :--- |
| **Engine & Font** | Target Refresh Rate (`Auto` or `30–500Hz`), Hit-Test Rate, RAM Mode (`Ultra-Low` / `Balanced` / `Perf`), Animation Speed, VSync, Reduce Motion, Live FPS, Font Family (`Inter`, `Plus Jakarta Sans`, `Segoe UI Variable Text`, or any installed font), Scale, Weight & DirectWrite Rendering |
| **Liquid Glass** | 4 Glass Presets (`Liquid`, `Crystal`, `Frosted`, `Smoked`), Glass Opacity, Specular Rim, Soft Drop Shadow, Album-Art Ambient Glow, and 8 Accent Colors |
| **Island Behavior** | Language (**English / Tiếng Việt / 中文**), Docking & **Magnetic Auto-Snap**, **Auto-Hide at Top Edge**, Hover Delay & Collapse Timing, Vector Scale (`85%–125%`), **Live Synced Lyrics**, **Web Browsing Mode + YT AdBlock**, Idle Clock, Battery, CPU/RAM/GPU Telemetry, Camera/Mic Privacy Dots, Notifications & Hide Native Windows Popups, Fullscreen Auto-Hide, Ctrl Click-Through, Ghost Mode (hide from screen capture/OBS), Start with Windows, Reset All |

---

## 5. Browser Extension (Multi-Tab Bridge & YouTube AdBlock)

The optional companion extension **Rustamic Media Bridge** (`browser-extension/`, v1.2.0) unlocks:
- **Multi-Tab Media Isolation:** Tracks individual media tabs across **YouTube, YouTube Music, Facebook, Spotify Web, and SoundCloud** with instant tab switching (`1/N`), tab focus/close controls, and Primary/Standby coordination across multiple browser profiles.
- **YouTube & YouTube Music AdBlock:** 3-layer ad blocking (strips player ad metadata, hides cosmetic banner/feed ads, and auto-mutes/fast-forwards any server-side ad fallback while restoring your exact volume and playback speed).
- **Live Shuffle, Repeat & Like Sync:** Real-time control on YouTube, YouTube Music, SoundCloud, and Spotify Web (including Free accounts).

### Installation (Chrome / Edge / Brave / Cốc Cốc)
1. Download and extract `Rustamic-Browser-Extension-*.zip` from Releases (or use the `browser-extension/` folder from this repository).
2. Open `chrome://extensions` (Chrome) or `edge://extensions` (Edge).
3. Enable **Developer mode** in the top-right corner.
4. Click **Load unpacked** and select the `browser-extension` folder.
5. In DynamicRust, open **⚙ Settings Studio → Island Behavior → Web Browsing Mode** and enable **`YT AdBlock`**.
6. Click the extension icon to verify **Connected** (plus active tab count / Primary or Standby status) and **YouTube AdBlock: ON**, then press `F5` on any already-open YouTube tab.

---

## 6. Config Paths & Quick Troubleshooting

### Configuration & Lyrics Cache Locations
- **Windows:** `%APPDATA%\DynamicRust\`
- **macOS:** `~/Library/Application Support/DynamicRust/`
- **Linux:** `~/.config/DynamicRust/`

### Quick Troubleshooting
- **Extension shows `Offline`:** Make sure `DynamicRust` is running, then click **Reconnect** inside the extension popup.
- **Enabled `YT AdBlock` but an already-open YouTube tab still shows ads:** Press **`F5`** once on that YouTube tab so the `document_start` script attaches to the fresh player instance.
- **Notifications not appearing in the Notifications view:** Check that **Notifications** is enabled in **Settings Studio → Island Behavior**, and verify Windows Notification access permissions are enabled.
- **VPN relay connected but Steam/Workshop shows blocked:** Click the **Steam status pill** inside the VPN panel to re-check or automatically rotate to a clean relay.
- **Reset everything to defaults:** Open **Settings Studio → Island Behavior → Reset** at the bottom.
