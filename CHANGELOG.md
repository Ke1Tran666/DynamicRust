# Changelog

All notable changes in this custom fork of **DynamicRust** (based on upstream **[Rustamic / AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust) `v1.7.2`**) are documented in this file.

> For upstream history prior to `v1.7.2`, see [AndrewQng/DynamicRust CHANGELOG.md](https://github.com/AndrewQng/DynamicRust/blob/main/CHANGELOG.md).

## [v2.1.0] - 2026-12-31

### Added
- **Per-App Volume Mixer (`src/audio.rs`, `src/linux/audio.rs`, `src/macos/audio.rs`, `src/ui.rs`, `src/win_app.rs`, `src/linux/app.rs`, `src/macos/app.rs`, `src/i18n.rs`)**:
  - Upgraded the audio popup inside the expanded Media panel with **Output** and **App Mixer** tabs for per-application volume sliders and mute toggles.
  - Native Windows Core Audio session mixing (`IAudioSessionManager2` / `ISimpleAudioVolume`) with friendly app names, and native Linux PulseAudio/PipeWire per-app sink-input mixing via `pactl`.
- **Customizable Expanded Pages — Reorder & Toggle Visibility (`src/config.rs`, `src/ui.rs`, `src/i18n.rs`)**:
  - Added `expanded_panels_order` and `disabled_expanded_panels` controls in **OrbiBar Studio → Island Behavior** (`EN` / `VI` / `中文`) to reorder (`▲` / `▼`) or hide/show individual expanded views while always keeping at least one active page.
- **Upgraded System Monitor: Network Speed, GPU Temperature & 1-Click Task Manager (`src/system.rs`, `src/linux/system.rs`, `src/macos/system.rs`, `src/ui.rs`, `src/win_app.rs`, `src/linux/app.rs`, `src/macos/app.rs`)**:
  - Added live **Network Download / Upload (`↓` / `↑`)** throughput readouts and logarithmic bars across Windows (PDH), Linux (`/proc/net/dev`), and macOS (`netstat -ibn`).
  - Added live **GPU Temperature (`°C`)** with thermal highlight (`≥ 82°C`) via zero-subprocess `nvml.dll` on Windows, `nvidia-smi` + DRM sysfs on Linux, and `ioreg IOAccelerator` on macOS, plus full **Multi-GPU telemetry** on Linux & macOS.
  - Added a 1-click **Open System Monitor** button launching Task Manager (Windows), desktop system monitor (Linux), or Activity Monitor (macOS).
- **Idle Media Quick Launcher (`src/ui.rs`)**:
  - Clicking the Media badge while idle toggles a quick-launch strip for **YouTube, YT Music, Spotify, SoundCloud, and Zing MP3**.
- **Cross-Platform Built-In VPN, Clipboard & Spotify OAuth on Linux & macOS (`src/vpn.rs`, `src/linux/app.rs`, `src/macos/app.rs`, `src/ui.rs`, `src/i18n.rs`)**:
  - Implemented Unix built-in VPN support (`nmcli`/`openvpn` on Linux, `scutil`/Homebrew `openvpn` on macOS) with live VPNGate feeds, `AUTO` & manual connect, Steam Store/Workshop reachability checks, and built-in Base64 `.ovpn` decoding.
  - Wired native clipboard copy/paste (`wl-copy`/`xclip`/`xsel` on Linux; `pbcopy`/`pbpaste` on macOS), Spotify OAuth PKCE login/disconnect on Linux & macOS, and cleanly gated Windows-only native OSD flyout toggles.

---

## [v2.0.1] - 2026-12-18

### Added
- **Native Multi-Tab Browser Media Switcher (`src/notifications.rs`, `src/media.rs`, `src/ui.rs`, `src/linux/media.rs`, `src/macos/media.rs`)**:
  - Scans all open windows of the active Windows browser via UI Automation (`scan_playing_browser_tabs`, `is_uia_tab_playing_audio`, `is_known_media_tab_title`) to detect active media tabs — both audio-playing tabs (including Chrome/Edge speaker `"Mute tab"` / `"Tắt tiếng thẻ"` button detection across EN/VI/ZH) and paused tabs on **YouTube, YouTube Music, Spotify Web, SoundCloud, and Apple Music** — with zero browser extension required.
  - Added a dedicated **Browser Media Tab Switcher pill (`1/N` with stacked-tab icon)** beside the track artist in the expanded Media view (`WidgetAction::MediaTabSwitch`, `MediaCommand::SwitchBrowserTab`, `playing_tab_index` / `playing_tab_count`), supporting both **click** and **mouse-wheel scrolling** to cycle tabs directly.
  - Added in-memory SMTC track metadata & album-art caching per browser tab (`browser_track_cache` + `pending_tab_override`) so switching to a paused tab previews its real track info and artwork immediately; pressing **Play** focuses that tab and triggers playback (`K` on YouTube / YouTube Music, `Space` elsewhere via `play_browser_tab_hint`) to sync Windows SMTC seamlessly.

### Changed
- **Streamlined Native SMTC Media Engine (`src/media.rs`)**:
  - Simplified browser media session tracking back to the native Windows SMTC pipeline paired with UIA browser tab scanning (removing redundant extension multi-tab isolation & WinHTTP artwork polling from `media.rs` while retaining `browser_bridge` for live Shuffle/Repeat/Like commands and YouTube captions alignment).
- **Web Browsing Mode Simplified & YouTube AdBlock Temporarily Disabled (`src/config.rs`, `src/i18n.rs`, `src/ui.rs`, `src/win_app.rs`, `src/linux/app.rs`, `src/macos/app.rs`)**:
  - Temporarily disabled the in-app **YouTube AdBlock** toggle (`block_youtube_ads` defaults to `false`, `youtube_adblock_active()` returns `false`, removed the Studio `YT AdBlock` pill and strings across EN / VI / 中文).
  - Focused **Web Browsing Mode** strictly on auto-ignoring short social feed clips (TikTok, Reels, Shorts).

---

## [v2.0.0.0] - 2026-12-15

### Added
- **OrbiBar Brand Identity & Liquid Glass Icon Set (`icons/`, `browser-extension/icons/`)**:
  - Rebranded display name, window titles, tray tooltips, Studio UI (`EN` / `VI` / `中文`), browser extension (`OrbiBar Media Bridge`), and release packages across Windows, macOS, and Linux to **OrbiBar**.
  - Replaced legacy icons with a new transparent `1024×1024` Liquid Glass squircle icon (`icons/icon.png`), multi-resolution Windows `icons/icon.ico` (`16–256px`), and matching browser extension icons (`16/32/48/128px`).
- **Microsoft Store-Ready MSIX Packaging & WinRT `StartupTask` (`src/system.rs`, `packaging/msix/AppxManifest.xml`, `packaging/build-msix.ps1`, `.github/workflows/release.yml`)**:
  - Added MSIX runtime detection (`is_msix_packaged`) and WinRT `StartupTask` integration (`TaskId="OrbiBarStartup"`) on a dedicated MTA thread so Store-packaged builds manage login startup without touching `HKCU\...\Run`, while portable `.exe` builds retain Registry startup with automatic legacy `Rustamic` cleanup.
  - Updated `AppxManifest.xml`, `build-msix.ps1` (with `-Publisher` override support), `build-macos-dmg.sh`, and GitHub Actions release artifacts to `OrbiBar`.
- **Complete Privacy Policy & Bilingual README Refresh (`PRIVACY.md`, `README.md`, `README.vi.md`)**:
  - Expanded `PRIVACY.md` to transparently cover Live Synced Lyrics, Spotify OAuth 2.0 PKCE, built-in Windows VPN (VPNGate), localhost Browser Bridge (`127.0.0.1:27184`), and local-only processing.
  - Rewrote `README.md` and `README.vi.md` for **OrbiBar v2.0.0.0** while preserving full GPL-3.0 upstream attribution (`LICENSE`, `NOTICE`).

---

## [v1.7.3.1] - 2026-12-15

### Added
- **YouTube Caption Cross-Alignment & Next-Gen Lyrics Sync (`src/lyrics.rs`, `src/browser_bridge.rs`, `browser-extension/yt-adblock-main.js`, `browser-extension/content.js`, `browser-extension/service-worker.js`)**:
  - Companion extension extracts authoritative YouTube player metadata and caption tracks from the `MAIN` world, automatically picks the best language track (with Vietnamese, Korean, Japanese, and Chinese title-language hints + noise-cue filtering), and streams cues to `POST /captions` on `127.0.0.1:27184` (up to 500 cues, 24-video cache, live listeners).
  - Cross-aligns studio LRC timelines against manual or auto-generated (ASR) YouTube captions for the exact playing `video_id` (`align_lyrics_with_captions`) to automatically correct MV intros/cuts, mid-song skits (piecewise alignment), and subtle tempo drift — and falls back to verified manual captions (`manual_captions_to_lyrics`) when studio LRC is unavailable.
  - Added `SyncConfidence` (`Exact`, `Aligned`, `Uncertain`) and video-ID timeline binding (`TrackLyrics.video_id`) to prevent cross-video lyric bleed on fast tab/video switches; bumped `DISK_CACHE_VERSION` to `13` and expanded YouTube/Vietnamese title & artist normalization (`clean_track_query`, `split_youtube_title_pair`).
- **1-Click Lyric Line Sync & `~sync` Confidence Badge (`src/ui.rs`)**:
  - Clicking any previous or upcoming lyric line on the expanded Lyrics stage (`WidgetAction::SyncToLyricLine`) solves and saves the exact per-song offset (`±60.0s`, up to 200 saved tracks) to lock lyrics immediately to the live playback clock.
  - Displays a subtle `~sync` amber indicator when `SyncConfidence::Uncertain` is detected.
- **Native Windows Volume & Brightness Flyout Suppression (`src/audio.rs`, `src/notifications.rs`, `src/win_app.rs`, `src/config.rs`, `src/i18n.rs`, `src/ui.rs`)**:
  - Added **Hide Windows Volume Flyout** (`hide_native_volume_flyout`, default `true`) and **Hide Windows Brightness Flyout** (`hide_native_brightness_flyout`, default `true`) toggles in **Settings Studio → Island Behavior** (EN / VI / 中文).
  - Intercepts hardware `VK_VOLUME_UP` / `VK_VOLUME_DOWN` / `VK_VOLUME_MUTE` keys via a non-blocking `WH_KEYBOARD_LL` hook dispatched to a `0%`-idle-CPU Core Audio worker (`start_volume_key_worker`, coalescing key bursts at Windows' native `±2%` step) so Windows `explorer.exe` never spawns duplicate Volume OSD flyouts while DynamicRust displays its Volume HUD.
  - Added selective hardware OSD window suppression (`XamlExplorerHostIslandWindow` / `Xaml_WindowedPopupClass` / `NativeHWNDHost`) gated by monotonic Volume & Brightness event timestamps (via `RegisterPowerSettingNotification`) so taskbar menus and unrelated popups stay untouched.

### Changed
- **YouTube Ad Playback Metadata Guard (`browser-extension/content.js`, `src/media.rs`)**:
  - Added `isYouTubeAdShowing()` player-state detection and per-`video_id` last-good metric caching so active YouTube ad overlays never overwrite track metadata or duration.
- **Donation QR Assets (`docs/screenshots/donates/`)**:
  - Replaced legacy `docs/donate-vietqr.jpg` with separate Bank (`donate-bank.jpg`) and MoMo (`donate-momo.jpg`) QR assets.

---

## [v1.7.3] - 2026-12-14

### Added
- **Multi-Tab Browser Media Bridge v1.2.0 (`browser-extension/`, `src/browser_bridge.rs`, `src/media.rs`, `src/ui.rs`, `src/win_app.rs`, `src/linux/app.rs`, `src/macos/app.rs`)**:
  - Upgraded companion extension to `v1.2.0` with per-tab media isolation across **YouTube, YouTube Music, Facebook, Spotify Web, and SoundCloud**.
  - Added multi-profile browser coordination (**Primary / Standby** status & live tab count in the extension popup) and unified bridge + SMTC source priority & switching (`1/N`).
  - Added mouse-wheel switching over the `1/N` media switcher, background artwork pre-fetching for instant `0ms` tab switching, and direct **Focus Tab** / **Close Media Tab** actions from the Island.
- **VPN Steam Store & Workshop Verification (`src/vpn.rs`, `src/ui.rs`, `src/win_app.rs`, `src/i18n.rs`)**:
  - Upgraded `AUTO` VPN connect to verify **Steam Store & Workshop** reachability (with `1.1.1.1` DNS routing) and automatically drop & fail over to the next clean relay when a server is blocked.
  - Added a live **Steam Status Pill** (`Steam OK`, `Steam...`, `Workshop ✕`, `Steam ✕`) inside the VPN panel with 1-click re-verify or auto-switch.
- **Expanded Native Windows Toast Interception (`src/notifications.rs`, `src/win_app.rs`)**:
  - Extended WinEvent hooks (`EVENT_OBJECT_CREATE`, `SHOW`, `LOCATIONCHANGE`, `NAMECHANGE`, `UNCLOAKED`) and improved browser title / suffix parsing for reliable notification capture and native popup suppression.
- **Lyrics Social Filtering & 24-Track RAM LRU Cache (`src/lyrics.rs`)**:
  - Automatically skips non-music social clips (Facebook, TikTok, `#shorts`) and expanded the hot in-memory true LRU cache from 12 to 24 tracks for instant tab switching.
- **Bilingual Documentation (`README.md`, `README.vi.md`, `docs/USAGE.md`, `docs/USAGE.vi.md`)**:
  - Rewrote `README.md` and added Vietnamese `README.vi.md`, plus paired English (`docs/USAGE.md`) and Vietnamese (`docs/USAGE.vi.md`) usage guides with cross-links and updated PNG previews (`docs/screenshots/`).

### Fixed
- **Build, Clippy & `.gitignore` Hygiene (`src/notifications.rs`, `src/media.rs`, `src/vpn.rs`, `.gitignore`)**:
  - Fixed variable declaration typo in `strip_browser_suffix`, resolved Clippy warnings (`large_enum_variant`, `too_many_arguments`, `explicit_counter_loop`), and scoped `.gitignore` to `/screenshots/` so `docs/screenshots/` assets stay tracked.

---

## [v1.7.2-custom.2] - 2026-12-10

### Added
- **Web Browsing Mode YouTube AdBlock (`src/config.rs`, `src/browser_bridge.rs`, `src/ui.rs`, `src/media.rs`, `browser-extension/` v1.1.0)**:
  - Added `block_youtube_ads` (`YT AdBlock` / `Chặn QC YT` pill in **Settings Studio → Web Browsing Mode**) synced live over `127.0.0.1:27184` (`/status` and `/poll`) to the companion Manifest V3 extension.
  - Added 3-layer ad blocking on `www.youtube.com` and `music.youtube.com`: `MAIN`-world `yt-adblock-main.js` stripping `adPlacements` / `playerAds` / `adSlots` from `ytInitialPlayerResponse` and `/youtubei/v1/player`, cosmetic CSS hiding of banner/feed/companion ads, and an instant mute + fast-forward + auto-skip fallback with original mute/speed restoration and blocked-ad counter in the extension popup.
  - Filtered ad session titles (`Advertisement`, `Quảng cáo`, `Sponsored`) inside `media.rs` when Web Browsing Mode is active.
- **Customizable Focus Timer (`src/ui.rs`, `src/config.rs`, `src/win_app.rs`)**:
  - Replaced fixed presets-only timer with free custom duration editing (`1s – 24h`) via clickable duration pill or large countdown clock (supporting minutes, decimals, `MM:SS`, `HH:MM:SS`, and `h`/`m`/`s` units), centered vector `−` / `+` circular steppers, mouse-wheel adjustment over timer controls, `H:MM:SS` clock formatting, and config persistence (`focus_duration_secs`).
  - Strengthened Windows overlay focus acquisition (`AllowSetForegroundWindow` + `SetFocus`) and paused auto-collapse while editing text inputs.
- **Release Notes Automation & Usage Guide (`.github/workflows/release.yml`, `docs/USAGE.md`)**:
  - Updated GitHub Release workflow to populate release notes directly from the top section of `CHANGELOG.md` and added initial usage documentation.

### Fixed
- **Notifications Panel "Clear All" & Action Center Sync (`src/ui.rs`, `src/notifications.rs`, `src/win_app.rs`, `src/linux/`, `src/macos/`)**:
  - Clipped scrolled notification row hitboxes (`RectF::intersect`) strictly to the list viewport and registered `NotifClearAll` after the list so scrolled rows can never intercept clicks on **Clear All** (`Xóa hết`); clamped header width against `pin_rect` and added a subtle scroll thumb indicator.
  - Synced **Clear All** and single-item removal with `NotificationController` pending queues and Windows Action Center (`UserNotificationListener::ClearNotifications` / `RemoveNotification`).
- **Cross-Platform CI Clippy (`src/vpn.rs`, `src/ui.rs`)**:
  - Scoped `use std::sync::mpsc` to Windows `mod platform` in `src/vpn.rs` and added non-Windows `allow(dead_code)` on Windows-only `UiEffect` payloads so `cargo clippy --all-targets -- -D warnings` passes cleanly on Windows, Linux, and macOS.

---

## [v1.7.2-custom.1] - 2026-12-09

*Initial custom fork release based on [AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust) `v1.7.2` under `GPL-3.0-only` (see [NOTICE](NOTICE)).*

### Added
- **Multi-GPU System Monitor (`src/system.rs`, `src/ui.rs`)**:
  - Enumerates all physical hardware GPUs via DXGI (`IDXGIFactory1::EnumAdapters1`, filtering software adapters) and samples live Task Manager-equivalent GPU utilization (`%`) and Dedicated/Shared VRAM (`GB`) via `pdh.dll` (`\GPU Engine(*)\Utilization Percentage` & `\GPU Adapter Memory(*)\Dedicated/Shared Usage`), dynamically expanding the System Monitor card for all detected GPUs.
- **Notifications History Panel & Native Windows Toast Suppression (`src/notifications.rs`, `src/win_app.rs`, `src/ui.rs`, `src/config.rs`)**:
  - Suppresses duplicate Windows native toast popups via fast-path `UserNotificationListener::RemoveNotification` and a surgical `EVENT_OBJECT_SHOW` toast `CoreWindow` guard (including UIA fallback capture for unpacked `.exe` builds), controlled by the **Hide Windows Native Popups** (`hide_native_notifications`, default `true`) toggle in Studio.
  - Added the **Notifications** expanded page (`ExpandedPanel::Notifications`) storing up to 25 recent notifications (with unread indicator dot, timestamps, scrolling, click-to-open source app, per-item dismiss, and Clear All).
- **Taskbar-Left Auto-Dock & Live Taskbar Widget Deduplication (`src/win_app.rs`, `src/notifications.rs`, `src/ui.rs`)**:
  - Dragging the Island into the Windows taskbar at any horizontal position anchors it cleanly to `taskbar-left`.
  - When both docked in the taskbar **and** locked (`lock_position`), inspects the monitor's taskbar (Registry/Win32 + async UIA) and automatically hides duplicated idle widgets (Clock, Battery, Mic/Camera privacy dots, third-party CPU/RAM tray monitor); unlocking or dragging out of the taskbar restores all widgets immediately.
- **Standalone Built-In VPN Panel (`src/vpn.rs`, `src/ui.rs`, `src/win_app.rs`)**:
  - Added a standalone **VPN** expanded page (`ExpandedPanel::Vpn`) running 100% natively on Windows SSTP/L2TP (`Add-VpnConnection` + `rasdial.exe`) with live VPNGate server feeds — no external VPN client required.
  - Includes `AUTO` fastest-route mode (concurrent WinHTTP/Schannel SSTP TLS trust probing + automatic failover), Country & specific Server IP selection with ping/speed stats, and live public IP/country readout.

### Changed
- **Context-Aware Audio Output Button (`src/ui.rs`)**: Shows the headphone/speaker audio output button exclusively on `ExpandedPanel::Media` and hides it on other expanded pages (shifting Pin & Lock cleanly alongside Settings).

### Fixed
- **System Monitor Card Spacing (`src/ui.rs`)**: Removed the hard `.max(96.0)` inner panel clamp in `ExpandedPanel::Perf` and vertically centered scaled metric rows so outer bottom margin and inner top/bottom padding stay uniform across all scales (`0.85x–1.25x`).
- **Cross-Platform Clippy Warnings (`src/linux/`, `src/macos/`, `src/ui.rs`)**: Resolved CI Clippy warnings across Windows, Linux, and macOS builds.

---

## [v1.7.2] - 2026-12-09 (Upstream Base)

- Base upstream snapshot downloaded from **[AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)** (`v1.7.2`, commit `b6b669a`), including the pure-Rust Liquid Glass Dynamic Island engine (`60Hz–360Hz+`), Live Synced Lyrics (Unison / LRCLIB / NetEase / SponsorBlock), Spotify OAuth PKCE Like, Apple Music UIA controls, Browser Bridge v1.0, Focus Timer, File Drop Shelf, System Monitor, and cross-platform Windows / macOS / Linux support.
