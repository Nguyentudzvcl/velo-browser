# Hướng dẫn làm chung & đồng bộ code (Velo Browser)

Repo chính thức: `https://github.com/Nguyentudzvcl/velo-browser`

## 1. Thiết lập lần đầu (người làm chung)
1. Chấp nhận lời mời cộng tác tại: `https://github.com/Nguyentudzvcl/velo-browser/invitations`
2. Cài sẵn **Git** và **Rust** (Windows cần thêm Visual Studio C++ Build Tools).
3. Tải repo về máy và kiểm tra build:
   ```powershell
   git clone https://github.com/Nguyentudzvcl/velo-browser.git
   cd velo-browser
   cargo test
   ```
4. Đọc `Rule/Main.md` và `ĐÃ LÀM TỪNG THÀNH VIÊN/read.txt`:
   - `Nguyentudzvcl`: **member1** (ghi log vào `ĐÃ LÀM TỪNG THÀNH VIÊN/member1.txt`)
   - `hapboitien2008`: **member2** (ghi log vào `ĐÃ LÀM TỪNG THÀNH VIÊN/member2.txt`)

## 2. Đồng bộ hằng ngày (chỉ dùng 1 lệnh)
- **Kiểm tra xem trên GitHub có code mới không:**
  ```powershell
  .\scripts\sync.ps1 status
  ```
- **Trước khi bắt đầu sửa code (kéo code mới nhất về):**
  ```powershell
  .\scripts\sync.ps1 pull
  ```
- **Sau khi sửa xong (tự chạy `cargo test`, commit, kéo cập nhật và đẩy lên GitHub):**
  ```powershell
  .\scripts\sync.ps1 push -Message "member2: mo ta ngan gon thay doi"
  ```

## 3. Quy tắc tránh xung đột (conflict)
- Luôn chạy `.\scripts\sync.ps1 pull` trước khi bắt đầu phiên làm việc.
- Chia rõ khu vực sửa khi làm song song (ví dụ 1 người sửa `src/ui/`, 1 người sửa `src/shield/` hoặc `src/core/`).
- Không sửa hoặc xóa nhánh `main` cưỡng bức (`force-push` và xóa `main` đã được khóa bảo vệ trên GitHub).
- Các thư mục `target/`, `Backup/`, `github/` đã được `.gitignore` chặn sẵn — mỗi máy tự giữ bản build và backup riêng.
