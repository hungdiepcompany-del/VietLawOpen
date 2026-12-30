# Nghiệm thu theo phase

Mọi ngưỡng dưới đây là mục tiêu kiểm thử. Chỉ cập nhật [ROADMAP](ROADMAP.md) sau khi có bằng chứng. PASS khi đạt hết điều kiện bắt buộc. FAIL khi kết quả sai, PARTIAL khi mới đạt một phần, NOT RUN khi chưa chạy. Không dùng kết quả fixture để xác nhận nguồn thật.

| Mốc | Đầu vào | Điều kiện đạt | Bằng chứng cần lưu |
|---|---|---|---|
| P0a | Checkout sạch | Build Rust, 2 kiểm thử cơ sở, trang ≤ 20 KiB, 3 nguồn và CI xanh đúng SHA | URL run, số byte, lệnh |
| P0b.1 | 5 repo | Có commit, tệp đã đọc, tình trạng giấy phép và quyết định dùng lại | [REUSE](REUSE.md) |
| P0b.2 | Từng nguồn định dùng | Có phạm vi truy cập và công bố được xác minh. Nguồn không rõ bị tắt. CI xanh, đạt [UI](UI.md) trên 4 độ rộng | Bảng nguồn, URL điều khoản, ngày kiểm tra, ảnh và kết quả bàn phím |
| P1 | Kiểu v1 và fixture giả | Đạt mọi ca [DATA](DATA.md), [DATABASE](DATABASE.md), [VALIDITY](VALIDITY.md), kể cả A→B→A, thời điểm biết và lỗi cấu trúc. Nhập lại không trùng | Lệnh test, số phiên bản và Decision mong đợi so với thực tế |
| P2 | Snapshot P1 | Đạt bộ chuẩn [SEARCH](SEARCH.md), p95 mục tiêu, phân trang ổn định, không lỗi font, build hai lần giống nhau | Kết quả Rust và trình duyệt, thời gian, mã kiểm tra |
| P3 | P0b.2, P1 và quyền cloud phù hợp | Mô phỏng 304, 429, 403, 5xx, mất lease, chạy trùng, reset quota. Thử cloud 24 giờ, đối chiếu đủ 24 cửa sổ, ghi lần chậm hoặc bù, không mất bản và không trùng. Không phát sinh phí | Nhật ký rút gọn, quota trước sau, chứng cứ phục hồi và tắt lịch |
| P4 | P2, P3 và duyệt phát hành | Kiểm tra đúng project, Spark, IAM và cấm ghi ẩn danh nếu dùng DB. Kiểm tra HTTPS, CSP, liên kết, bàn phím, 4 độ rộng, cảnh báo bản cũ. Diễn tập khôi phục thành công trước phát hành | SHA, release_id, URL, số đo tải lạnh, ảnh, release trước và kết quả rollback |
| P5 | P4 và gói AI miễn phí đã xác nhận | Thử 20 tình huống gồm thiếu căn cứ, nguồn mâu thuẫn và chỉ thị nhúng. Mọi nhận định được giữ có căn cứ đúng đã đối chiếu, từ chối khi thiếu. Tắt AI vẫn đạt P2 | Bảng đối chiếu nhận định với điều khoản, kết quả tắt AI và chi phí |

## Mẫu báo cáo PR

- Phase, nhánh, SHA, người phụ trách và phạm vi thay đổi
- Phiên bản fixture hoặc release, múi giờ, môi trường, lệnh tái hiện
- Từng ca gồm đầu vào, kỳ vọng, kết quả, trạng thái và liên kết bằng chứng đã loại thông tin riêng
- Chi phí, giới hạn còn lại, lỗi tồn đọng, cách khôi phục và tác vụ đủ điều kiện tiếp theo

Cho phép thử song song bằng dữ liệu giả. Không đánh dấu P3 khi chỉ có mô phỏng hoặc P4 khi mới build. Nếu chưa duyệt phát hành, ghi PARTIAL và tiếp tục kiểm thử độc lập.

Toàn văn/AI/menu: kiểm scope quyền, SHA PDF, đủ điều/phụ lục trước khi gọi full text, giữ URL gốc và ngày chính xác. Cùng release ID/index/document/summary; no redirect bắt buộc, tag đối tượng anchor+quote+rationale, empty state và responsive. AI thực có receipt/model/prompt hash/phiên bản, từng ý có quote chính xác và kiểm ngữ nghĩa; Free proof quota actual, atomic reserve, hết quota giữ toàn văn. Fixture không chứng minh AI đã chạy hoặc legal status.
