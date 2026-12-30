# Dữ liệu v1 · Nguồn, phiên bản và cơ sở dữ liệu

MVP dùng JSON Lines UTF-8 cho dữ liệu công khai đã duyệt và chỉ mục tĩnh để đọc. Firestore là lựa chọn cho hàng đợi nội bộ P3 nếu đã kiểm tra gói và quyền. Không cần Firestore để chạy P1–P2. Không lưu toàn văn trực tiếp trong hàng đợi.

## Mô hình logic

| Thực thể | Khóa và trường bắt buộc |
|---|---|
| Source | source_id, host, policy_url, permission_scope, reviewed_at, enabled |
| Document | doc_key = source_id + dấu hai chấm + external_id, number_raw, issuer, kind, title, canonical_url |
| Version | doc_key, version_id, observed_at, issued_on, effective_on, content_ref, fingerprint, review_state |
| Provision | doc_key, version_id, scope_id, parent_scope, label_raw, text, source_anchor |
| Event | event_id, target_doc, target_scope, action, start_on, end_exclusive, basis_doc, basis_scope, evidence_url, known_at, verified |
| Snapshot | release_id, schema_version, checked_through, published_at, danh sách phiên bản được duyệt |

Khóa ngoài phải tồn tại trước khi xuất bản. ID bên ngoài là chuỗi, giữ số 0 đầu. Mã hóa an toàn khi dùng trong đường dẫn, cấm phân đoạn cha. Hai nguồn cùng số hiệu chỉ liên kết sau đối chiếu thủ công. Dùng scope_id ổn định, không tự ghép điều khoản chỉ vì số thứ tự giống nhau.

Ngày pháp lý dùng YYYY-MM-DD theo lịch Việt Nam. Thời điểm hệ thống dùng RFC 3339 UTC. Ngày thiếu là null, không thay bằng ngày lấy. Lưu nguyên bản riêng nếu được phép. Với phiên bản đã duyệt, phải có căn cứ nguồn và thông tin quyền công bố cho từng loại nội dung.

## Mẫu ứng viên tổng hợp, không phải văn bản thật

```json
{"schema_version":1,"source_id":"demo","external_id":"001","number_raw":"01/TEST","issuer":"Cơ quan giả lập","kind":"demo","title":"Điều kiện thử nghiệm","canonical_url":"https://example.invalid/001","issued_on":"2026-01-02","effective_on":null,"observed_at":"2026-01-03T00:00:00Z","provisions":[{"scope_id":"d1","parent_scope":null,"label_raw":"Điều 1","text":"Nội dung mẫu","source_anchor":"d1"}]}
```

Kỳ vọng demo:001, một phiên bản pending, trạng thái unknown. Chạy lại sau một giờ vẫn một phiên bản. Thay nội dung Điều 1 thì có hai phiên bản, chưa có bản nào được công bố. Chặn source_id demo ở bản production.

## Ghi và đọc

Chuẩn hóa Unicode NFC và xuống dòng LF, sắp khóa JSON ổn định, giữ thứ tự điều khoản. Tính fingerprint SHA-256 trên nội dung và thuộc tính pháp lý kể cả quan hệ, loại observed_at và metadata vận hành. So với bản liền trước. A → B → A phải có ba mốc. Dùng version_id tăng dần trong từng doc_key, chống nhập lại cùng mã lô. Bản đến trễ vào hàng đối chiếu, không thay đầu lịch sử tự động.

Nếu bật Firestore, dùng đường dẫn riêng sau.

| Collection / ID | Dữ liệu và truy vấn |
|---|---|
| sources/{id} | cursor, last_checked, lease_until, last_success. Đọc theo ID |
| batches/{id} | source_id, window, status, attempts, next_retry_at. Chỉ mục status + next_retry_at |
| candidates/{id} | batch_id, doc_key, fingerprint, review_state, source_url. Chỉ mục review_state + doc_key |
| releases/{id} | commit, manifest_digest, previous_id, published_at. Đọc theo ID |

Transaction kiểm tra lease và cursor trước khi chốt lô. ID ứng viên xác định theo lô, doc_key và fingerprint. Không lưu khóa hoặc toàn văn trong log. Chặn mọi đọc ghi client, kiểm thử bằng emulator. Tài khoản dịch vụ phải bị giới hạn riêng qua IAM. Chỉ cấp quyền cần thiết cho luồng ghi, không cấp quyền deploy. Không xóa căn cứ đã công bố khi dọn hàng đợi. Thay schema bằng snapshot mới, thử đọc lại và rollback trước khi chuyển.
