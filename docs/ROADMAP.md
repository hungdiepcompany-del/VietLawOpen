# Lộ trình nghiệm thu

Đối chiếu [bảng nghiệm thu](ACCEPTANCE.md) và [thứ tự ghép nhánh](ARCHITECTURE.md). P1 và P2 dùng mẫu giả có thể tiến hành trước khi duyệt nguồn thật.

- [x] P0a. Khung Rust tạo trang danh mục tĩnh, kiểm thử dung lượng và ba liên kết. Có quy ước agent và công cụ UI.
- [x] P0b.1. [Đánh giá tĩnh 5 repo và chọn hướng xử lý cho P1](REUSE.md).
- [ ] P0b.2. Xác nhận quyền dùng nguồn thật, giấy phép nếu nhập mã, CI và giao diện theo docs/UI.md. P1 dùng mẫu tự tạo có thể bắt đầu ngay.
- [ ] P1. [Đã kiểm chứng bước nhập fixture và lịch sử in-memory](checkpoints/P1-synthetic.md); chưa đạt toàn bộ P1. Parser Rust và bộ dữ liệu mẫu đã duyệt. Đạt mọi ca trong docs/DATA.md trước khi nhập thật.
- [ ] P2. Tìm theo số hiệu, từ khóa có và không dấu, lọc thời điểm. Kiểm thử truy vấn không kết quả và tài liệu trùng tên.
- [ ] P3. Chạy thử cập nhật cloud mỗi giờ trong 24 giờ. Ghi số lượt, độ trễ, hạn mức và kết quả phục hồi.
- [ ] P4. Phát hành Firebase Spark sau kiểm tra chi phí, bảo mật, mobile và rollback.
- [ ] P5. Thử bản tin AI kèm nguồn. Khi tắt AI, tra cứu cơ bản vẫn hoạt động.

## Lane cập nhật 30/12
- [ ] P1 corpus đầu: toàn văn chính thức đã đối chiếu đủ, hồ sơ quyền/nguồn và tình trạng hiệu lực độc lập.
- [ ] P2: trang đọc tại hệ thống, search thật, menu 7 nhóm từ cùng corpus, không fake nội dung.
- [ ] P5 AI lane song song sau P1 corpus đầu: chạy worker Free thực, tóm tắt đúng version/anchor, quality gate; không phụ thuộc AI cho toàn văn.
