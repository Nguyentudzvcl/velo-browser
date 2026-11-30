Quy tắc Chất lượng và Ổn định Trình duyệt

Bộ quy tắc bổ sung này giúp trình duyệt vận hành bền bỉ trong thời gian dài mà không phát sinh lỗi vặt hay rò rỉ tài nguyên.

1. Xử lý lỗi an toàn, hạn chế tối đa sập ứng dụng
Tránh dùng unwrap hoặc expect bừa bãi trong mã Rust trên dữ liệu mạng, tệp đĩa hoặc dữ liệu người dùng nhập vào. Mọi lỗi đọc tệp, phân tích JSON hay mất kết nối mạng đều phải có giá trị dự phòng an toàn để trình duyệt tiếp tục chạy ổn định.

2. Không rò rỉ bộ nhớ, timer và tiến trình nền
Mọi bộ đếm thời gian, MutationObserver, sự kiện DOM và WebView ẩn khi không còn sử dụng phải được hủy hoặc giải phóng dứt điểm. Khi người dùng đóng cửa sổ trình duyệt, lưu trạng thái gọn gàng và thoát sạch không để lại tiến trình chạy ngầm thừa.

3. Khởi động nhanh và không chặn luồng giao diện chính
Mọi thao tác nặng như tải bộ luật lọc quảng cáo, tải favicon qua mạng, nén ảnh hoặc gọi dịch thuật đều phải chạy trên luồng nền riêng. Luồng giao diện chính chỉ phục vụ hiển thị và phản hồi chuột bàn phím để trình duyệt luôn mượt tức thì.

4. Tương thích tốt khi mở nhiều cửa sổ và phóng to thu nhỏ
Mọi vùng hiển thị WebView phải tính toán lại kích thước chuẩn xác khi đổi cỡ cửa sổ, bật tắt toàn màn hình, mở chia đôi màn hình hoặc bật tắt thanh thông báo tải tệp để không bao giờ xuất hiện khoảng xám thừa hay lệch khung hình.

5. Đặt tên rõ ràng và giữ mã dễ bàn giao
Tên biến, tên hàm, tên lệnh IPC và tên tệp phải phản ánh đúng mục đích sử dụng. Chỉ viết chú thích ngắn cho những quyết định kỹ thuật dễ gây hiểu nhầm hoặc ràng buộc hiệu năng quan trọng, không viết chú thích thừa lặp lại hiển nhiên của dòng mã.
