# Tìm kiếm tiếng Việt v1

Rust tạo chỉ mục khi build và cung cấp hàm tham chiếu để kiểm thử. Trình duyệt chạy mô-đun JavaScript nhỏ tải khi người dùng tìm lần đầu. So khớp kết quả với Rust bằng cùng bộ truy vấn. Chỉ xem xét Wasm khi đo được lợi ích. Trước khi bật mã trình duyệt, kiểm tra CSP trong firebase.json, chỉ cho phép script và fetch dữ liệu cùng nguồn. Không dùng inline script hay eval.

## Đầu vào và xếp hạng

1. Query gồm q, on_date, issuer, kind, status, cursor, release_id. Cắt khoảng trắng, giới hạn 200 ký tự và 12 từ, báo khi vượt. Nếu trống và không lọc, hiện hướng dẫn. Bộ lọc kết hợp AND.
2. Giữ chuỗi gốc để hiển thị. Khóa thứ nhất dùng NFC, chữ thường, gộp khoảng trắng. Khóa thứ hai dùng NFD, bỏ dấu kết hợp và đổi đ thành d. Với số hiệu giữ số 0 đầu, dấu / và -, bỏ khoảng trắng quanh hai dấu. Không trộn số hiệu với từ khóa thông thường.
3. Lập bản đồ số hiệu → danh sách ID và chỉ mục đảo từ → danh sách ID, trường, vị trí. Chia theo tiền tố chuẩn hóa, manifest ánh xạ tiền tố đến tệp. Cắt shard lớn hơn 128 KiB trước nén thành các phần nhỏ. Ưu tiên số hiệu và tiêu đề, chỉ tìm toàn văn nếu được phép.
4. Với truy vấn từ khóa, giao danh sách từ hiếm trước. Áp dụng bộ lọc và [hiệu lực](VALIDITY.md) theo đúng phiên bản trước khi phân trang. Không loại unknown trừ khi bộ lọc yêu cầu trạng thái cụ thể. Nếu thiếu lịch sử, thông báo giới hạn.
5. Chọn một hạng tốt nhất cho mỗi tài liệu theo thứ tự số hiệu khớp toàn bộ → tiêu đề nguyên cụm có dấu → nguyên cụm bỏ dấu → đủ từ trong tiêu đề → đủ từ trong nội dung. Cùng hạng ưu tiên nhiều từ giữ dấu khớp hơn, rồi ngày ban hành giảm dần, null cuối, cuối cùng doc_key tăng dần. Không dùng độ mới thay thế hiệu lực.
6. Trả 20 Hit mỗi trang gồm doc_key, version_id, number_raw, title, snippet, decision, canonical_url và release_id. Cursor chứa khóa sắp xếp cuối cùng và định danh truy vấn. Đổi release hoặc bộ lọc thì đặt lại. Render bằng textContent, không đưa HTML từ nguồn vào trang.

## Kiểm thử bắt buộc

- 01/TEST khớp cả hai cơ quan có cùng số, không nhầm 101/TEST. Lọc cơ quan chỉ còn một.
- “điều kiện”, “DIEU KIEN” và NFD cho cùng tập kết quả. Từ khớp đúng dấu đứng trước khi có lựa chọn.
- Dùng 41 bản cùng tên để kiểm tra phân trang 20, 20, 1 không lặp. Thử từ không có kết quả, truy vấn quá dài, mất shard và đổi phiên bản giữa hai trang.
- Bộ chuẩn ít nhất 20 truy vấn có đáp án độc lập, lưu thứ tự mong đợi cho 5 kết quả đầu hoặc ít hơn nếu không đủ. Rust và trình duyệt phải trùng toàn bộ. Đo p95 với 1.000 tài liệu giả, 100 truy vấn sau khi tải shard. Mục tiêu ≤ 200 ms, báo riêng lần tải lạnh, số byte và thiết bị.
