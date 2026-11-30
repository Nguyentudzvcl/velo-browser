Quy tắc Chức năng và Quy trình làm việc

Bộ quy tắc này đảm bảo lõi trình duyệt luôn thuần Rust, nhẹ ổn định trên máy yếu và đồng bộ chặt chẽ khi các thành viên cùng phát triển.

1. Phát triển lõi thuần Rust
Toàn bộ logic cốt lõi gồm quản lý cửa sổ, vòng đời tab, lưu trạng thái, chặn quảng cáo, tải favicon, quản lý bộ nhớ và dịch văn bản phải được viết thuần bằng Rust kết hợp API gốc của hệ điều hành Windows. Không kéo vào các thư viện trung gian cồng kềnh hay framework giao diện nặng.

2. Sao lưu bắt buộc trước khi sửa hoặc xóa tính năng
Trước khi bắt đầu mỗi phiên làm việc hoặc trước khi xóa bất kỳ tính năng nào, thành viên bắt buộc tạo bản sao lưu vào thư mục Backup theo ngày hôm đó và tên thành viên tương ứng, ví dụ Backup\2026-11-30\member1 (có thể chạy nhanh bằng scripts\backup.ps1). Thư mục Backup chỉ lưu cục bộ và đã được loại trừ trong tệp bỏ qua của Git.

3. Tư duy tùy biến có kiểm soát
Velo Browser hướng tới khả năng tùy biến linh hoạt cho người dùng và không bao giờ chèn quảng cáo. Khi xây dựng tính năng mới, hãy cân nhắc mở tùy chọn cho người dùng tự chỉnh theo ý muốn, nhưng tuyệt đối không mở tùy biến vào các phần trọng yếu liên quan trực tiếp đến cấu trúc lõi giao diện và bảo mật.

4. Bảo toàn hiệu năng RAM và CPU
Không được đưa vào các cấu hình từng gây tốn CPU hoặc phình RAM như giới hạn vùng nhớ V8 quá nhỏ, ép chặn định dạng video VP9, chạy vòng lặp kiểm tra liên tục tần suất cao hoặc tiêm bộ chọn CSS nặng vào trang web ngoài. Tab nền phải được tạm dừng khi ẩn và giải phóng theo cơ chế bể nhớ LRU khi mở nhiều tab.

5. Không làm hỏng luồng duyệt web cốt lõi
Mọi tính năng mới không được làm mất nút Quay lại hoặc Tiến tới, không ghi đè mất trang web đang mở khi bấm mở trang tiện ích, và phải đảm bảo tương thích ngược với tệp cấu hình JSON đã lưu trên máy người dùng bằng giá trị mặc định an toàn.

6. Quy trình làm việc và ghi nhật ký từng thành viên
Mỗi thành viên làm việc trên nhánh riêng theo từng đầu việc, không đẩy trực tiếp lên nhánh chính main, làm phần nào giữ đúng phạm vi phần đó để tránh xung đột, và ghi nhật ký công việc vào đúng tệp member<so>.txt trong thư mục ĐÃ LÀM TỪNG THÀNH VIÊN. Không tự ý thêm thư viện mới vào Cargo.toml khi chưa thống nhất.

7. Kiểm thử bắt buộc trước khi gộp mã
Mọi thay đổi trước khi gửi Pull Request đều phải vượt qua toàn bộ kiểm thử đơn vị bằng lệnh cargo test và biên dịch bản tối ưu bằng lệnh cargo build với cờ release đạt không lỗi và không cảnh báo.
