# vui lòng đọc rule trước khi làm nhé , Tác giả : Nguyễn Trường Tú ( ! tú ) , đây là một dự án mã nguồn mở ( open source ) nên các thành viên phải trách nhiệm và tinh thần làm việc tốt nhất.

1. app đang chạy trên nhân webview 2 ( nhẹ hơn so với chromium 1 tí  ).
2. dự án hoàn toàn viết bằng rust nên hãy viết mã nguồn bằng rust pls.
3. đây là trình duyệt theo hướng gọn nhẹ , không tích hợp quảng cáo , ưu tiên tính trải nghiệm nên các thành viên phải đảm bảo về mặt  UX , không chèn quảng cáo cũng như phải biết căn chỉnh theo cảm xúc người dùng.
4. dự án tuyệt đối không sử dụng gradient ( trừ trường hợp sự kiện ) , blur , stroke ( viền - bao gồm viền nút , viền nút bấm ), luôn đồng bộ về màu sắc của từng UI -> nôm na là khi di chuột vào 1 UI phải đồng bộ ánh sáng của UI hoặc không sử dụng ánh sáng hoàn toàn , đảm bảo màu sắc sẽ không bị trùng hoặc đồng bộ với 1 UI nào trên trình duyệt 
5. phần UI chúng ta có thể tham khảo về chrome , edge , brave , opera , vivaldi … đảm bảo sự quen thuộc nhất định đối với người dùng.
6.có một số quy chuẩn và tính năng nhất định cơ bản trên trình duyệt hãy giúp tôi bổ sung nó -> trình duyệt hiện đang bị thiếu rất nhiều tính năng cơ bản ( test lâu dài sẽ phát hiện ra thiếu ) , nếu bạn tìm ra được tính năng hữu ích hãy bổ sung vào trình duyệt.
7.đây là trình duyệt custom nên nếu bạn đang làm một chức năng nào đó hãy suy nghĩ đến việc người dùng có muốn tự custom chỗ này hay không ? , nếu có thì bạn hoàn toàn có thể thêm tính năng tự custom theo ý muốn - nhưng đối với những phần quan trọng tuyệt đối không được custom ( liên quan tới UI - UX , Security )
8.tuyệt đối không sử dụng icon bừa bãi , icon gradient , dấu - , dấu ; , dấu chấm tròn -> đây là theo hướng vibe AI ( đơn giản là tôi không thích nó )
9. bạn có thể thêm các animation nhẹ nhàng cho trình duyệt 
10. trước khi xóa 1 tính năng vui long tạo backup phần đó laị
11. bạn được gán 1 số ở trong browser\ĐÃ LÀM TỪNG THÀNH VIÊN -> hãy ghi log làm việc của bạn vào đúng số thứ tự 
10.trình duyệt đang có 1 tỷ lỗi bug chờ bạn , hãy tới đây :)

-> KHI CHẠY VIBECODE VUI LÒNG CHO AGENT ĐỌC \browser\Rule -> tôi đã làm sẵn bạn chỉ có cho agent đọc lấy quy chuẩn nhất định 
