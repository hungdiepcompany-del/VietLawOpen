# Vận hành cloud

Hiện tại CI chỉ kiểm tra Rust trên push và pull request. firebase.json chỉ mô tả thư mục xuất bản. Cấu hình .firebaserc chọn vietlawopen. Chưa triển khai Hosting hoặc bật lịch chạy. Kiểm tra lại tài khoản, gói Spark và site trước khi phát hành.

## Luồng dự kiến

Xem [quy trình cloud](CLOUD.md). Kiểm tra mỗi giờ tạo ứng viên nội bộ. Công bố bản đã duyệt là bước riêng.

GitHub Actions là lịch chính dự kiến mỗi giờ trên runner chuẩn kho public, chạy ngắn để chuẩn bị bản dữ liệu phát hành, không cam kết đúng phút. Apps Script là phương án dự phòng chưa kích hoạt. Chống chạy chồng, giữ mốc đồng bộ và trạng thái từng nguồn ở vùng riêng lưu bền; kiểm tra thay đổi theo luồng từng trang/lô có giới hạn, chuyển bước ngay khi có kết quả trong ngân sách. Lưu mốc sau khi ghi thành công; xử lý cửa sổ thiếu khi lượt bị bỏ. Rust xây chỉ mục tĩnh khi có phiên bản dữ liệu đã duyệt. Không cần máy cá nhân bật, không giữ runner liên tục và không dùng dữ liệu riêng trên kho public.

- [ ] Thử nguồn giả lập với 304, 429, timeout, trùng và bản sửa muộn. Tôn trọng Retry-After, giới hạn số lần thử, giữ bản tốt gần nhất.
- [ ] Thử ngắt giữa chừng rồi chạy lại, xác nhận không nhân đôi. Sau hai chu kỳ lỗi hiển thị thời điểm cập nhật thành công gần nhất và cảnh báo dữ liệu cũ.
- [ ] Chỉ cho đọc dữ liệu công khai. Khóa ghi mặc định, kiểm tra từ chối ghi ẩn danh. Không đặt thông tin xác thực trong trình duyệt hoặc PR.
- [ ] Trước phát hành kiểm tra COST_POLICY.md, đúng project ID, Spark, bản build đúng SHA, phân quyền và bản Hosting để quay lại. Chỉ deploy Hosting khi đã được duyệt.
- [ ] Sau phát hành kiểm tra HTTPS, link, bàn phím và trang trên di động. Khi lỗi, ngừng xuất bản, khôi phục bản Hosting tốt đã ghi nhận, kiểm tra lại và ghi sự cố.
