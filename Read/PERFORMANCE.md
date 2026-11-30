# Tối ưu Hiệu năng RAM và CPU (Performance)

Tài liệu này ghi nhận các kỹ thuật đã được đo đạc trực tiếp trên Windows 11 với **Velo Browser** nhằm hướng tới máy cấu hình yếu.

## 1. Chỉ số đo thực tế

| Trạng thái | Kết quả đo thực tế |
| :--- | :--- |
| Dung lượng tệp thực thi (`velo-browser.exe`) | Khoảng 1.55 MB (biên dịch `opt-level = "z"`, `lto = true`, `strip = true`) |
| Tiến trình lõi Rust (`velo-browser.exe`) | Khoảng 3.9 MB đến 4.2 MB Private RAM, 0% CPU khi nhàn rỗi |
| Toàn bộ trình duyệt ở trạng thái nhàn rỗi (7 tiến trình) | Khoảng 22 MB đến 29 MB tổng Working Set |

## 2. Các kỹ thuật tối ưu đang áp dụng

| Thành phần | Cơ chế tối ưu |
| :--- | :--- |
| Cờ nhân Chromium (`SHARED_BROWSER_ARGS`) | Dùng `--num-raster-threads=1`, `--renderer-process-limit=2`, `--process-per-site`, giới hạn disk/media/GPU cache, tắt `SpareRenderer`, `BackForwardCache`, `Prerender2` và `AudioServiceOutOfProcess` |
| Lọc COM theo ngữ cảnh tài nguyên | Chỉ đăng ký `AddWebResourceRequestedFilter` cho `SCRIPT`, `XML_HTTP_REQUEST`, `DOCUMENT`, `OTHER`, bỏ qua toàn bộ ảnh, font, CSS và gói video để giảm khoảng 80% chi phí gọi COM |
| Bể bộ nhớ đa luồng LRU (`max_live_tabs`) | Tự động giải phóng WebView của các tab nền cũ nhất khi vượt ngưỡng, tránh tình trạng một tab ngốn RAM làm tràn bộ nhớ khi mở nhiều tab |
| Tạm dừng tab ẩn (`TrySuspend`) | Trong chế độ Máy yếu, tab nền được tạm dừng ngay khi chuyển tab để giữ CPU nền gần 0% |
| EcoQoS thông minh | Luôn đặt lõi Rust vào Efficiency Mode; chỉ bật EcoQoS và cắt Working Set cho cây WebView2 khi cửa sổ thu nhỏ hoặc người dùng chủ động dọn RAM |
| Favicon nén cục bộ | Tải icon thật của web bằng WinHTTP không kéo thư viện TLS nặng, thu nhỏ về 24x24 PNG lưu đĩa để hiển thị tức thì |

## 3. Các lỗi hiệu năng đã khắc phục (Không được tái đưa vào)

| Cấu hình từng gây lỗi | Hậu quả thực tế đã đo | Cách xử lý đúng |
| :--- | :--- | :--- |
| `--js-flags=--max-old-space-size=128/192` | Gây vòng lặp V8 GC khiến CPU renderer vọt lên 27% đến 39% trên YouTube | Bỏ giới hạn heap nhân tạo, dùng bể LRU tab |
| `--enable-gpu-rasterization --ignore-gpu-blocklist` | Đẩy tiến trình GPU lên 344 MB RAM | Dùng `--num-raster-threads=1` và giữ cấu hình GPU mặc định của hệ thống |
| Tiêm script chặn codec VP9/WebM | Ép giải mã phần mềm H.264 trên GPU hỗ trợ giải mã cứng VP9 | Để trình duyệt tự chọn bộ giải mã phần cứng phù hợp |
| Chặn endpoint `youtubei/v1/log_event` | Khiến JS của YouTube lặp vô hạn yêu cầu gửi lại | Chỉ chặn mạng quảng cáo bên thứ ba và đường dẫn quảng cáo xác định |
