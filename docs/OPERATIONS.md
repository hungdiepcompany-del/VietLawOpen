# Vận hành cloud

Hiện tại CI chỉ kiểm tra Rust trên push và pull request. firebase.json chỉ mô tả thư mục xuất bản. Cấu hình .firebaserc chọn vietlawopen. Chưa triển khai Hosting hoặc bật lịch chạy. Kiểm tra lại tài khoản, gói Spark và site trước khi phát hành.

## Luồng dự kiến

Xem [quy trình cloud](CLOUD.md). Kiểm tra mỗi giờ tạo ứng viên nội bộ. Công bố bản đã duyệt là bước riêng.

Apps Script trên cloud kiểm tra mỗi giờ, dùng khóa chống chạy chồng và mốc đồng bộ riêng từng nguồn. Chỉ xử lý thay đổi, chuyển bước ngay khi có kết quả. Lưu mốc sau khi ghi thành công. Rust xây chỉ mục tĩnh khi có phiên bản dữ liệu đã duyệt. Actions chỉ build và kiểm tra bản phát hành. Không cần máy cá nhân bật.

- [ ] Thử nguồn giả lập với 304, 429, timeout, trùng và bản sửa muộn. Tôn trọng Retry-After, giới hạn số lần thử, giữ bản tốt gần nhất.
- [ ] Thử ngắt giữa chừng rồi chạy lại, xác nhận không nhân đôi. Sau hai chu kỳ lỗi hiển thị thời điểm cập nhật thành công gần nhất và cảnh báo dữ liệu cũ.
- [ ] Chỉ cho đọc dữ liệu công khai. Khóa ghi mặc định, kiểm tra từ chối ghi ẩn danh. Không đặt thông tin xác thực trong trình duyệt hoặc PR.
- [ ] Trước phát hành kiểm tra COST_POLICY.md, đúng project ID, Spark, bản build đúng SHA, phân quyền và bản Hosting để quay lại. Chỉ deploy Hosting khi đã được duyệt.
- [ ] Sau phát hành kiểm tra HTTPS, link, bàn phím và trang trên di động. Khi lỗi, ngừng xuất bản, khôi phục bản Hosting tốt đã ghi nhận, kiểm tra lại và ghi sự cố.
