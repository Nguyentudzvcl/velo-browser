# Kiến trúc Velo Browser (Architecture)

**Velo Browser** là trình duyệt Windows siêu nhẹ viết bằng **Rust**, kết hợp nhân dựng trang **Microsoft Edge WebView2** dùng chung của hệ điều hành để giữ dung lượng tệp thực thi khoảng 1.5 MB và mức tiêu thụ RAM nền cực thấp.

## 1. Sơ đồ luồng tổng thể

```text
+-------------------------------------------------------------------+
|  Velo Rust Host (src/main.rs, tao + wry)                          |
|  - Vòng lặp sự kiện cửa sổ, quản lý Tab, Workspace, Split View   |
|  - LRU Memory Pool (giới hạn WebView sống cho máy yếu)            |
+--------------------+---------------------------+------------------+
                     |                           |
      Trusted IPC    |                           | COM Hooks & Nonce IPC
                     v                           v
+---------------------------------+   +-----------------------------+
| Shell WebView (veloui.localhost)|   | Content WebViews (Per Tab)  |
| src/ui/{index.html,style,app.js}|   | - uBOL + Brave Shield COM   |
| - Thanh tab, Omnibox, Menu 3 chấm   | - Download Starting/State   |
| - Cài đặt, Lịch sử, Tải xuống   |   | - Zoom HUD, Link Preview    |
| - Thanh thông báo tải đáy       |   | - Chrome Translate Bubble   |
+---------------------------------+   +-----------------------------+
                     |                           |
                     v                           v
+-------------------------------------------------------------------+
|  Lõi và Dịch vụ nền (Rust Native, Zero-TLS WinHTTP)               |
|  - src/core/state.rs     : Lưu cấu hình %LOCALAPPDATA%\VeloBrowser|
|  - src/core/system.rs    : EcoQoS, trim RAM, WinHTTP batch dịch   |
|  - src/shield/ubol.rs    : Lõi đọc 8 bộ luật JSON từ Rule/filters |
|  - src/services/favicon.rs : Tải và nén icon web thật 24x24 PNG   |
+-------------------------------------------------------------------+
```

## 2. Cấu trúc thư mục mã nguồn (`src/`)

| Đường dẫn | Vai trò |
| :--- | :--- |
| `src/main.rs` | Điểm khởi chạy, khởi tạo cửa sổ không viền, giao thức `veloui://`, điều phối toàn bộ lệnh IPC và sự kiện tab |
| `src/core/state.rs` | Định nghĩa mô hình dữ liệu (`TabMeta`, `Workspace`, `Bookmark`, `HistoryEntry`, `DownloadEntry`, `Settings`) và đọc/ghi JSON cục bộ |
| `src/core/system.rs` | Đo RAM tiến trình thực tế, điều khiển Efficiency Mode (EcoQoS), giải phóng Working Set và dịch hàng loạt qua WinHTTP POST |
| `src/shield/blocker.rs` | Gắn bộ lọc mạng WebView2 COM, theo dõi tiến độ tải tệp, làm sạch URL theo dõi, Zoom HUD, xem trước liên kết và bảng dịch nổi Closed Shadow DOM |
| `src/shield/ubol.rs` | Phân tích và thực thi bộ quy tắc Declarative Net Request từ `Rule/filters/*.json` với tách biệt first-party / third-party |
| `src/services/favicon.rs` | Tải favicon thật của từng tên miền qua WinHTTP, nén xuống 24x24 PNG và lưu cache cục bộ phục vụ tại `/favicon?host=...` |
| `src/ui/` | Toàn bộ giao diện vỏ trình duyệt HTML, CSS đơn sắc Đen / Trắng và JavaScript thuần không dùng framework nặng |

## 3. Lưu trữ dữ liệu cục bộ

Mọi dữ liệu người dùng được lưu tại `%LOCALAPPDATA%\VeloBrowser\`:

| Đường dẫn | Mục đích |
| :--- | :--- |
| `velo_state_v4.json` | Cài đặt, dấu trang, lịch sử, không gian làm việc, lối tắt, danh sách tải xuống và tùy chỉnh menu 3 chấm |
| `favicons/` | Bộ nhớ đệm icon trang web thật đã nén (khoảng 600B đến 1.5KB mỗi trang) |
| `webview_profile/` | Hồ sơ Chromium WebView2 dùng chung giữa các tab thường |
