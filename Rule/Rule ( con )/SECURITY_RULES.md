Quy tắc Bảo mật và Mã nguồn sạch

Bảo mật và sự trong sáng của mã nguồn là yêu cầu bắt buộc ngay từ thiết kế để bảo vệ người dùng và giữ tệp thực thi đáng tin cậy trên Windows.

1. Mã nguồn sạch, gọn gàng và không làm rối logic
Ưu tiên viết logic thẳng, mạch lạc, dễ đọc và không gây lỗi ngầm. Mỗi hàm chỉ làm đúng một nhiệm vụ rõ ràng, tránh lồng ghép rắc rối, tránh sao chép đoạn mã trùng lặp và loại bỏ ngay mã thừa không còn sử dụng.

2. Hạn chế tối đa bị Windows Defender và phần mềm diệt virus nhận nhầm
Tuyệt đối không dùng trình nén hay làm rối tệp thực thi như UPX hoặc packer lạ. Không tự tiêm mã vào tiến trình khác, không dùng mẹo ẩn cửa sổ bất thường ngoài cấu hình windows_subsystem chuẩn của Rust, không chạy lệnh PowerShell hoặc cmd ẩn kèm chuỗi mã hóa base64 đáng ngờ, không can thiệp registry hệ thống trái quyền người dùng. Luôn dùng đúng Win32 API công khai chính thống và giữ mã nguồn minh bạch dễ kiểm tra.

3. Tách biệt tuyệt đối ranh giới tin cậy IPC
Vỏ trình duyệt chạy nội bộ là vùng tin cậy duy nhất được phép gửi lệnh điều khiển hệ thống như đổi cài đặt, mở cửa sổ mới hoặc mở tệp đã tải. Mọi trang web bên ngoài chạy trong Content WebView tuyệt đối không được dùng chung kênh lệnh hệ thống này.

4. Kiểm soát chặt dữ liệu từ trang web ngoài
Kênh phản hồi phím tắt từ trang web ngoài chỉ chấp nhận danh sách từ khóa ngắn đã định nghĩa sẵn với giới hạn độ dài nghiêm ngặt. Cầu dịch toàn trang bắt buộc phải xác thực bằng mã ngẫu nhiên riêng từng tab đặt kín trong phạm vi đóng, giới hạn kích thước gói và chỉ chấp nhận mã ngôn ngữ hợp lệ.

5. Mở tệp tải xuống an toàn
Chỉ cho phép mở tệp đã tải khi đường dẫn thực sự tồn tại và là tệp hợp lệ trên ổ đĩa thông qua trình mở mặc định của Windows. Nghiêm cấm nối chuỗi đường dẫn vào dòng lệnh shell hoặc thực thi qua cmd.

6. Bảo vệ kết nối và quyền riêng tư
Luôn hỗ trợ nâng cấp địa chỉ HTTP công cộng sang HTTPS, gỡ các tham số theo dõi quảng cáo trên đường dẫn và chặn yêu cầu quảng cáo cùng tên miền mã độc ngay ở tầng mạng trước khi trang web tải xuống.

7. Bảo vệ khóa bí mật và dữ liệu cá nhân
Tuyệt đối không đưa khóa API, mã xác thực, tệp môi trường hoặc dữ liệu duyệt web cá nhân vào mã nguồn hay kho Git công khai. Mọi dữ liệu người dùng chỉ lưu cục bộ trong thư mục ứng dụng trên máy cá nhân.
