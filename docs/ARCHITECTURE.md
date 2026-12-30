# VietLawOpen · Kiến trúc v1

Đây là thiết kế mục tiêu. Mốc 12cb7ae chỉ tạo trang liên kết tĩnh. Xem [nghiệm thu](ACCEPTANCE.md) để phân biệt chức năng dự kiến với kết quả đã kiểm chứng. [Chính sách chi phí](../COST_POLICY.md) áp dụng cho mọi phương án.

## Ranh giới thực thi

1. GitHub Actions trên runner chuẩn kho public là lịch chính dự kiến: mỗi giờ chạy một lượt Rust giới hạn để kiểm tra nguồn đã duyệt, phục vụ chuẩn bị bản dữ liệu phát hành và ghi nhận thay đổi trong vùng riêng. Apps Script chỉ là phương án dự phòng chưa bật. [Vận hành](CLOUD.md) quy định đường chuyển dữ liệu sang bản công bố.
2. Rust stable edition 2024 chạy khi build trên CI. Không cần máy chủ Rust thường trực. Dữ liệu đầu vào cố định theo commit, không gọi mạng trong build. Đầu ra công khai chỉ nằm trong dist.
3. Firebase Hosting Spark phục vụ HTML, CSS, chỉ mục và trang chi tiết. Trình duyệt đọc bản tĩnh, không truy vấn từng dòng Firestore. Trang nguồn và đường dẫn chi tiết hoạt động khi JavaScript bị tắt.
4. AI tùy chọn sau P4, chỉ tạo bản nháp. Thiếu AI không chặn tìm kiếm, kiểm chứng hay phát hành.

## Giao diện Rust cần triển khai

| Tệp dự kiến | Hợp đồng | Khi lỗi |
|---|---|---|
| src/model.rs | Các kiểu trong [mô hình dữ liệu](DATABASE.md), schema_version = 1 | Từ chối phiên bản không hỗ trợ |
| src/vbpl.rs | parse(raw, source_meta) → Result<Candidate, ParseError> | Thiếu ID hoặc cấu trúc đổi thì cách ly, không tạo bản rỗng |
| src/history.rs | ingest(previous, candidate) → Unchanged, Appended hoặc Conflict | Không thay bản đã duyệt khi xung đột |
| src/validity.rs | resolve(history, scope, on_date, known_at) → Decision | Trả lý do và căn cứ theo [quy tắc hiệu lực](VALIDITY.md) |
| src/search.rs | build_index(snapshot) và search(index, query) → danh sách Hit | Áp dụng [quy tắc tìm kiếm](SEARCH.md) |
| src/main.rs | Ghép dữ liệu đã duyệt, xuất HTML và manifest | Dừng build nếu thiếu tệp, sai liên kết hoặc lẫn dữ liệu riêng |

src/lib.rs xuất các mô-đun. Giữ một crate đến khi có nhu cầu tách. Không đưa SDK cloud vào lõi. Ngày, đồng hồ và nguồn nhập là tham số để kiểm thử lặp lại. Nếu thêm crate, cập nhật Cargo.lock và chứng minh build offline trong checkout sạch bằng nguồn dependency đã duyệt hoặc điều chỉnh CI có kiểm soát trước khi merge. Không giả định runner có cache.

## Phát hành nhất quán

Tạo thư mục tạm mới, kiểm tra rồi mới đưa vào dist. release_id là mã phiên bản bất biến gắn với commit đầu vào và phiên bản bộ tạo. Manifest chứa schema_version, release_id, published_at, checked_through theo nguồn, số tài liệu, đường dẫn, kích thước và SHA-256 từng tệp dữ liệu. Lấy thời gian từ metadata phát hành cố định. Hai lần build cùng đầu vào phải cho cùng danh sách mã kiểm tra.

Dùng /r/{release_id}/ cho chỉ mục và nội dung. Trang đầu trỏ đúng một release. Giữ phiên bản liền trước nếu đủ quota. Thiếu tệp thì báo phiên bản không còn khả dụng, mời tải lại, không ghép các phiên bản. Cấm đưa dữ liệu thô, tệp .env hay nhật ký vào dist.

## Phân công khi triển khai song song

| Người phụ trách | Tệp sở hữu | Điều kiện bắt đầu |
|---|---|---|
| Điều phối | src/model.rs, src/lib.rs, Cargo.*, CI, cấu hình Firebase | Chốt kiểu v1 và mẫu chuẩn trước khi ghép nhánh |
| Luna | tests/fixtures/vbpl, danh sách nguồn | Tạo mẫu giả theo DATABASE |
| Terra | src/vbpl.rs, src/history.rs | Dùng mẫu và kiểu v1 |
| Sol | src/validity.rs, tests/validity.rs | Dùng cùng mẫu, không cần đợi parser |
| Tìm kiếm | src/search.rs, tests/search.rs | Snapshot giả đã thống nhất |
| UI | src/index.html, web/ | Mẫu Hit, [UI](UI.md) và UI UX Pro Max |
| Cloud | cloud/, tests/cloud/ | Mô phỏng ngay. Nguồn thật cần P0b.2 |

Mỗi nhánh xuất phát từ cùng SHA hợp đồng. Đổi kiểu phải có PR hợp đồng trước, kèm mẫu cũ và mới, chiến lược đọc lại hoặc build lại. Ghép theo thứ tự kiểu và mẫu → parser và hiệu lực → chỉ mục và UI → kiểm thử đầu cuối. Cloud thử riêng đến khi định dạng trao đổi đạt. Không dùng tên agent để suy ra quyền truy cập.

## Đích sản phẩm cập nhật
Trang detail trên hệ thống gồm toàn văn đã duyệt, menu nhóm đối tượng từ cùng corpus, tìm kiếm và AI tóm tắt từng phiên bản có chứng cứ. Link gốc dùng xác minh, không chuyển người dùng ra ngoài để đọc bắt buộc. [Hợp đồng CORPUS](CORPUS.md) mô tả mô-đun Rust corpus/document_view/audience/summary/summary_worker. Chỉ publish release bất biến có nội dung/rights đủ, no demo trong dist.
