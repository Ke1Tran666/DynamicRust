<p align="center">
  <a href="README.md">English</a> · <b>Tiếng Việt</b>
</p>

<p align="center">
  <img src="icons/icon.png" width="108" alt="OrbiBar">
</p>

<h1 align="center">OrbiBar</h1>

<p align="center">
  <b>Thanh HUD nổi hiệu ứng Liquid Glass viết 100% bằng Rust thuần gốc cho Windows 10/11, macOS và Linux.</b><br>
  ~1.6 MB · ~11 MB RAM · 0.00% CPU khi nghỉ · 60Hz–360Hz+ · Sẵn sàng MSIX Microsoft Store · Mã nguồn mở GPL-3.0.
</p>

<p align="center">
  <a href="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml"><img src="https://github.com/Ke1Tran666/DynamicRust/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><img src="https://img.shields.io/github/v/release/Ke1Tran666/DynamicRust?label=b%E1%BA%A3n%20m%E1%BB%9Bi%20nh%E1%BA%A5t&color=10b981" alt="Bản mới nhất"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-1e293b" alt="Windows | macOS | Linux">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-0ea5e9" alt="License GPL-3.0"></a>
</p>

<p align="center">
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Tải cho Windows</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Tải cho macOS</b></a>
  &nbsp;&nbsp;·&nbsp;&nbsp;
  <a href="https://github.com/Ke1Tran666/DynamicRust/releases/latest"><b>⬇ Tải cho Linux</b></a>
</p>

<p align="center">
  <img src="docs/screenshots/dynamic-expansion.png" width="880" alt="Giao diện OrbiBar khi mở rộng">
</p>

> **Thông báo bản Fork cộng đồng (GPL-3.0):** **OrbiBar** là bản **fork / phát triển mở rộng cộng đồng độc lập** dựa trên **[Rustamic (Dynamic Rust)](https://github.com/AndrewQng/DynamicRust)** của tác giả gốc **AndrewNg (AndrewQng)** (Bản quyền © 2026 AndrewNg). Phát hành theo cùng giấy phép **GNU General Public License v3.0 (`GPL-3.0-only`)** — xem [LICENSE](LICENSE), [NOTICE](NOTICE) và [CHANGELOG.md](CHANGELOG.md). Đây không phải bản phát hành chính thức của Rustamic.

---

## Thanh tiện ích nổi trên máy tính không cần ngốn 200 MB RAM hay đốt CPU.

Phần lớn widget desktop hiện nay đều đóng gói kèm Chromium hoặc WebView2, mở hàng loạt tiến trình nền, khựng khung hình trên màn hình tần số quét cao và liên tục dò hệ thống ngay cả khi không có nhạc đang phát.

**OrbiBar** được viết **100% bằng Rust thuần gốc** với vật lý lò xo Liquid Glass mượt độc lập tần số quét (`60Hz–360Hz+`), cơ chế ngủ nhân hệ điều hành theo sự kiện (`0.00%` CPU khi nghỉ) và tích hợp sâu trên cả **Windows, macOS và Linux** — gom trọn điều khiển nhạc, chuyển tab media trình duyệt thuần gốc không cần extension, lời bài hát căn khớp phụ đề YouTube, ẩn popup âm lượng/độ sáng Windows gốc, hẹn giờ tập trung tùy biến, kệ thả tệp, giám sát đa GPU, trung tâm thông báo và VPN tích hợp chỉ trong một file thực thi ~1.6 MB.

---

## OrbiBar làm được gì?

### 1. Điều khiển Media, Chuyển tab trình duyệt thuần gốc & Lời bài hát thế hệ mới
- **Điều khiển nhạc đa nguồn & Trộn âm lượng từng ứng dụng:** Hỗ trợ **Spotify** (OAuth 2.0 PKCE đa nền tảng), **YouTube / YouTube Music**, **Apple Music** (hỗ trợ Shuffle/Repeat qua Windows UIA), **SoundCloud** và **VLC** — tự nhuộm màu Liquid Glass theo ảnh bìa, thanh tua sóng tương tác, sóng nhạc WASAPI loopback, cửa sổ **Thiết bị đầu ra & Mixer âm lượng từng app** (Windows Core Audio & Linux PulseAudio/PipeWire), lăn chuột đổi nguồn (`1/N`) và **thanh mở nhanh nguồn nhạc khi nghỉ** (YouTube, YT Music, Spotify, SoundCloud, Zing MP3).
- **Chuyển tab Media trình duyệt thuần gốc (Không cần cài Extension):** Tự quét các cửa sổ trình duyệt Windows qua UI Automation để nhận diện cả tab đang phát tiếng lẫn tab media đang tạm dừng (**YouTube, YouTube Music, Spotify Web, SoundCloud, Apple Music**). Bấm hoặc lăn chuột trên nút **`1/N`** (biểu tượng tab xếp chồng) ngay cạnh tên ca sĩ để đổi tab tức thì, xem trước tên bài & ảnh bìa đã cache của tab đang dừng, và bấm **Phát** để nhảy sang tab đó và phát ngay (`K` trên YouTube, `Space` trên trang khác).
- **Extension tùy chọn OrbiBar Media Bridge ([`browser-extension/`](browser-extension/)):** Tiện ích Manifest V3 viết thuần Vanilla JS qua localhost (`127.0.0.1:27184`) giúp đồng bộ **Shuffle, Repeat, Like** theo thời gian thực trên trình phát web (kể cả Spotify Web miễn phí) và đẩy phụ đề YouTube để căn khớp lời bài hát. *(Công tắc Chặn QC YouTube trong app đang tạm tắt; **Chế độ lướt web** tập trung tự bỏ qua clip ngắn TikTok, Reels, Shorts.)*
- **Lời bài hát căn khớp phụ đề YouTube & Đồng bộ 1-Click:** Truy vấn **Unison**, **LRCLIB** và **NetEase Cloud Music**, tự đối chiếu mốc thời gian LRC với phụ đề YouTube (thủ công/ASR) theo đúng `video_id` kết hợp **SponsorBlock** và tự khớp tốc độ cho bản *Slowed / Sped Up / Nightcore*; hỗ trợ **bấm trực tiếp 1 dòng lời để đồng bộ ngay** kèm huy hiệu `~sync`, bộ nhớ đệm RAM LRU 24 bài + cache đĩa bền vững và tự lọc clip ngắn/mạng xã hội.

### 2. Thay thế OSD Windows gốc, Công cụ tập trung, Đa GPU & VPN tích hợp
- **Ẩn popup Âm lượng & Độ sáng mặc định của Windows:** Bắt phím âm lượng phần cứng qua low-level hook không nghẽn (`0%` CPU khi nghỉ) và ẩn chọn lọc popup OSD mặc định của Windows để **OrbiBar** hiển thị thanh Liquid Glass duy nhất.
- **Hẹn giờ tập trung tùy chỉnh (`1 giây – 24 giờ`):** Có sẵn các mốc nhanh hoặc gõ trực tiếp bất kỳ thời lượng nào (`10`, `1.5`, `12:30`, `1:30:00`, `45s`, `1h30m`), nút tăng/giảm `−`/`+`, lăn chuột chỉnh trực tiếp, hiển thị `H:MM:SS` và tự lưu cấu hình.
- **Kệ tạm tệp (File Drop Shelf):** Kéo thả tệp vào thanh để ghim tạm và kéo ngược ra thả sang ứng dụng khác qua OLE kéo-thả gốc.
- **Giám sát Multi-GPU, Nhiệt độ & Tốc độ mạng:** Hiển thị trực tiếp CPU, RAM, **tốc độ tải xuống/tải lên (`↓ / ↑`)**, **nhiệt độ GPU (`°C`)** và toàn bộ GPU vật lý (iGPU + dGPU) trên **Windows** (DXGI/PDH + `nvml.dll`), **Linux** (`nvidia-smi` + DRM sysfs + `/proc/net/dev`) và **macOS** (`ioreg IOAccelerator` + `netstat`), kèm nút mở nhanh Task Manager / System Monitor.
- **Trung tâm Thông báo & Ẩn popup Windows gốc:** Lưu lịch sử 25 thông báo kèm chấm chưa đọc, bấm để mở thẳng app/tab nguồn, xóa từng mục hoặc **Xóa hết** đồng bộ trực tiếp với Windows Action Center, và chặn hiện trùng popup toast mặc định của Windows.
- **VPN tích hợp đa nền tảng (Windows, Linux & macOS):** Danh sách server VPNGate trực tiếp, chế độ `AUTO` kiểm tra **Steam Store & Workshop (DNS `1.1.1.1`)**, tự đổi server dự phòng nếu bị chặn, hiện trạng thái Steam & IP công khai — chạy qua SSTP/L2TP (`rasdial`) trên Windows, `nmcli`/`openvpn` trên Linux và `scutil`/Homebrew `openvpn` trên macOS.
- **Tùy biến thứ tự trang, Gắn Taskbar & Chuẩn Microsoft Store:** Sắp xếp thứ tự hoặc ẩn/hiện từng trang mở rộng trong **OrbiBar Studio**, kéo thả tự hít (*Magnetic Auto-Snap*, giữ `Shift` để tắt), tự ẩn mép trên, **Ghim mở rộng**, **`Ctrl` + rê chuột** bấm xuyên, tự gắn `taskbar-left`, và tự động dùng **WinRT `StartupTask`** trên bản MSIX (vẫn hỗ trợ Registry `Run` cho bản portable `.exe`).

| Giao diện Liquid Glass mở rộng | Thanh thu gọn khi nghỉ (Ảnh bìa · EQ · Đồng hồ) |
| :---: | :---: |
| <img src="docs/screenshots/dynamic-expansion.png" alt="OrbiBar mở rộng"> | <img src="docs/screenshots/collapsed-dynamic.png" alt="OrbiBar thu gọn"> |

---

## Các trang chức năng & OrbiBar Studio

Lăn con lăn chuột hoặc bấm vào dãy chấm dọc bên phải thanh khi mở rộng để chuyển qua lại 6 trang, hoặc bấm **⚙** để mở **OrbiBar Studio** hỗ trợ đầy đủ **Tiếng Việt / English / 中文**:

| Nhóm | Giao diện | Chức năng chính |
| :--- | :--- | :--- |
| **Thanh mở rộng** | **Media & Lyrics** | Điều khiển phát nhạc, thanh tua sóng, sân khấu lời bài hát 3 dòng (bấm 1 click để khớp nhịp), đổi thiết bị âm thanh, đổi app (`1/N`) & đổi tab trình duyệt thuần gốc (`1/N`) |
| | **Hẹn giờ Tập trung** | Đồng hồ Pomodoro/đếm ngược tùy chỉnh `1s–24h` hỗ trợ gõ trực tiếp, nút `−`/`+` và lăn chuột |
| | **Kệ tạm tệp** | Ghim tạm tệp bằng kéo-thả và kéo sang Explorer, trình duyệt, Zalo, Discord... |
| | **Hiệu năng máy** | Theo dõi trực tiếp `%` CPU, RAM và toàn bộ GPU vật lý (iGPU + dGPU & VRAM) |
| | **Thông báo** | Lịch sử 25 thông báo gần nhất, chấm chưa đọc, bấm mở nguồn và đồng bộ xóa Windows Action Center |
| | **VPN tích hợp** | VPN Windows SSTP/L2TP độc lập, chế độ `AUTO` kiểm tra Steam/Workshop, chọn quốc gia & xem IP |
| **OrbiBar Studio** | **Engine & Font** | Tần số quét (`Auto` / `30–500Hz`), chế độ RAM, VSync, khử răng cưa DirectWrite, chọn font & độ đậm |
| | **Liquid Glass** | 4 kiểu kính (`Liquid`, `Crystal`, `Frosted`, `Smoked`), độ mờ, ánh viền, ánh sáng ảnh bìa & 8 màu nhấn |
| | **Island Behavior** | Ngôn ngữ (`VI` / `EN` / `中文`), neo vị trí, tự ẩn mép trên, tỷ lệ (`85%–125%`), Lyrics, Chế độ lướt web (bỏ clip ngắn), Ẩn OSD Âm lượng/Độ sáng & Thông báo |

---

## Quyền riêng tư & Thiết kế Local-First

OrbiBar được thiết kế ưu tiên cục bộ, minh bạch và không thu thập dữ liệu người dùng ([PRIVACY.md](PRIVACY.md)):

- **Không telemetry & không máy chủ trung gian:** Không đăng nhập, không phân tích hành vi, không quảng cáo hay SDK báo lỗi gửi ra ngoài.
- **Font tích hợp cục bộ:** Hai bộ font `Inter` và `Plus Jakarta Sans` được nhúng trực tiếp vào file thực thi.
- **Tính năng mạng hoàn toàn tùy chọn:** Tra cứu Lời bài hát (LRCLIB / Unison / NetEase / SponsorBlock k-anonymity chỉ gửi 4 ký tự hex đầu của SHA-256), liên kết Spotify OAuth 2.0 PKCE (`127.0.0.1:27183`) và làm mới danh sách server VPNGate đều hoàn toàn do bạn chủ động bật/tắt.
- **Cầu nối localhost bảo mật chặt:** Dịch vụ tại `127.0.0.1:27184` kiểm tra nghiêm ngặt `Host` chống DNS-rebinding, chỉ cho phép `Origin`/CORS từ extension và giới hạn kết nối đồng thời ([src/browser_bridge.rs](src/browser_bridge.rs)).
- **Chỉ lưu trữ trên máy:** Cấu hình và cache lưu cục bộ trên thiết bị (giữ tương thích đọc trực tiếp `%APPDATA%\DynamicRust\config.json` để người dùng nâng cấp không mất cài đặt).

---

## Hiệu năng thuần gốc & Tiêu thụ tài nguyên siêu nhẹ

Biên dịch Rust release với `LTO + opt-level="s" + strip`, hoàn toàn không cần runtime trình duyệt — đo thực tế trên Windows 11 (x64, màn hình 240Hz):

| Chỉ số | Bản WebView2 / Chromium cũ | **OrbiBar (Native GPU)** | Mức tối ưu |
| :--- | :---: | :---: | :---: |
| **Kích thước file `.exe`** | `3.64 MB` *(+ Edge WebView2)* | **`~1.6 MB`** *(tất cả trong 1 file)* | **Nhỏ hơn ~2.3×** |
| **RAM thực tế (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 14 MB`** *(1 tiến trình)* | **Ít RAM hơn ~76%** |
| **CPU khi phát nhạc (240Hz)** | `24.9%` | **`~0.22% – 0.56%`** | **Nhẹ CPU hơn ~44–100×** |
| **CPU khi nghỉ (Idle)** | `1–4%` | **`0.00%`** *(ngủ nhân không polling)* | **Không hao pin/CPU** |
| **Tiến trình trình duyệt nền** | `5–7 tiến trình` | **`0`** | **100% Native** |
| **Thời gian khởi động nguội** | `~600 ms` | **`< 20 ms`** | **Mở tức thì** |

| Gói phát hành | Hệ điều hành hỗ trợ | Định dạng | Ghi chú |
| :--- | :--- | :--- | :--- |
| **Windows** | Windows 10, 11 (x64) | `.exe` (Portable) · `.msix` (Chuẩn Store) · `Extension .zip` | File chạy độc lập **~1.6 MB** |
| **macOS** | macOS 13+ (Apple Silicon & Intel) | `.dmg` (`Universal aarch64 + x86_64`) | Tự động build qua GitHub Actions |
| **Linux** | Ubuntu & các distro x86_64 (Wayland / X11) | `.tar.gz` (Portable) | Tự động build qua GitHub Actions |

### Lưu ý cài đặt & Extension
*(Xem hướng dẫn chi tiết từng thao tác, phím tắt và xử lý sự cố tại [Hướng dẫn sử dụng Tiếng Việt](docs/USAGE.vi.md).)*
- **Windows:**
  - Chạy trực tiếp `OrbiBar-*-windows-x64.exe` (portable) hoặc cài gói `OrbiBar-*-x64.msix`. Nếu Windows SmartScreen hiện cảnh báo trên bản cộng đồng chưa ký số, chọn **More info → Run anyway** (hoặc xem mã nguồn và tự build).
  - **Extension trình duyệt tùy chọn (Shuffle/Repeat/Like web & Phụ đề YouTube):** Mở `chrome://extensions` (hoặc `edge://extensions`), bật **Chế độ dành cho nhà phát triển** (*Developer mode*), chọn **Tải tiện ích đã giải nén** (*Load unpacked*) và trỏ vào thư mục [`browser-extension/`](browser-extension/) (hoặc giải nén `OrbiBar-Browser-Extension-*.zip`).
- **macOS:**
  - Mở file `.dmg` và kéo `OrbiBar.app` vào thư mục **Applications**. Nếu Gatekeeper chặn bản chưa Notarize, chạy lệnh `xattr -dr com.apple.quarantine /Applications/OrbiBar.app`.
- **Linux:**
  - Giải nén file `.tar.gz` và chạy `./orbibar` (`chmod +x orbibar`).

---

## Kiến trúc & Công nghệ

OrbiBar dùng chung một lõi giao diện & trạng thái theo sự kiện ([src/ui.rs](src/ui.rs)) cho cả 3 backend thuần gốc, không phụ thuộc Electron hay WebView:

- **Backend Windows:** Rust thuần [`windows`](https://crates.io/crates/windows) (`0.58`) — Direct3D 11, Direct2D 1, DirectWrite, `Windows.UI.Composition` HostBackdrop blur, WIC, WinRT SMTC, `StartupTask` & `UserNotificationListener`, WASAPI CoreAudio, DXGI/PDH Multi-GPU, WinHTTP và RAS SSTP/L2TP gốc.
- **Backend macOS:** Rust thuần [`objc2`](https://crates.io/crates/objc2) (`AppKit`, `Foundation`, `CoreGraphics`, `QuartzCore`) + [`tiny-skia`](https://crates.io/crates/tiny-skia) + [`swash`](https://crates.io/crates/swash).
- **Backend Linux:** Rust thuần [`wayland-client`](https://crates.io/crates/wayland-client) (giao thức layer-shell `wlr`/`plasma`) + [`x11rb`](https://crates.io/crates/x11rb) + [`zbus`](https://crates.io/crates/zbus) (MPRIS2) + `tiny-skia` + `swash`.
- **Cầu nối trình duyệt:** Máy chủ HTTP long-poll viết thuần Rust không thêm crate ([src/browser_bridge.rs](src/browser_bridge.rs)) kết hợp tiện ích Manifest V3 Vanilla JS ([browser-extension/](browser-extension/)).

---

## Tự build từ mã nguồn

### Yêu cầu
- Bộ công cụ [Rust](https://rustup.rs/) (bản stable) & Cargo
- Hệ điều hành đích: **Windows 10/11 (x64)**, **macOS 13+ (Apple Silicon / Intel)** hoặc **Linux (x86_64 — Wayland / X11)**

### Phát triển & Kiểm thử
```bash
# Chạy unit test và kiểm tra Clippy nghiêm ngặt (giống CI)
cargo test
cargo clippy --all-targets -- -D warnings

# Chạy ở chế độ debug
cargo run
```

### Đóng gói Release
```bash
# Biên dịch bản release tối ưu kích thước & tốc độ
cargo build --release
```

```text
Windows: target/release/dynamic-rust.exe  (hoặc ./packaging/build-msix.ps1 -Version 2.1.0.0)
macOS:   ./packaging/build-macos-dmg.sh v2.1.0
Linux:   target/release/dynamic-rust
```

Khi đẩy tag `v*` lên GitHub, workflow [.github/workflows/release.yml](.github/workflows/release.yml) sẽ tự động build gói phát hành cho **Windows (`.exe` + `.msix`), macOS (Universal `.dmg`), Linux (`.tar.gz`)** và file nén **OrbiBar Media Bridge**.

---

## Tài liệu, Ghi công & Giấy phép

- **Hướng dẫn sử dụng (Tiếng Việt):** [docs/USAGE.vi.md](docs/USAGE.vi.md)
- **Tài liệu Extension trình duyệt:** [browser-extension/README.md](browser-extension/README.md)
- **Lịch sử thay đổi (Changelog):** [CHANGELOG.md](CHANGELOG.md)
- **Chính sách quyền riêng tư:** [PRIVACY.md](PRIVACY.md)
- **Thông báo bản quyền gốc:** [NOTICE](NOTICE)
- **Ghi công cộng đồng:** Trân trọng cảm ơn tác giả gốc **AndrewNg (AndrewQng)** ([github.com/AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)), **@Imaginalities** (tối ưu pipeline `swash` & hiệu năng đa nền tảng) và toàn bộ người đóng góp được liệt kê tại [CHANGELOG.md](CHANGELOG.md).
- **Giấy phép:** Mã nguồn gốc thuộc bản quyền © 2026 **AndrewNg (AndrewQng)**; phần chỉnh sửa của bản fork thuộc bản quyền © 2026 **Ke1Tran666**. Phát hành theo **GNU General Public License v3.0 (`GPL-3.0-only`)** — xem [LICENSE](LICENSE) và [NOTICE](NOTICE).
