# VietLawOpen

Mục tiêu: tra cứu và đọc toàn văn pháp luật Việt Nam được kiểm chứng ngay trên VietLawOpen, tóm tắt AI theo chứng cứ, miễn phí và không cần tài khoản. Bản đầu là danh mục nguồn chính thức. Tìm kiếm nội bộ, cập nhật theo giờ và AI vẫn đang ở giai đoạn thiết kế.

## Chạy thử

Cài Rust stable (tối thiểu 1.88). Trên máy mới, chạy `cargo fetch --locked` một lần để lấy dependency đã ghim từ crates.io; build và test sau đó không cần mạng. Từ thư mục gốc chạy `cargo run --release --locked --offline`, sau đó mở `dist/index.html`. Không cần tài khoản cloud. Sửa trang trong `src/index.html`, không sửa đầu ra. Rust đóng gói HTML tĩnh khi build, trình duyệt không tải runtime hay font ngoài.

## Nhập thử P1 (không lấy văn bản thật)

Chạy `cargo run --locked --offline --example import_synthetic -- tests/fixtures/vbpl/history-v1.jsonl`. Kết quả in ra terminal; không lưu vào trang công khai. Tệp cố ý có 1 dòng sai và 1 dòng đến muộn nên mã thoát là 2. [Checkpoint P1](docs/checkpoints/P1-synthetic.md) ghi phạm vi, kết quả và phần còn lại.

## Tài liệu

Đọc [kiến trúc v1 và phân công](docs/ARCHITECTURE.md) trước khi triển khai. Áp dụng [tiêu chí nghiệm thu](docs/ACCEPTANCE.md) cho từng phase.

- [Quy trình agent](AGENTS.md) và [phiếu bàn giao](.github/pull_request_template.md)
- [Chi phí](COST_POLICY.md) và [vận hành](docs/OPERATIONS.md)
- [Nguồn và hiệu lực](docs/DATA.md)
- [Thiết kế](docs/UI.md)
- [Lộ trình nghiệm thu](docs/ROADMAP.md)

Bộ UI UX Pro Max trong .agents/skills giữ giấy phép riêng của Next Level Builder. Chủ dự án chưa chọn giấy phép cho mã mới. Không suy diễn quyền tái phân phối từ việc kho công khai.

[Toàn văn, nhóm đối tượng và AI](docs/CORPUS.md) · [AI worker Free](docs/AI-SUMMARY.md). Preview hiện tại chỉ là danh mục nguồn, chưa có corpus/tra cứu nội bộ.

### Bản đọc thử văn bản thật đầu tiên (nhánh riêng)

Chạy `cargo run --release --locked --offline --example build_reader -- /thu-muc-moi` để tạo 9 trang tĩnh độc lập. Đọc TT 02/2025/TT-VPCP ngay trong VietLawOpen, với 41 mục văn bản và phụ lục chữ chuẩn hóa, nguồn PDF, caveat và trạng thái chưa xác minh. Chưa có AI thật hoặc tra cứu toàn bộ kho. [Checkpoint](docs/checkpoints/FIRST-REAL-READER.md). Trang mặc định và Firebase live chưa thay đổi.

### Bản thử nghiệm 4 văn bản + tìm kiếm tại hệ thống

Cùng lệnh build_reader (thư mục mới) tạo 12 trang HTML, JS và JSON chỉ mục cùng nguồn. Có 4 văn bản chính thức đã đối chiếu, 7 nhóm chủ đề và tra cứu tại trình duyệt theo từ khóa/số hiệu/cơ quan/ngày ban hành. Không gửi truy vấn, chưa kết luận hiệu lực hiện thời hay có tóm tắt AI. Với preview tìm kiếm, dùng cấu hình riêng `firebase.reader-preview.json`, không thay live config. [Checkpoint](docs/checkpoints/MULTI-READER-SEARCH.md).
