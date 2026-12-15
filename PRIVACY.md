# Privacy Policy: OrbiBar

_Last updated: December 15, 2026_

OrbiBar ("the app", an open-source GPL-3.0 community fork of DynamicRust / Rustamic) is a native desktop utility that displays a Liquid Glass floating HUD bar with media controls, optional live synced lyrics, focus timer, file drop shelf, system performance monitor, notifications, and optional built-in Windows VPN controls.

## Data collection
**The app does not collect, store, sell, or share any personal data.**

- No developer-hosted backend, account registration, or user profiling.
- No analytics, telemetry, advertising, or crash-reporting SDKs.
- No cookies, device identifiers, or tracking headers.

## Optional online features
All network requests are strictly tied to optional features that you can leave off or disable at any time:

### 1. Live Synced Lyrics (Optional)
When **Live Synced Lyrics** is enabled (you can turn it off at any time in **OrbiBar Studio** for offline operation), the app sends read-only HTTPS requests to public lyrics providers (**LRCLIB**, **Unison**, and **NetEase Cloud Music** fallback) containing **only** the currently playing track's title, artist, album name, duration, or YouTube video ID so it can display time-synced lyrics. For YouTube / YouTube Music videos, the app may also perform a privacy-preserving k-anonymity lookup against [SponsorBlock](https://sponsor.ajay.app) sending **only** the first 4 hex characters of the SHA-256 hash of the video ID so non-music intros stay in sync. Cached lyric files are stored only locally inside the app's own cache folder.

### 2. Spotify Account Linking (Optional)
If you choose to link your Spotify account to use the Like/Favorite button, OrbiBar uses Spotify's official **OAuth 2.0 PKCE** flow and temporarily listens on a local-only loopback address (`http://127.0.0.1:27183/callback`) to receive the authorization code. Access and refresh tokens are stored locally in your user data folder and are sent **only** to Spotify's official API endpoints (`accounts.spotify.com` and `api.spotify.com`). You can disconnect at any time to remove the stored tokens.

### 3. Built-in Windows VPN (Optional)
If you choose to use the built-in VPN page on Windows, OrbiBar fetches the public relay server directory from [VPNGate](https://www.vpngate.net) and configures standard Windows SSTP/L2TP VPN connections through Windows' built-in networking subsystem (`Add-VpnConnection` / `rasdial`), plus optional public IP / connectivity checks when requested. OrbiBar does not operate VPN servers and does not log or inspect your network traffic.

### 4. Companion Browser Extension (Localhost Only)
If you install the optional **OrbiBar Media Bridge** browser extension, it communicates **strictly over local loopback** (`http://127.0.0.1:27184`) on your own computer to sync media tab state (title, playback status, shuffle/repeat/like) with OrbiBar. No browser history or tab data ever leaves your device.

## Information processed locally
To provide its features, the app reads the following on your device only. None of it ever leaves your computer:

| Information | Purpose |
|---|---|
| Currently playing media (title, artist, album art, playback position) via Windows Media Session (SMTC) | Show the "Now Playing" view and control playback |
| System volume level, mute state, and active audio output device names (CoreAudio / WASAPI) | Volume HUD, audio visualizer, and 1-click speaker/headphone switching |
| Windows Toast notifications & unread social browser tab titles | Show temporary notification banners and in-memory notification history (never saved to disk or transmitted) |
| Camera & Microphone active status flags (`CapabilityAccessManager` / WASAPI capture state) | Show optional privacy indicator dots (the app **never** accesses camera video or microphone audio) |
| Foreground window bounds (same monitor) | Optional Fullscreen Auto-Hide during fullscreen games & videos |
| CPU / RAM / GPU usage, VRAM, battery status, display refresh rate | Optional live telemetry shown inside the bar |
| Dragged file paths (File Drop Shelf) | Temporarily hold file references in memory for drag-and-drop between local apps |

This information is held in memory only while the app runs and is discarded when it closes.

## Local settings
Your preferences (theme, size, font, etc.) are saved in a local `config.json` file inside the app's own data folder. You can delete it at any time by uninstalling the app or using **Reset All Settings**.

## Children
The app does not knowingly collect any information from anyone, including children under 13.

## Changes
If this policy changes, the updated version will be published at this same address.

## Contact
Questions or privacy requests: open an issue at https://github.com/Ke1Tran666/DynamicRust/issues
