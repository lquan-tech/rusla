# Hướng dẫn cài đặt Rusla

Tải **[Rusla.exe cho Windows x64](https://github.com/lquan-tech/rusla/releases/latest/download/Rusla.exe)** hoặc xem [tất cả bản phát hành Rusla](https://github.com/lquan-tech/rusla/releases). Các hướng dẫn Linux và macOS áp dụng khi có gói tương ứng hoặc khi tự biên dịch.

> Trong các lệnh bên dưới, thay `<version>` bằng số phiên bản trong tên file bạn đã tải.

## Kiểm tra toàn vẹn (khuyến nghị)

Tải kèm `SHA256SUMS.txt`, đặt cùng thư mục với gói cài rồi chạy:

```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

## Linux

Binary Linux được liên kết tĩnh `libopus`, `sqlite3` và `rustls`, hỗ trợ cả distro đời mới lẫn đời cũ (`glibc >= 2.31`).

### Debian / Ubuntu / Linux Mint / Kali / Pop!_OS / Zorin (glibc 2.35+)

Tải `ctdozlite_<version>_amd64.deb`:

```bash
sudo apt install ./ctdozlite_<version>_amd64.deb
```

### Debian 11 / Ubuntu 20.04 / Linux Mint 20 (glibc 2.31+)

Tải `ctdozlite_<version>_legacy_glibc2.31_amd64.deb`:

```bash
sudo apt install ./ctdozlite_<version>_legacy_glibc2.31_amd64.deb
```

### Fedora / RHEL / Rocky Linux / AlmaLinux / CentOS Stream / openSUSE

Tải `ctdozlite-<version>-1.x86_64.rpm`:

```bash
sudo dnf install ./ctdozlite-<version>-1.x86_64.rpm
```

Trên hệ dùng `yum` hoặc `zypper`, thay `dnf` bằng trình quản lý gói tương ứng.

### AppImage (chạy ngay, không cần quyền root)

Tải `ctdozlite-<version>-x86_64.AppImage`:

```bash
chmod +x ctdozlite-<version>-x86_64.AppImage
./ctdozlite-<version>-x86_64.AppImage
```

Nếu hệ thống thiếu FUSE 2, chạy trực tiếp không cần mount:

```bash
./ctdozlite-<version>-x86_64.AppImage --appimage-extract-and-run
```

### Arch Linux / Manjaro / EndeavourOS / Gentoo / Void / NixOS / distro khác (`.tar.gz`)

Tải `ctdozlite-<version>-linux-x86_64.tar.gz` (hoặc bản `-legacy-glibc2.31` cho máy cũ):

```bash
tar -xzf ctdozlite-<version>-linux-x86_64.tar.gz
cd ctdozlite-<version>-linux-x86_64
./install.sh
```

Gói `.tar.gz` kèm sẵn `install.sh` và `uninstall.sh`.

## Windows (x64)

1. Tải `Rusla.exe` và đặt trong thư mục bạn có quyền ghi. Để kiểm tra thủ công, chạy `Get-FileHash .\Rusla.exe -Algorithm SHA256` trong PowerShell rồi đối chiếu với `SHA256SUMS.txt` của cùng bản phát hành.
2. Nếu bạn đang dùng bản cũ, nhấp phải biểu tượng ở khay hệ thống, chọn **Thoát hoàn toàn** rồi thay tệp chạy trong thư mục cũ.
3. Mở `Rusla.exe`. Trong **Cài đặt → Cập nhật**, mục **Nguồn phát hành** phải hiển thị `lquan-tech/rusla`.

## Tự động thông báo & cập nhật qua GitHub Releases API

Rusla kiểm tra bản ổn định tại `https://api.github.com/repos/lquan-tech/rusla/releases/latest`. Khi API không khả dụng, ứng dụng có thể đọc [latest.json](https://github.com/lquan-tech/rusla/releases/latest/download/latest.json) của cùng kho.
- **Khi khởi động & định kỳ mỗi 30 phút:** Ứng dụng tự động truy vấn GitHub Releases API ở luồng nền.
- **Khi có bản mới:** chọn **Cài Rusla** để tải, xác minh SHA-256 và khởi động lại. Chọn **Để sau** để tiếp tục sử dụng bản hiện tại.
- **Kênh thử nghiệm:** bật **Nhận bản cập nhật thử nghiệm** trong **Cài đặt → Cập nhật** nếu bạn muốn nhận cả bản beta.
- **Xác minh:** ứng dụng từ chối gói thiếu mã SHA-256, không khớp mã kiểm tra hoặc có đường dẫn tải ngoài bản phát hành Rusla tương ứng.
- **Kiểm tra từ dòng lệnh (CLI):**
  ```bash
  Rusla.exe --check-update
  ```

## macOS (Apple Silicon M1/M2/M3/M4 & Intel)

- **Mac Apple Silicon (Chip M1 / M2 / M3 / M4 — ARM64):** Tải `ctdozlite-<version>-macos-arm64.dmg`.
- **Mac Intel (`x86_64`):** Tải `ctdozlite-<version>-macos-x86_64.dmg`.
- **Bản Universal (chạy chung cho cả chip M & Intel):** Tải `ctdozlite-<version>-macos.dmg`.

Mở file `.dmg` vừa tải và kéo `ctdozlite.app` vào `/Applications`.

Nếu macOS chặn ứng dụng chưa ký Apple Developer ID trả phí, bấm chuột phải vào app và chọn **Open**, hoặc chạy:

```bash
xattr -dr com.apple.quarantine /Applications/ctdozlite.app
```
## Gỡ cài đặt

| Nền tảng | Cách gỡ |
|---|---|
| Debian / Ubuntu (`.deb`) | `sudo apt remove ctdozlite` |
| Fedora / RHEL (`.rpm`) | `sudo dnf remove ctdozlite` |
| `.tar.gz` | Chạy `./uninstall.sh` trong thư mục đã giải nén |
| AppImage | Xoá file `.AppImage` |
| Windows | Gỡ trong **Settings → Apps**, hoặc xoá file portable |
| macOS | Xoá `ctdozlite.app` khỏi `/Applications` |

## Tự biên dịch & đóng gói cục bộ từ mã nguồn

Xem mục **Tự biên dịch từ mã nguồn** trong [README](../README.md#tự-biên-dịch-từ-mã-nguồn-windows--linux--macos).

Để tự đóng gói bộ cài `.dmg` (macOS), `.tar.gz` (Linux) hoặc `.exe` (Windows) trên máy cá nhân với số phiên bản tự động đọc từ `Cargo.toml` (không làm bẩn sentinel `0.0.0` trong `packaging/macos/Info.plist` và `packaging/windows/installer.iss`):

- **macOS / Linux:**
  ```bash
  ./packaging/package-local.sh
  ```
- **Windows (PowerShell):**
  ```powershell
  pwsh -File packaging\package-local.ps1
  ```

Gói sinh ra nằm trong thư mục `dist/`.

