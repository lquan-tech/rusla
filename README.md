# Rusla

Ứng dụng Zalo cho Windows viết bằng Rust, phát triển từ [ctdoteam1110/ctdozlite](https://github.com/ctdoteam1110/ctdozlite). Rusla có giao diện sáng/tối lấy cảm hứng từ Discord, thư mục trò chuyện riêng cho từng tài khoản và kênh cập nhật riêng.

[![Release](https://img.shields.io/github/v/release/lquan-tech/rusla?label=Rusla)](https://github.com/lquan-tech/rusla/releases)
[![Windows x64](https://img.shields.io/badge/Windows_x64-Rusla.exe-5865F2)](https://github.com/lquan-tech/rusla/releases/latest/download/Rusla.exe)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

**[Tải Rusla.exe cho Windows x64](https://github.com/lquan-tech/rusla/releases/latest/download/Rusla.exe)** · [Các bản phát hành](https://github.com/lquan-tech/rusla/releases) · [Hướng dẫn cài đặt](docs/CAI_DAT.md#windows-x64)

![Giao diện Rusla với thư mục Bạn thân trên Windows, minh họa bằng dữ liệu mẫu](docs/assets/rusla-windows.png)

- **Chuyển hội thoại:** bấm ảnh đại diện trên thanh trái để mở ngay. Nhấp phải để ghim hoặc tắt thông báo. Ảnh của bạn ở cuối thanh mở menu tài khoản.
- **Tìm kiếm:** nhấn `Ctrl+K`, bấm **Tìm hội thoại** trên thanh tiêu đề hoặc bấm logo Rusla. Gõ tên, nội dung tin nhắn hoặc số điện thoại. Dùng `↑` / `↓` và `Enter` để chọn, `Esc` để đóng.
- **Gom cuộc trò chuyện:** kéo ảnh đại diện của một người lên người khác, rồi kéo thêm người vào thư mục. Bấm thư mục để mở hoặc thu gọn các ảnh đại diện ngay trên thanh trái. Nhấp phải để đổi tên hoặc tách người. Thư mục chỉ lưu trên máy, không tạo nhóm Zalo.
- **[Rusla Mods](docs/RUSLA_MODS.md):** mở **Cài đặt → Rusla Mods** để chọn trong 9 plugin tích hợp theo tài khoản hoặc tự viết plugin Rhai. Chọn **Mới** để thử [Tiết kiệm RAM](docs/RUSLA_MODS.md#tiết-kiệm-ram), [ảnh nền, MP4 và Wallpaper Engine](docs/RUSLA_MODS.md#ảnh-nền-riêng) trong ThemeEngine và các lệnh `/avatar`, `/math`, `/chia` của QuickCommands.
- **Cập nhật:** Rusla kiểm tra [lquan-tech/rusla](https://github.com/lquan-tech/rusla/releases) khi mở và mỗi 30 phút. Chọn **Cài Rusla** khi có thông báo hoặc vào **Cài đặt → Cập nhật** để kiểm tra ngay. Ứng dụng xác minh SHA-256 trước khi thay tệp và khởi động lại.
- **Chuyển từ bản cũ:** nếu nguồn cập nhật vẫn là ctdozlite, chọn **Thoát hoàn toàn** ở khay hệ thống rồi thay tệp chạy bằng `Rusla.exe` mới một lần.

![Cảnh báo miễn trừ trách nhiệm & sở hữu trí tuệ](docs/assets/warning-vi.svg)

> [!CAUTION]
> **Miễn trừ trách nhiệm:** Dự án chỉ phục vụ học tập & nghiên cứu tương thích giao thức (*Educational & Interoperability Research Only*), **hoàn toàn phi thương mại** (không thu phí, không quảng cáo, không thu thập dữ liệu) và **không liên kết với VNG / Zalo**. Chi tiết pháp lý & cam kết gỡ bỏ trong 72h xem tại mục [Pháp lý & Ghi công](#-pháp-lý--ghi-công).

---

<details>
<summary>Lịch sử dự án gốc ctdozlite: v0.1.8 và v0.1.9-beta.3</summary>

Tài liệu gốc: [English](docs/i18n/README_EN.md) · [한국어](docs/i18n/README_KO.md) · [日本語](docs/i18n/README_JA.md) · [简体中文](docs/i18n/README_ZH.md)

- **Thử nghiệm ([`v0.1.9-beta.3` Pre-release](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.1.9-beta.3)):** Bổ sung **sao chép dữ liệu ảnh (bitmap/PNG) ra clipboard** (`#306`), **lưới album ảnh mosaic & lưu toàn bộ album** (`#280`), hiện avatar cache trên thông báo Linux ([PR #313](https://github.com/ctdoteam1110/ctdozlite/pull/313)), chuyển ngôn ngữ **Tiếng Việt / English** bền vững qua restart (`#261`), sửa căn lề thẻ OA (`#309`), sửa tên người gửi nhóm, chẩn đoán OpenGL/Win32 SEH (`#314`), hardening đồng bộ và sửa mở lại cửa sổ từ tray Linux ([PR #316](https://github.com/ctdoteam1110/ctdozlite/pull/316)), tiếp nối Voice & các bản vá từ `v0.1.9-beta.2`. Xem [Changelog v0.1.9-beta.3](CHANGELOG.md#019-beta3---2026-12-18).
- **Ổn định ([`v0.1.8`](https://github.com/ctdoteam1110/ctdozlite/releases/tag/v0.1.8) — mới nhất cho mọi người dùng):**
  - **Nâng cấp toàn diện gọi thoại & gọi video (Call / Video Call):** Giải mã video nhận & PIP bằng OpenH264 native (hỗ trợ dọc tới 1080p), tối ưu truyền webcam `640×480 @ 24fps` độ trễ thấp giữ nguyên thứ tự P-frame FIFO, sửa trễ âm thanh và bổ sung đầy đủ RTCP `SR+SDES`, TWCC feedback, Audio/Video NACK retransmission, Opus FEC cùng bảo mật log ở Production Mode.
  - **In ảnh trực tiếp ngay trong ứng dụng (`#277`):** Cửa sổ in ảnh native chuyên dụng với xem trước trực tiếp (WYSIWYG), xoay/lật, 8 khổ giấy, lưới `1`–`9` ảnh, chế độ Tài liệu, lưu PNG và in trực tiếp qua Win32 GDI / CUPS `lp`.
  - **Ổn định đồng bộ & trải nghiệm khung chat sau bản beta:** Hợp nhất chuẩn mã nhóm `group_wire_id` ([#296](https://github.com/ctdoteam1110/ctdozlite/pull/296)), phục hồi WebSocket Sync V2 & chống lặp lỗi `502` ([#295](https://github.com/ctdoteam1110/ctdozlite/pull/295)), khôi phục lịch sử nhóm đã lưu sau khởi động lại ([#264](https://github.com/ctdoteam1110/ctdozlite/pull/264)), giữ yên vị trí cuộn khi gộp tin nhắn ([#270](https://github.com/ctdoteam1110/ctdozlite/pull/270)), giữ ngắt dòng trong bong bóng chat ([#292](https://github.com/ctdoteam1110/ctdozlite/pull/292)), chọn thư mục Cài đặt trên luồng nền ([#283](https://github.com/ctdoteam1110/ctdozlite/pull/283)) và gia cố QR / HTTP REST / kiểm chứng rollback trình cập nhật. Xem chi tiết tại [Changelog v0.1.8](CHANGELOG.md#018---2026-12-15).
- *Các bản phát hành trước ([`v0.1.8-beta`](CHANGELOG.md#018-beta---2026-12-12) · [`v0.1.7`](CHANGELOG.md#017---2026-12-12) · [`v0.1.6`](CHANGELOG.md#016---2026-12-08)):* Pure-Rust Phone Sync V2 ([#274](https://github.com/ctdoteam1110/ctdozlite/pull/274)), sửa dán ảnh `Cmd+V` trên macOS ([#273](https://github.com/ctdoteam1110/ctdozlite/pull/273)), đồng bộ tắt thông báo & thư mục tải về ([#269](https://github.com/ctdoteam1110/ctdozlite/pull/269), [#275](https://github.com/ctdoteam1110/ctdozlite/pull/275)), mã hóa `session_vault`, SQLite v8 đa tài khoản và trình xem trước 40+ định dạng.

### Hiệu năng của dự án gốc (`v0.1.4` → `v0.1.8`)

| Chỉ số (Windows 11) | Zalo PC (Electron) | `ctdozlite` (Rust Native) |
| :--- | :--- | :--- |
| **RAM khi chờ (Working Set)** | 1.800 – 1.975 MB | **~97 MB** *(v0.1.7 / v0.1.8; tiết kiệm >94%)* |
| **Số tiến trình nền** | 7 tiến trình | **1 tiến trình duy nhất** |
| **Kích thước binary** | ~136 MB | **~47,6 MB** *(~17,2 MB khi strip symbols)* |
| **Khởi động cửa sổ** | 2,5 – 4,0 giây | **~0,04 – 0,15 giây** |
| **Phụ thuộc runtime** | Chromium + Node.js | **Thuần native** (`ffmpeg` tùy chọn khi gọi video) |

</details>

---

## ✨ Tính năng nổi bật

- **Nhắn tin & Media thời gian thực:** Chat 1-1, Nhóm, Cloud của tôi, trả lời trích dẫn, chuyển tiếp, thả cảm xúc (`❤️` hover nhanh), ghim, thu hồi, bình chọn nhóm (Polls), `@mention` chuẩn UTF-16, dán ảnh `Ctrl+V` / `Cmd+V`, gợi ý sticker tiếng Việt và xem trực tiếp PDF/SVG/Word/Excel/PPT/CSV/tệp nén/mã nguồn.
- **Đồng bộ lịch sử Dual Sync thuần Rust:** Tự động thử iOS Sync V2 thuần Rust ([#274](https://github.com/ctdoteam1110/ctdozlite/pull/274), không cần Wasmtime mặc định) và chuyển sang Android Sync V1 (RSA-2048 + AES-256 + LZMA2) nếu cần.
- **Quản lý dữ liệu 3 tầng & Đa tài khoản:** Lưu trữ SQLite WAL tách biệt theo từng tài khoản (`accounts/<uin>_history.db`), phân tách dung lượng **Media / Bộ nhớ đệm / Hệ thống**, dọn dẹp nhanh và đổi thư mục lưu trữ.
- **Khóa PIN 4 số & Khay hệ thống:** Đặt PIN khóa nhanh (`Ctrl+L`), tự khóa khi máy rảnh/ngủ, ẩn nội dung thông báo; hỗ trợ System Tray trên Windows & Linux.
- **Gọi thoại & Video 1-1 thuần Rust:** Báo hiệu cuộc gọi, bắt tay ZRTP, âm thanh `cpal` + `opus` và video H.264 RTP/RTCP không cần `ZaloCall.exe`.
- **GUI + TUI + Tự động hóa:** Giao diện desktop `egui` (Dark/Light) hoặc terminal `ratatui`, tích hợp Local REST/MCP Server, kịch bản Rhai, hẹn giờ gửi tin và cầu nối 2 chiều Telegram ↔ Zalo.

---

## 📥 Cài đặt & Sử dụng nhanh

Xem các gói có sẵn cho từng phiên bản tại **[Rusla Releases](https://github.com/lquan-tech/rusla/releases)**. Bản đầu tiên dành cho Windows x64. Các nền tảng khác có thể tự biên dịch từ mã nguồn.

| Hệ điều hành | Gói phát hành | Cách dùng |
| :--- | :--- | :--- |
| **Windows** | Portable `.exe` | Mở trực tiếp `Rusla.exe` |
| **macOS** | `.dmg` (`arm64`, `x86_64`, Universal) | Mở `.dmg`, kéo `ctdozlite.app` vào `/Applications` |
| **Linux** | `.deb` (chuẩn & glibc 2.31), `.rpm`, `.AppImage`, `.tar.gz` | Cài qua `apt`/`dnf` hoặc `chmod +x` rồi chạy `.AppImage` |

### Lệnh CLI thường dùng

Tên tệp Windows là `Rusla.exe`; tên binary trong Cargo vẫn là `ctdozlite`.

| Lệnh | Chức năng |
| :--- | :--- |
| `ctdozlite --gui` | Mở giao diện đồ họa desktop *(mặc định)* |
| `ctdozlite --tui --qr` | Mở giao diện Terminal (TUI) kèm mã QR đăng nhập |
| `ctdozlite --data-dir <PATH> --gui` | Chỉ định thư mục riêng lưu session, DB, media & cache |
| `ctdozlite --gui --dev` | Bật thêm khay chẩn đoán mạng (Dev Inspector) |
| `ctdozlite --logout` | Đăng xuất và xóa phiên lưu cục bộ |

<details>
<summary><b>🛠️ Tự biên dịch từ mã nguồn (Windows / Linux / macOS) — Nhấn để mở</b></summary>

Yêu cầu: **Rust stable**, **CMake 3.15+**, trình biên dịch C/C++ (để biên dịch tĩnh `libopus` & `sqlite3`), và `ffmpeg` trong `PATH` *(tùy chọn cho gọi video)*. Với CMake 4.x, đặt `CMAKE_POLICY_VERSION_MINIMUM=3.5`.

```bash
# Linux (Ubuntu/Debian cài phụ thuộc trước):
# sudo apt install -y build-essential cmake pkg-config libasound2-dev libxcb-render0-dev \
#   libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev libgtk-3-dev zenity xclip wl-clipboard ffmpeg

git clone https://github.com/lquan-tech/rusla.git
cd rusla
CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --locked --bin ctdozlite
```

Trên Windows PowerShell, chạy `.\packaging\package-local.ps1` để tạo `dist\Rusla.exe`. Tạo `latest.json` và `SHA256SUMS.txt` bằng `python -B packaging/release-manifest.py dist` (Python 3.11+). Thư mục `dist` chỉ nên chứa các gói của bản phát hành hiện tại. Phiên bản trong `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md` và thẻ phát hành `vX.Y.Z` phải khớp nhau.
</details>

---

## 🔒 Bảo mật & Quyền riêng tư

![Cảnh báo bảo mật dữ liệu & khóa phiên](docs/assets/security-vi.svg)

> [!CAUTION]
> - **Bảo vệ khóa phiên (`SESSION_SECURITY.md`):** Tệp `session.json` (từ `v0.1.7` được mã hoá cục bộ qua `session_vault` — DPAPI trên Windows, khóa theo máy/người dùng trên macOS/Linux) chứa thông tin phiên `zpw_sek`, `zpw_enk` và IMEI. Tuyệt đối **không gửi, đính kèm vào Issue hay commit** `session.json`, `*.db`, `app_settings.json`, `*.log`. Nếu lỡ lộ, mở ngay Zalo trên điện thoại (*Cài đặt → Tài khoản và bảo mật → Lịch sử đăng nhập*) để đăng xuất.
> - **Dữ liệu hoàn toàn cục bộ:** Mặc định ứng dụng chỉ kết nối trực tiếp máy chủ Zalo chính thức (giống `chat.zalo.me`). Nội dung chat chỉ đi tới bên thứ ba khi chính bạn bật **Trợ lý AI** (endpoint LLM tự chọn) hoặc **Cầu nối Telegram ↔ Zalo**.

---

## 📚 Tài liệu dự án

| Tài liệu | Nội dung |
| :--- | :--- |
| [Tính năng & giới hạn](docs/TINH_NANG.md) | Trạng thái hoạt động thực tế của từng tính năng |
| [Hướng dẫn cài đặt](docs/CAI_DAT.md) · [Sử dụng](docs/HUONG_DAN_SU_DUNG.md) | Cài đặt đa nền tảng, kiểm tra SHA-256, phím tắt & cờ CLI |
| [Kiến trúc hệ thống](docs/KIEN_TRUC_HE_THONG.md) · [Giao thức](docs/GIAO_THUC_ZALO.md) | Thiết kế UI/Worker, SQLite WAL, `ParamCipher v2` & `signkey` |
| [Xử lý sự cố](docs/KHAC_PHUC_SU_CO.md) · [Cầu nối Telegram](docs/CAU_TELEGRAM_ZALO.md) | Bảng mã lỗi Zalo thường gặp & thiết lập đồng bộ Telegram |
| [AGENTS.md](AGENTS.md) · [SESSION_SECURITY.md](SESSION_SECURITY.md) | Quy chuẩn bảo mật, đóng góp mã nguồn & cổng kiểm tra tự động |

---

## 🏆 Đóng góp tiêu biểu (Key Contributors)

| Thành viên | GitHub | Đóng góp chính |
| :--- | :--- | :--- |
| **TIPC1110** | [@TIPC1110](https://github.com/TIPC1110) | Kiến trúc lõi, VoIP engine, `egui` shell, Danh bạ/Nhật ký, App Lock, Quản lý dữ liệu 3 tầng & phát hành |
| **Đỗ Trung Thành** | [@thanhdo1110](https://github.com/thanhdo1110) | GUI modular, Atom One Dark, MCP/REST API, Hẹn giờ tin nhắn, Auto-Updater & xử lý 25+ Issues |
| **Thuong Tin** | [@thuongtin](https://github.com/thuongtin) | 10 PRs: `--data-dir`, macOS helpers, atomic session, media cache, updater, định danh tin nhắn & trích dẫn |
| **Đỗ Mạnh Cường** | [@cuongdm75](https://github.com/cuongdm75) | Chọn thư mục tải native, tùy chỉnh UI, trả lời trích dẫn, chuyển tiếp tin nhắn & bảo toàn link card |
| **Trần Đức Thịnh** | [@Fin12n](https://github.com/Fin12n) | Thiết kế lại thẻ tập tin, phát video trực tiếp, cải tiến UI/UX & giải mã Sync V2 protobuf |
| **hoanglong149** | [@hoanglong149](https://github.com/hoanglong149) | Wasmtime Sync V2, chống thu hồi, tối ưu CPU/RAM, TUI + LLM Agent & cầu nối Telegram ↔ Zalo |
| **ngxccc · TraiNguyenVan · ducseul · gr219 · GrootTheDeveloper · minhngoc2512 · Leoaxo098 · ziq3 · NamGTitm · Keinamvy · NguyenThoaizippro · thanhtrieunguyen · teexiii · Trinity030-dev · bangpham9706 · khonloi** | Cộng đồng GitHub | Pure-Rust Sync V2 ([`#274`](https://github.com/ctdoteam1110/ctdozlite/pull/274)), macOS `Cmd+V`/`NSImage` ([`#273`](https://github.com/ctdoteam1110/ctdozlite/pull/273)), đồng bộ tắt thông báo & `download_dir` ([`#269`](https://github.com/ctdoteam1110/ctdozlite/pull/269), [`#275`](https://github.com/ctdoteam1110/ctdozlite/pull/275)), zoom xem ảnh 25%/notch ([`#282`](https://github.com/ctdoteam1110/ctdozlite/pull/282)), bộ gõ Linux IME, đa tài khoản, album đa tệp, Tray, Twemoji & Polls |

👉 Danh sách vinh danh đầy đủ **124+ thành viên** đóng góp mã nguồn, kiểm thử và báo lỗi: **[Bảng vàng Contributors](https://ctdozlite.ctdo.net/contributors.html)**.

---

## 🙏 Pháp lý & Ghi công

`ctdozlite` trân trọng cảm ơn **VNG Corporation** và đội ngũ **Zalo** đã xây dựng nền tảng nhắn tin phục vụ hàng chục triệu người dùng Việt Nam.

- **Không sở hữu thương hiệu & Không phân phối lại mã gốc:** Toàn bộ ứng dụng được viết lại độc lập bằng Rust từ nghiên cứu phân tích tĩnh gói cài đặt công khai nhằm mục đích học tập tương thích giao thức. Chúng tôi không sở hữu thương hiệu/logo `Zalo` (chỉ dùng ở mức mô tả tương thích) và không đóng gói mã máy hay tài nguyên gốc của Zalo trong bản phát hành.
- **Tài nguyên thử nghiệm bên thứ ba:** Bộ ảnh thử nghiệm `src/assets/ami_fat_cat/` (tác phẩm của họa sĩ gốc) không thuộc quyền sở hữu của dự án và sẽ được **gỡ bỏ ngay lập tức** khi chủ sở hữu yêu cầu. Thư mục `web-bundle/` trước đây đã được gỡ bỏ hoàn toàn khỏi kho mã nguồn.
- **Cam kết phản hồi trong 72 giờ:** Mọi yêu cầu hợp pháp từ VNG Corporation, đại diện Zalo hoặc chủ sở hữu quyền (gỡ bỏ, đổi tên, điều chỉnh nội dung) qua **GitHub Issues** hoặc email maintainer đều được phản hồi và thực thi trong vòng **72 giờ**.

## 📜 Giấy phép

Phân phối dưới giấy phép kép **[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)** cho mục đích học tập và nghiên cứu kỹ thuật hệ thống.
