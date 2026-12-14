<p align="center">
  <a href="README.md">English</a> · <b>Tiếng Việt</b>
</p>

<p align="center">
  <img src="icons/icon.png" width="108" alt="DynamicRust">
</p>

<h1 align="center">DynamicRust</h1>

<p align="center">
  <b>Dynamic Island hiệu ứng Liquid Glass viết 100% bằng Rust thuần gốc cho Windows 10/11, macOS và Linux.</b><br>
  ~1.6 MB · ~11 MB RAM · 0.00% CPU khi nghỉ · 60Hz–360Hz+ · Mã nguồn mở GPL-3.0.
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
  <img src="docs/screenshots/dynamic-expansion.png" width="880" alt="Giao diện DynamicRust khi mở rộng">
</p>

> **Thông báo bản Fork cộng đồng (GPL-3.0):** Kho mã nguồn này là bản **fork / tùy biến cộng đồng không chính thức** phát triển từ **[Rustamic (Dynamic Rust)](https://github.com/AndrewQng/DynamicRust)** của tác giả gốc **AndrewNg (AndrewQng)** (Bản quyền © 2026 AndrewNg). Phát hành theo cùng giấy phép **GNU General Public License v3.0 (`GPL-3.0-only`)** — xem [LICENSE](LICENSE), [NOTICE](NOTICE) và [CHANGELOG.md](CHANGELOG.md). Đây không phải bản phát hành chính thức của Rustamic.

---

## Thanh Dynamic Island trên máy tính không cần ngốn 200 MB RAM hay đốt CPU.

Phần lớn widget desktop hiện nay đều đóng gói kèm Chromium hoặc WebView2, mở hàng loạt tiến trình nền, khựng khung hình trên màn hình tần số quét cao và liên tục dò hệ thống ngay cả khi không có nhạc đang phát.

**DynamicRust** được viết **100% bằng Rust thuần gốc** với vật lý lò xo Liquid Glass mượt độc lập tần số quét (`60Hz–360Hz+`), cơ chế ngủ nhân hệ điều hành theo sự kiện (`0.00%` CPU khi nghỉ) và tích hợp sâu trên cả **Windows, macOS và Linux** — gói gọn điều khiển nhạc, lời bài hát đồng bộ thời gian thực, cầu nối trình duyệt đa tab kèm chặn quảng cáo YouTube, hẹn giờ tập trung tùy biến, kệ thả tệp, giám sát đa GPU, trung tâm thông báo và VPN tích hợp chỉ trong một file thực thi ~1.6 MB.

---

## DynamicRust làm được gì?

### 1. Điều khiển Media, Lời bài hát đồng bộ & Cầu nối trình duyệt đa tab
- **Điều khiển nhạc đa nguồn:** Hỗ trợ **Spotify** (có nút Yêu thích OAuth PKCE), **YouTube / YouTube Music**, **Apple Music** (hỗ trợ Shuffle/Repeat qua Windows UIA), **SoundCloud** và **VLC** — tự nhuộm màu Liquid Glass theo ảnh bìa, thanh tua dạng sóng tương tác, hiệu ứng sóng nhạc WASAPI loopback theo thời gian thực, đổi loa/tai nghe trong 1 click và lăn chuột đổi nguồn phát (`1/N`).
- **Extension đa tab & Chặn quảng cáo YouTube ([`browser-extension/`](browser-extension/) v1.2.0):** Tiện ích Manifest V3 viết thuần Vanilla JS kết nối qua localhost (`127.0.0.1:27184`) giúp tách biệt media từng tab (**YouTube, YouTube Music, Facebook, Spotify Web, SoundCloud**), đồng bộ nhiều profile trình duyệt (Primary/Standby), điều khiển Shuffle/Repeat/Like, nhảy thẳng hoặc đóng tab đang phát, kèm **chặn quảng cáo YouTube 3 lớp** đồng bộ với **Chế độ lướt web**.
- **Lời bài hát đồng bộ chuẩn nhịp (Live Synced Lyrics):** Truy vấn Unison (`videoId`), **LRCLIB** và **NetEase Cloud Music**, tự căn chỉnh đoạn intro MV qua **SponsorBlock**, tự khớp tốc độ cho bản *Slowed / Sped Up / Nightcore*, bộ nhớ đệm RAM LRU 24 bài + cache đĩa bền vững, bù trễ riêng cho tai nghe dây/Bluetooth và từng bài hát, đồng thời tự lọc bỏ clip ngắn/mạng xã hội.

### 2. Công cụ tập trung, Giám sát đa GPU, Thông báo & VPN tích hợp
- **Hẹn giờ tập trung tùy chỉnh (`1 giây – 24 giờ`):** Có sẵn các mốc nhanh hoặc gõ trực tiếp bất kỳ thời lượng nào (`10`, `1.5`, `12:30`, `1:30:00`, `45s`, `1h30m`), nút tăng/giảm `−`/`+`, lăn chuột chỉnh trực tiếp, hiển thị `H:MM:SS` và tự lưu cấu hình.
- **Kệ tạm tệp (File Drop Shelf):** Kéo thả tệp vào Đảo để ghim tạm và kéo ngược ra thả sang ứng dụng khác qua OLE kéo-thả gốc.
- **Giám sát hiệu năng đa GPU (Multi-GPU):** Nhận diện toàn bộ GPU vật lý (iGPU + dGPU rời) qua DXGI + Windows PDH (`%` tải & dung lượng VRAM Dedicated/Shared) cùng thông số CPU và RAM trực tiếp.
- **Trung tâm Thông báo & Ẩn popup Windows gốc:** Lưu lịch sử 25 thông báo kèm chấm chưa đọc, bấm để mở thẳng app/tab nguồn, xóa từng mục hoặc **Xóa hết** đồng bộ trực tiếp với Windows Action Center, và chặn hiện trùng popup toast mặc định của Windows.
- **VPN tích hợp độc lập (Windows):** Không cần cài phần mềm VPN bên thứ ba — chạy trực tiếp qua giao thức SSTP/L2TP có sẵn của Windows (`rasdial`) với danh sách server VPNGate trực tiếp, chế độ `AUTO` tự kiểm tra khả năng truy cập **Steam Store & Workshop (DNS `1.1.1.1`)**, tự động đổi server dự phòng nếu bị chặn, hiện trạng thái Steam trực tiếp trên UI, chọn thủ công theo Quốc gia/IP và hiển thị IP công khai.
- **Neo vị trí thông minh & Gắn thanh Taskbar:** Kéo thả tự do có hít từ tính (*Magnetic Auto-Snap*, giữ `Shift` để tắt), tự ẩn sát mép trên màn hình, chế độ **Ghim mở rộng**, giữ **`Ctrl` + rê chuột** để bấm xuyên, và tự gắn vào `taskbar-left` kèm ẩn các widget trùng lặp khi đã khóa vị trí.

| Giao diện Liquid Glass mở rộng | Thanh thu gọn khi nghỉ (Ảnh bìa · EQ · Đồng hồ) |
| :---: | :---: |
| <img src="docs/screenshots/dynamic-expansion.png" alt="DynamicRust mở rộng"> | <img src="docs/screenshots/collapsed-dynamic.png" alt="DynamicRust thu gọn"> |

---

## Các trang chức năng & Settings Studio

Lăn con lăn chuột hoặc bấm vào dãy chấm dọc bên phải Đảo khi mở rộng để chuyển qua lại 6 trang, hoặc bấm **⚙** để mở **Settings Studio** hỗ trợ đầy đủ **Tiếng Việt / English / 中文**:

| Nhóm | Giao diện | Chức năng chính |
| :--- | :--- | :--- |
| **Đảo mở rộng** | **Media & Lyrics** | Điều khiển phát nhạc, thanh tua sóng, sân khấu lời bài hát 3 dòng, đổi thiết bị âm thanh & nguồn `1/N` |
| | **Hẹn giờ Tập trung** | Đồng hồ Pomodoro/đếm ngược tùy chỉnh `1s–24h` hỗ trợ gõ trực tiếp, nút `−`/`+` và lăn chuột |
| | **Kệ tạm tệp** | Ghim tạm tệp bằng kéo-thả và kéo sang Explorer, trình duyệt, Zalo, Discord... |
| | **Hiệu năng máy** | Theo dõi trực tiếp `%` CPU, RAM và toàn bộ GPU vật lý (iGPU + dGPU & VRAM) |
| | **Thông báo** | Lịch sử 25 thông báo gần nhất, chấm chưa đọc, bấm mở nguồn và đồng bộ xóa Windows Action Center |
| | **VPN tích hợp** | VPN Windows SSTP/L2TP độc lập, chế độ `AUTO` kiểm tra Steam/Workshop, chọn quốc gia & xem IP |
| **Settings Studio** | **Engine & Font** | Tần số quét (`Auto` / `30–500Hz`), chế độ RAM, VSync, khử răng cưa DirectWrite, chọn font & độ đậm |
| | **Liquid Glass** | 4 kiểu kính (`Liquid`, `Crystal`, `Frosted`, `Smoked`), độ mờ, ánh viền, ánh sáng ảnh bìa & 8 màu nhấn |
| | **Island Behavior** | Ngôn ngữ (`VI` / `EN` / `中文`), neo vị trí, tự ẩn mép trên, tỷ lệ (`85%–125%`), Lyrics, Chế độ lướt web + Chặn QC YT & Thông báo |

---

## Quyền riêng tư & Thiết kế Local-First

DynamicRust được thiết kế ưu tiên cục bộ, minh bạch và không thu thập dữ liệu người dùng ([PRIVACY.md](PRIVACY.md)):

- **Không telemetry & không tài khoản:** Không đăng nhập, không phân tích hành vi, không quảng cáo hay SDK báo lỗi gửi ra ngoài.
- **Font tích hợp cục bộ:** Hai bộ font `Inter` và `Plus Jakarta Sans` được nhúng trực tiếp vào file thực thi.
- **Tính năng mạng hoàn toàn tùy chọn:** Tra cứu Lời bài hát (LRCLIB / NetEase / SponsorBlock k-anonymity chỉ gửi 4 ký tự hex đầu của SHA-256) và làm mới danh sách server VPN có thể tắt bất cứ lúc nào để chạy 100% offline.
- **Cầu nối localhost bảo mật chặt:** Dịch vụ tại `127.0.0.1:27184` kiểm tra nghiêm ngặt `Host` chống DNS-rebinding, chỉ cho phép `Origin`/CORS từ extension và giới hạn kết nối đồng thời ([src/browser_bridge.rs](src/browser_bridge.rs)).
- **Chỉ lưu trữ trên máy:** Cấu hình và cache lời bài hát lưu cục bộ tại `%APPDATA%\DynamicRust\` (Windows), `~/Library/Application Support/DynamicRust/` (macOS) hoặc `~/.config/DynamicRust/` (Linux).

---

## Hiệu năng thuần gốc & Tiêu thụ tài nguyên siêu nhẹ

Biên dịch Rust release với `LTO + opt-level="s" + strip`, hoàn toàn không cần runtime trình duyệt — đo thực tế trên Windows 11 (x64, màn hình 240Hz):

| Chỉ số | Bản WebView2 / Chromium cũ | **DynamicRust (Native GPU)** | Mức tối ưu |
| :--- | :---: | :---: | :---: |
| **Kích thước file `.exe`** | `3.64 MB` *(+ Edge WebView2)* | **`~1.6 MB`** *(tất cả trong 1 file)* | **Nhỏ hơn ~2.3×** |
| **RAM thực tế (Working Set)** | `~58.3 MB` *(Host + WebView2)* | **`~11 – 14 MB`** *(1 tiến trình)* | **Ít RAM hơn ~76%** |
| **CPU khi phát nhạc (240Hz)** | `24.9%` | **`~0.22% – 0.56%`** | **Nhẹ CPU hơn ~44–100×** |
| **CPU khi nghỉ (Idle)** | `1–4%` | **`0.00%`** *(ngủ nhân không polling)* | **Không hao pin/CPU** |
| **Tiến trình trình duyệt nền** | `5–7 tiến trình` | **`0`** | **100% Native** |
| **Thời gian khởi động nguội** | `~600 ms` | **`< 20 ms`** | **Mở tức thì** |

| Gói phát hành | Hệ điều hành hỗ trợ | Định dạng | Ghi chú |
| :--- | :--- | :--- | :--- |
| **Windows** | Windows 10, 11 (x64) | `.exe` (Portable) · `.msix` · `Extension .zip` | File chạy độc lập **~1.6 MB** |
| **macOS** | macOS 13+ (Apple Silicon & Intel) | `.dmg` (`Universal aarch64 + x86_64`) | Tự động build qua GitHub Actions |
| **Linux** | Ubuntu & các distro x86_64 (Wayland / X11) | `.tar.gz` (Portable) | Tự động build qua GitHub Actions |

### Lưu ý cài đặt & Extension
*(Xem hướng dẫn chi tiết từng thao tác, phím tắt và xử lý sự cố tại [Hướng dẫn sử dụng Tiếng Việt](docs/USAGE.vi.md).)*
- **Windows:**
  - Chạy trực tiếp `DynamicRust-*-windows-x64.exe` (portable) hoặc cài gói `.msix`. Nếu Windows SmartScreen hiện cảnh báo trên bản cộng đồng chưa ký số, chọn **More info → Run anyway** (hoặc xem mã nguồn và tự build).
  - **Cài Extension trình duyệt (Chặn QC YouTube & Cầu nối đa tab):** Mở `chrome://extensions` (hoặc `edge://extensions`), bật **Chế độ dành cho nhà phát triển** (*Developer mode*), chọn **Tải tiện ích đã giải nén** (*Load unpacked*) và trỏ vào thư mục [`browser-extension/`](browser-extension/) (hoặc giải nén `Rustamic-Browser-Extension-*.zip`). Bật **`Chặn QC YT`** trong **Settings Studio → Island Behavior → Chế độ lướt web**.
- **macOS:**
  - Mở file `.dmg` và kéo `Rustamic.app` vào thư mục **Applications**. Nếu Gatekeeper chặn bản chưa Notarize, chạy lệnh `xattr -dr com.apple.quarantine /Applications/Rustamic.app`.
- **Linux:**
  - Giải nén file `.tar.gz` và chạy `./rustamic` (`chmod +x rustamic`).

---

## Kiến trúc & Công nghệ

DynamicRust dùng chung một lõi giao diện & trạng thái theo sự kiện ([src/ui.rs](src/ui.rs)) cho cả 3 backend thuần gốc, không phụ thuộc Electron hay WebView:

- **Backend Windows:** Rust thuần [`windows`](https://crates.io/crates/windows) (`0.58`) — Direct3D 11, Direct2D 1, DirectWrite, `Windows.UI.Composition` HostBackdrop blur, WIC, WinRT SMTC & `UserNotificationListener`, WASAPI CoreAudio, DXGI/PDH Multi-GPU, WinHTTP và RAS SSTP/L2TP gốc.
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
Windows: target/release/dynamic-rust.exe  (hoặc ./packaging/build-msix.ps1)
macOS:   ./packaging/build-macos-dmg.sh v1.7.2
Linux:   target/release/dynamic-rust
```

Khi đẩy tag `v*.*.*` lên GitHub, workflow [.github/workflows/release.yml](.github/workflows/release.yml) sẽ tự động build gói phát hành cho **Windows, macOS (Universal), Linux** và file nén Extension trình duyệt.

---

## Tài liệu, Ghi công & Giấy phép

- **Hướng dẫn sử dụng (Tiếng Việt):** [docs/USAGE.vi.md](docs/USAGE.vi.md)
- **Tài liệu Extension trình duyệt:** [browser-extension/README.md](browser-extension/README.md)
- **Lịch sử thay đổi (Changelog):** [CHANGELOG.md](CHANGELOG.md)
- **Chính sách quyền riêng tư:** [PRIVACY.md](PRIVACY.md)
- **Thông báo bản quyền gốc:** [NOTICE](NOTICE)
- **Ghi công cộng đồng:** Trân trọng cảm ơn tác giả gốc **AndrewNg (AndrewQng)** ([github.com/AndrewQng/DynamicRust](https://github.com/AndrewQng/DynamicRust)), **@Imaginalities** (tối ưu pipeline `swash` & hiệu năng đa nền tảng) và toàn bộ người đóng góp được liệt kê tại [CHANGELOG.md](CHANGELOG.md).
- **Giấy phép:** Mã nguồn gốc thuộc bản quyền © 2026 **AndrewNg (AndrewQng)**; phần chỉnh sửa của bản fork thuộc bản quyền © 2026 **Ke1Tran666**. Phát hành theo **GNU General Public License v3.0 (`GPL-3.0-only`)** — xem [LICENSE](LICENSE) và [NOTICE](NOTICE).
