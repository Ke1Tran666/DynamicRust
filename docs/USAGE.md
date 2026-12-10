# Hướng dẫn sử dụng DynamicRust (Rustamic Custom)

Tài liệu hướng dẫn chi tiết cách cài đặt, thao tác và tùy chỉnh tất cả tính năng trên **DynamicRust** (Windows 10/11, macOS & Linux).

> **Mục lục**
> 1. [Khởi chạy & Thao tác cơ bản](#1-khởi-chạy--thao-tác-cơ-bản)
> 2. [6 trang chức năng khi mở rộng](#2-6-trang-chức-năng-khi-mở-rộng)
> 3. [Các nút tiện ích góc phải trên](#3-các-nút-tiện-ích-góc-phải-trên)
> 4. [Cài đặt chi tiết trong Settings Studio](#4-cài-đặt-chi-tiết-trong-settings-studio)
> 5. [Cài Extension trình duyệt (YouTube AdBlock & Media Bridge)](#5-cài-extension-trình-duyệt-youtube-adblock--media-bridge)
> 6. [Vị trí lưu cấu hình & Khắc phục nhanh](#6-vị-trí-lưu-cấu-hình--khắc-phục-nhanh)

---

## 1. Khởi chạy & Thao tác cơ bản

### Mở ứng dụng
- **Windows**: Chạy trực tiếp `DynamicRust-*-windows-x64.exe` (bản portable, không cần cài đặt) hoặc cài gói `.msix`.
- **macOS**: Mở file `.dmg`, kéo `Rustamic.app` vào thư mục **Applications**. Lần đầu nếu macOS Gatekeeper cảnh báo, nhấn chuột phải → **Open** (hoặc chạy `xattr -dr com.apple.quarantine /Applications/Rustamic.app`).
- **Linux**: Giải nén file `.tar.gz` và chạy `./rustamic`.

### Bảng thao tác nhanh trên Đảo (Dynamic Island)

| Thao tác | Tác dụng |
| :--- | :--- |
| **Rê chuột vào Đảo** | Tự động bung rộng giao diện điều khiển |
| **Rời chuột ra ngoài viền** | Tự động thu gọn lại thành thanh pill |
| **Double-click** vào Đảo / bấm ảnh bìa | Nhảy thẳng tới ứng dụng hoặc tab trình duyệt đang phát nhạc |
| **Click chuột giữa (Middle-click)** | Phát / Tạm dừng nhạc nhanh |
| **Lăn chuột** khi thu gọn (hoặc trên thanh âm lượng) | Tăng / giảm âm lượng hệ thống |
| **Lăn chuột** khi đang bung rộng | Chuyển qua lại giữa 6 trang chức năng |
| **Kéo thả** vùng trống trên Đảo | Di chuyển tự do đến mọi vị trí hoặc kéo xuống thanh Taskbar (tự hít vào vị trí chuẩn; giữ **`Shift`** khi kéo để tắt hít) |
| **Giữ `Ctrl` + rê chuột** | Bấm xuyên qua Đảo xuống cửa sổ bên dưới (*Click-through*) |
| **Chuột phải icon khay hệ thống** | Ẩn/Hiện Đảo, mở **Settings Studio**, hoặc **Thoát (Quit)** |

---

## 2. 6 trang chức năng khi mở rộng

Khi Đảo đang bung rộng, **lăn con lăn chuột** hoặc bấm vào **6 chấm dọc** ở mép phải để chuyển trang:

### 🎵 1. Media (Trình phát nhạc & Lời bài hát)
- Tự động kết nối **Spotify**, **YouTube / YouTube Music**, **Apple Music**, **SoundCloud**, **VLC** và các trình phát hỗ trợ SMTC/MPRIS.
- Điều khiển **Phát/Dừng**, **Bài trước/sau**, kéo tua trực tiếp trên thanh tiến trình, **Trộn bài (Shuffle)**, **Lặp lại (Repeat)** và **Yêu thích (Like)**.
- **Đổi thiết bị âm thanh nhanh**: Bấm icon **loa / tai nghe** ở góc phải trên (chỉ hiển thị tại trang Media) để chuyển giữa Loa, Tai nghe, Màn hình, Bluetooth trong 1 click.
- **Chuyển nguồn phát (`1/2`)**: Khi có nhiều trình phát mở cùng lúc, bấm nút chuyển nguồn để đổi qua lại.
- **Lời bài hát đồng bộ (Live Synced Lyrics)**: Tự động tải và đồng bộ lời bài hát theo từng câu (có hỗ trợ căn chỉnh tự động intro MV YouTube qua SponsorBlock).

### ⏱️ 2. Hẹn giờ Tập trung (Focus Timer)
- Chọn nhanh các mốc gợi ý `5m` / `15m` / `25m` hoặc **tùy chỉnh thời gian tự do từ 1 giây đến 24 giờ**:
  - **Nút `−` / `+`**: Tăng/giảm nhanh mỗi lần 1 phút (hoặc từng 10 giây khi dưới 1 phút).
  - **Lăn chuột**: Rê chuột lên ô thời gian, đồng hồ lớn hoặc nút `−` / `+` rồi lăn chuột để chỉnh trực tiếp mà không chuyển trang.
  - **Gõ trực tiếp**: Bấm vào **ô thời gian góc phải trên** hoặc **đồng hồ đếm ngược lớn**, sau đó gõ bất kỳ định dạng nào rồi nhấn `Enter` (hoặc bấm thẳng **Bắt đầu** để lưu và chạy ngay; nhấn `Esc` để hủy):
    - Số phút: `10`, `45`, `90`, `1.5` (`01:30`), `0.5` (`00:30`)
    - Định dạng đồng hồ: `MM:SS` (`12:30`, `0:45`) hoặc `HH:MM:SS` (`1:30:00`)
    - Kèm đơn vị: `30s`, `45m`, `2h`, `1h30m`, `2m 30s`, `1h30`
- Thời gian bạn đặt sẽ **tự động lưu lại** cho các lần mở app sau.

### 📁 3. Kệ tạm tệp (File Shelf)
- Kéo thả tệp từ Explorer vào Đảo để ghim tạm.
- Bấm vào tên tệp để mở, kéo nút cầm bên phải để thả tệp sang ứng dụng khác (Chrome, Zalo, Messenger, Discord...), bấm `×` để gỡ từng tệp hoặc **`Xóa hết`** để dọn sạch kệ.

### 📊 4. Hiệu năng máy (Multi-GPU System Monitor)
- Hiển thị trực tiếp `%` sử dụng **CPU**, **RAM** và **toàn bộ GPU vật lý** trên máy (cả iGPU lẫn dGPU rời) kèm dung lượng VRAM đang dùng theo thời gian thực.

### 🔔 5. Thông báo (Notifications)
- Lưu lịch sử tối đa **25 thông báo gần nhất** (Zalo, Messenger, Facebook, Instagram, Threads, Discord, hệ thống Windows...) kèm dấu chấm báo chưa đọc.
- Cuộn danh sách bằng con lăn chuột khi có nhiều hơn 4 thông báo.
- Bấm vào thông báo để mở thẳng app/tab tương ứng; bấm `×` để xóa từng mục hoặc bấm **`Xóa hết`** để xóa toàn bộ (tự động đồng bộ xóa cả trong Windows Action Center).

### 🌐 6. VPN tích hợp (Standalone VPN — Windows)
- Chạy độc lập bằng giao thức SSTP/L2TP tích hợp sẵn trên Windows kết hợp danh sách server VPNGate trực tiếp — không cần cài ứng dụng VPN bên thứ ba.
- Chế độ **`AUTO`**: Tự động kiểm tra và kết nối tới server nhanh nhất có độ trễ thấp nhất (tự chuyển dự phòng nếu server bận).
- Có thể chọn thủ công theo **Quốc gia** hoặc **Server IP** cụ thể và xem IP công khai / quốc gia hiện tại trực tiếp trên panel.

---

## 3. Các nút tiện ích góc phải trên

- **📌 Ghim mở rộng (Pin)**: Giữ Đảo luôn mở rộng, không tự thu gọn khi rời chuột.
- **🔒 Khóa vị trí (Lock)**:
  - Cố định vị trí Đảo, tránh kéo nhầm.
  - Khi Đảo đang đặt trong **Taskbar Windows** và bật **Khóa**, app sẽ tự nhận diện các mục đã có trên Taskbar (Đồng hồ, Pin, Micro/Camera, CPU/RAM) và ẩn các mục trùng lặp trên Đảo. Mở khóa hoặc kéo ra khỏi Taskbar sẽ hiện lại đầy đủ ngay lập tức.
- **🔊 Thiết bị âm thanh**: Chuyển nhanh đầu ra âm thanh (chỉ hiện ở trang Media).
- **⚙ Settings Studio**: Mở cửa sổ cài đặt toàn diện.

---

## 4. Cài đặt chi tiết trong Settings Studio

Bấm **⚙** trong Đảo (hoặc chuột phải icon khay hệ thống → **Settings Studio**). Mọi ô thông số đều hỗ trợ **kéo thanh trượt** lẫn **bấm vào số để gõ chính xác**.

| Tab | Các thiết lập chính |
| :--- | :--- |
| **Engine & Font** | Tần số quét (`Auto` hoặc `30–500Hz`), tần số kiểm tra chuột, chế độ RAM (`Ultra-Low` / `Balanced` / `Perf`), tốc độ hoạt ảnh, VSync, giảm chuyển động, hiển thị FPS, chọn font (`Inter`, `Plus Jakarta Sans`, `Segoe UI Variable Text` hoặc gõ tên font bất kỳ), cỡ chữ, độ đậm và kiểu khử răng cưa |
| **Liquid Glass** | 4 chế độ kính (`Liquid`, `Crystal`, `Frosted`, `Smoked`), độ mờ kính, ánh viền (Specular), đổ bóng, ánh sáng theo ảnh bìa (Ambient Glow) và 8 màu nhấn (Accent) |
| **Island Behavior** | Ngôn ngữ (**Tiếng Việt / English / 中文**), vị trí neo & tự hít (*Magnetic Auto-Snap*), tự ẩn sát mép trên (*Auto-Hide Top Edge*), độ trễ mở/thu gọn, tỷ lệ phóng to/thu nhỏ (`85%–125%`), cấu hình **Live Lyrics**, **Chế độ lướt web + Chặn QC YT**, Đồng hồ, Pin, Thông số CPU/RAM, chấm riêng tư Camera/Mic, Thông báo & ẩn popup mặc định Windows, tự ẩn khi toàn màn hình, giữ `Ctrl` bấm xuyên, chế độ ẩn khỏi chụp màn hình/OBS (*Ghost Mode*), khởi động cùng Windows, khôi phục mặc định |

---

## 5. Cài Extension trình duyệt (YouTube AdBlock & Media Bridge)

Extension đi kèm **Rustamic Media Bridge** (`browser-extension/`) giúp:
- **Chặn quảng cáo trên YouTube (`www.youtube.com`) và YouTube Music (`music.youtube.com`)**: Loại bỏ dữ liệu quảng cáo trước khi phát, ẩn quảng cáo banner/feed/sidebar, tự tắt tiếng & tua bỏ qua ngay lập tức nếu có quảng cáo server-side lọt qua.
- **Đồng bộ & điều khiển nút Trộn bài (Shuffle), Lặp lại (Repeat / Loop), Yêu thích (Like)** theo thời gian thực cho YouTube, YouTube Music, SoundCloud và Spotify Web (kể cả tài khoản miễn phí).

### Cách cài đặt (Chrome / Edge / Brave / Cốc Cốc)
1. Tải và giải nén file `Rustamic-Browser-Extension-*.zip` từ trang Releases (hoặc dùng trực tiếp thư mục `browser-extension/` trong mã nguồn).
2. Mở `chrome://extensions` (Chrome) hoặc `edge://extensions` (Edge).
3. Bật công tắc **Chế độ dành cho nhà phát triển** (*Developer mode*) ở góc phải trên.
4. Bấm **Tải tiện ích đã giải nén** (*Load unpacked*) và chọn thư mục `browser-extension`.
5. Trong app DynamicRust, mở **⚙ Settings Studio → Island Behavior → Chế độ lướt web** và bật **`Chặn QC YT`**.
6. Bấm vào icon extension trên trình duyệt để xác nhận hiện **Connected** và **YouTube AdBlock: ON**, sau đó nhấn `F5` tải lại tab YouTube đang mở.

---

## 6. Vị trí lưu cấu hình & Khắc phục nhanh

### Vị trí file cấu hình & cache lời bài hát
- **Windows**: `%APPDATA%\DynamicRust\`
- **macOS**: `~/Library/Application Support/DynamicRust/`
- **Linux**: `~/.config/DynamicRust/`

### Khắc phục nhanh
- **Extension hiện `Offline`**: Đảm bảo app `DynamicRust` đang chạy, sau đó bấm nút **Reconnect** trong popup của extension.
- **Đã bật `Chặn QC YT` nhưng tab YouTube mở từ trước vẫn hiện quảng cáo**: Nhấn **`F5`** tải lại tab YouTube đó một lần để script `document_start` áp dụng cho player mới.
- **Không thấy thông báo Windows hiện trong mục Thông báo**: Kiểm tra trong **Settings Studio → Island Behavior** đã bật **Thông báo** chưa; trên Windows Settings đảm bảo quyền truy cập thông báo đang được bật.
- **Muốn đưa mọi thiết lập về ban đầu**: Mở **Settings Studio → Island Behavior → Reset** ở cuối danh sách.
