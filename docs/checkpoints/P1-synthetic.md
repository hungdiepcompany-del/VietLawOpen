# Checkpoint P1 · Nhập mẫu tổng hợp và giữ lịch sử

**Trạng thái: PARTIAL cho P1.** Không thu thập hoặc xuất bản dữ liệu luật. Nhánh cơ sở kiến trúc: 8ddcc3a959089dd0950f9102b36821cb632249c4. Không triển khai Firebase, không mở lịch, không cấp quyền cloud.

## Đã triển khai

| Phạm vi | Tệp | Bằng chứng |
|---|---|---|
| Bộ mẫu và bảng kết quả độc lập | tests/fixtures/vbpl, tests/p1_oracle.rs | So kết quả sau cả 8 dòng, trùng ID và trùng số hiệu ở hai ID khác nhau, thiếu ngày, nội dung A → B → A |
| Adapter JSONL chuẩn hóa v1 cho mẫu tự tạo (không phải HTML/XML VBPL thật) | src/model.rs, src/vbpl.rs | Chỉ nhận demo + URL example.invalid khớp ID; kiểm tra trường, ngày, khóa trùng, quan hệ, NFC/LF, fingerprint SHA-256 không chứa thời điểm quan sát. Giữ nguyên chuỗi hiển thị |
| Lịch sử trong bộ nhớ | src/history.rs | Lưu 3+1 phiên bản, quan sát mới không đổi cập nhật watermark; cách ly mẫu đến muộn hay mâu thuẫn cùng thời điểm; chạy lại cùng lô không nhân đôi. Chưa có lưu bền |
| Lệnh nhập thử | examples/import_synthetic.rs | 8 dòng: 2 tài liệu, 4 phiên bản, 1 đến muộn cách ly, 1 từ chối, 0 công bố. Mã thoát 2 là dự kiến; input hợp lệ hoàn toàn trả 0 |
| Tách bản mẫu khỏi Hosting | src/main.rs, CI | Bộ nhập không ghi tệp; build không đọc fixtures. Dừng nếu dist có tệp ngoài danh sách thay vì xóa. Bản tĩnh chỉ có index.html, 2.697 byte (SHA-256 8d4bd04e56df78dee85f5c19505c791496a97db961833f1b61e081fea4d2c955) |

## Tái hiện

```sh
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
cargo run --locked --offline --example import_synthetic -- tests/fixtures/vbpl/history-v1.jsonl
# Riêng lệnh ví dụ trên trả 2 do fixture cố ý có hai ca bất thường.
cargo run --release --locked --offline
```

Lần chuẩn bị cache (crates.io) cần mạng; các bước kiểm thử, nhập và tạo trang chạy offline. Không tải code từ nguồn luật. Dependency trực tiếp đã khóa: [serde](https://github.com/serde-rs/serde) và [serde_json](https://github.com/serde-rs/json) để đọc JSON không mơ hồ, [sha2](https://github.com/RustCrypto/hashes) để nhận diện phiên bản (cả ba MIT hoặc Apache-2.0); [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) cho NFC ((MIT hoặc Apache-2.0) và Unicode-3.0). Không vendoring hoặc phân phối crate trong HTML công khai. Cargo.lock ghi phiên bản và checksum.

## Việc giao tiếp theo

1. Không viết lại fixture/adapter/history đã đạt. P1 còn các kiểu sự kiện và bộ phân giải hiệu lực ở src/validity.rs theo docs/VALIDITY.md, dùng on_date và known_at, không tự nhận còn hiệu lực theo ngày. Tách ca kiểm thử vào tests/validity.rs. Thiếu căn cứ: “Chưa xác minh”.
2. Giữ demo ngoài production. Adapter nguồn thực chỉ bắt đầu sau khi có quyền truy cập/lưu/công bố được chứng minh riêng; P0b.2 vẫn mở. Không coi fixture, CI hoặc đường dẫn đến trang chính thức là quyền sao chép văn bản.
3. Sau hợp đồng Decision/snapshot, mở lane P2 tìm kiếm và UI; chưa bật scheduler chính GitHub Actions hoặc phương án Apps Script dự phòng. Kiểm tra refs và PR trước khi nhận lane để không ghi đè công việc khác.
