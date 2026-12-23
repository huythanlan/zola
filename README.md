# Zola v1.0.0

**Zola** là ứng dụng Zalo trên Windows được viết bằng **Rust (`egui`)**, tối ưu cho sự gọn nhẹ, mượt mà và khắc phục các bất tiện khi sử dụng hàng ngày.

> *Dự án cộng đồng không chính thức, không trực thuộc Zalo / VNG.*

## Tính năng chính

* **Hiệu năng mượt mà:** Chạy native bằng Rust, hỗ trợ cuộn ảo (virtualization) giúp xem lịch sử tin nhắn dài không giật lag và giữ nguyên vị trí đọc khi phóng to/thu nhỏ cửa sổ.
* **Giao diện Dark / Light:** Thiết kế hiện đại, độ tương phản rõ nét (WCAG AA) ở cả hai chế độ sáng và tối.
* **Chọn nhiều tin nhắn:** Nhấn giữ chuột trái và kéo để quét chọn hàng loạt tin nhắn; nhấn chuột phải hoặc dùng thanh công cụ đáy để *Sao chép, Chia sẻ, Thu hồi, Xóa*.
* **Thông báo gốc Windows:** Tích hợp trực tiếp thông báo của Windows 10/11 (Notification Center, Focus Assist), không hiện popup tự vẽ đè màn hình.
* **Xem tin nhắn đã thu hồi:** Giữ lại nội dung bị thu hồi kèm nhãn `Đã thu hồi`.
* **Xóa ở phía tôi vĩnh viễn:** Đánh dấu tombstone để tin nhắn đã xóa không bị hiện lại khi khởi động lại, đồng bộ hoặc đăng nhập lại.
* **Ẩn thông báo tự động của Zalo trong nhóm:** Tự động ẩn các thẻ nhắc hẹn định kỳ gây rối mắt (có thể bật/tắt trong **Cài đặt → Tin nhắn**).
* **Gửi file rõ ràng:** Hiển thị bong bóng chờ cùng thanh tiến độ tải lên ngay lập tức; báo lỗi cụ thể bằng tiếng Việt khi máy chủ từ chối (ví dụ file `.exe` cần nén thành `.zip`/`.7z`).
* **Thành viên nhóm & Media:** Giải mã đầy đủ tên hiển thị thành viên nhóm và hỗ trợ tự động cài `ffmpeg` khi sử dụng camera/media.

## Cài đặt & Sử dụng

1. Vào mục [**Releases**](../../releases) và tải file **`Setup-Zola.exe`**.
2. Chạy trình cài đặt *(nếu Windows SmartScreen hiển thị cảnh báo, chọn **More info → Run anyway**)*.
3. Mở **Zola** và đăng nhập tài khoản để sử dụng.

* **Dữ liệu cục bộ:** Được lưu độc lập tại `%LOCALAPPDATA%\zola`.
* **Gỡ cài đặt:** Không làm mất dữ liệu tin nhắn và phiên đăng nhập đã lưu.

## Build từ mã nguồn (Windows)

Yêu cầu: **Rust** (`x86_64-pc-windows-gnu`), **MinGW-w64** (`C:\tools\mingw64\bin`), **CMake** và **Python 3**.

```powershell
$env:PATH = "C:\tools\mingw64\bin;$env:PATH"
$env:CMAKE_POLICY_VERSION_MINIMUM = "3.5"

python -B scripts/check_invariants.py
cargo test --locked
cargo build --locked --release --bin zola
```

Đóng gói bộ cài `Setup-Zola.exe` bằng **Inno Setup 6**:

```powershell
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" "/DMyAppVersion=1.0.0" "packaging\windows\installer.iss"
```

## Giấy phép

Phát hành theo giấy phép **MIT** hoặc **Apache-2.0** ([LICENSE-MIT](LICENSE-MIT) / [LICENSE-APACHE](LICENSE-APACHE)).