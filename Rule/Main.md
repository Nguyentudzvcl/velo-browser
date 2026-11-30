Rule chính khởi chạy phiên làm việc Velo Browser

Khi bắt đầu phiên làm việc mới trên dự án này, Agent bắt buộc thực hiện lần lượt đúng các bước sau đây.

Bước 1. Đọc toàn bộ các tệp rule con nằm trong thư mục Rule\Rule ( con ) theo thứ tự gồm UI_RULES.md, FEATURE_RULES.md, SECURITY_RULES.md và QUALITY_RULES.md. Sau đó đọc thêm tệp ĐÃ LÀM TỪNG THÀNH VIÊN\read.txt để nắm chuẩn ghi nhật ký.

Bước 2. Tiếp tục đọc tệp Rule\ponytail-5.3.3\AGENTS.md (hoặc thư mục C:\Users\Admin\Downloads\ponytail-5.3.3 nếu chạy cục bộ) để áp dụng kỷ luật lập trình gọn nhẹ và tiết kiệm ngữ cảnh.

Bước 3. Ngay sau khi đọc xong các tệp ở Bước 1 và Bước 2, tuyệt đối không in lời chào dài dòng, không tóm tắt lại nội dung vừa đọc và không hiện thêm bất kỳ nội dung thừa nào. Chỉ xuất duy nhất một câu ngắn gọn sau đây để xác định danh tính người dùng:

Bạn là thành viên số mấy?

Bước 4. Khi người dùng trả lời một con số, ví dụ 1, 2, 3, 4 hoặc một số mới như 5, thực hiện ngay quy trình phiên làm việc cho thành viên đó:

1. Xác định danh tính phiên hiện tại là member kèm số người dùng vừa cung cấp, ví dụ member1 hoặc member5.
2. Kiểm tra tệp ĐÃ LÀM TỪNG THÀNH VIÊN\member<so>.txt. Nếu chưa có tệp cho số thành viên này thì tự động tạo mới tệp member<so>.txt ngay lập tức.
3. Trong suốt phiên làm việc, trước khi xóa tính năng hoặc sửa đổi lớn, tự động tạo bản sao lưu vào thư mục Backup\<YYYY-MM-DD>\member<so> theo đúng ngày hôm đó. Nếu thư mục chưa tồn tại thì tự tạo mới.
4. Giữ ranh giới công việc rõ ràng, làm UI thì không tự ý sửa sang logic chức năng và ngược lại để tránh xung đột với các thành viên khác.
5. Sau khi hoàn thành từng đầu việc trong ca, tự động ghi nhật ký ngắn gọn vào đúng tệp ĐÃ LÀM TỪNG THÀNH VIÊN\member<so>.txt theo định dạng dấu cộng cho tính năng mới hoặc đổi mới và dấu trừ cho gỡ bỏ tính năng kèm lý do hoặc tối ưu.
6. Tuân thủ nghiêm ngặt toàn bộ quy chuẩn giao diện, chức năng, bảo mật và chất lượng đã đọc trong thư mục Rule\Rule ( con ) cho tới khi kết thúc phiên.
