# VietLawOpen

Mục tiêu: tra cứu và đọc toàn văn pháp luật Việt Nam được kiểm chứng ngay trên VietLawOpen, tóm tắt AI theo chứng cứ, miễn phí và không cần tài khoản. Bản thử trên nhánh phát triển có 15 văn bản chính thức được đối chiếu, đọc toàn văn và tìm kiếm tại trình duyệt. Thu thập theo giờ và AI thật chưa được bật.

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

### Bản đọc thử 8 văn bản đã đối chiếu (nhánh phát triển)

Cùng ví dụ `build_reader` xuất 16 trang HTML và 2 tệp tìm kiếm cùng nguồn, 77 mục văn bản theo 7 nhóm. Có văn bản của Khánh Hòa với giới hạn địa phương hiển thị rõ; văn bản lao động có ngày bắt đầu ghi trong bản gốc 01/03/2027, chưa xác minh hiệu lực hiện tại. [Checkpoint 8 nguồn](docs/checkpoints/EIGHT-READER-PROVINCIAL.md), [biên nhận preview 4 nguồn đã triển khai](docs/checkpoints/MULTI-READER-PREVIEW-DEPLOYED.md) và [ứng viên tóm tắt AI duy nhất, chưa bật](docs/checkpoints/FIRST-AI-SECTION-CANDIDATE.md). Chưa có kết quả AI thật, chưa triển khai bản 8 nguồn lên Firebase, chưa xác minh hiệu lực hiện tại. Không suy diễn từ ngày ban hành hoặc thời điểm được ghi trong văn bản.

### Bản 9 văn bản (nhánh phát triển)

Thêm TT47/2019/TT-BTC đầy đủ biểu phí và ghi chú văn bản gốc về đăng ký doanh nghiệp, không suy ra phí hiện hành hay phí hộ kinh doanh. 89 mục văn bản và 32 quan hệ nguồn có giới hạn rõ. [Checkpoint](docs/checkpoints/TT47-NINE-READER.md). Không có kết quả AI thật được công bố; không tự động thu thập hay triển khai.

### Bản 11 văn bản đã đối chiếu (nhánh phát triển)

Cùng lệnh `build_reader` xuất 22 tệp tĩnh, 127 mục văn bản và 7 nhóm đối tượng. NĐ 301/2026/NĐ-CP có toàn văn chính và phụ lục mẫu trống từ hai PDF chính thức; kết quả tìm kiếm chỉ đến đúng PDF và trang của từng mục. Ngày bắt đầu ghi trong nguồn và các quy định chuyển tiếp được giữ riêng. Chưa xác minh hiệu lực hiện thời, chưa có AI thật hoặc triển khai bản 11 nguồn. [Checkpoint hai thành phần](docs/checkpoints/ND301-ELEVEN-BUNDLE-READER.md).

Trên bản đọc 11 văn bản, mục lục tách văn bản chính/phụ lục và điều hướng trong tài liệu dài thuận tiện hơn. NĐ301 có thêm 20 mục chứng cứ sửa đổi/chuyển tiếp liên kết đúng hồ sơ nguồn, không phải kết luận hiệu lực. [Checkpoint UX và quan hệ nguồn](docs/checkpoints/ND301-MOBILE-RELATION-UX.md).

### Bản 12 văn bản đã đối chiếu (nhánh phát triển)

Thêm toàn văn nguyên gốc năm 2014 của Luật Hôn nhân và gia đình 52/2014/QH13: 133 điều, 43 trang nguồn và 151 mục/tiêu đề. Bản đọc lịch sử có liên kết tới hồ sơ văn bản sửa đổi/hợp nhất năm 2025 và chú thích hai phần chữ được Công báo đối chiếu bổ sung. 12 văn bản, 278 mục gốc, 7 nhóm đối tượng; chưa xác minh hiệu lực hiện hành. [Checkpoint nguồn và đối chiếu độc lập](docs/checkpoints/L52-ORIGINAL-TWELVE-DOCUMENT-READER.md). Preview 11 nguồn trước đó vẫn giữ nguyên.

### Bản 14 văn bản đã đối chiếu (nhánh phát triển)

Thêm toàn văn gốc NQ21/2024/NQ-HĐND và NQ35/2026/NQ-HĐND về lệ phí giấy phép xây dựng tại Huế, 5 trang nguồn và 16 mục. Đọc riêng phạm vi sửa đổi cơ quan thu và tên địa bàn từ mốc ghi trong hồ sơ 01/09/2026, không suy ra lệ phí hiện hành hoặc áp dụng trên toàn quốc. 14 văn bản, 294 mục, 7 nhóm, chưa xác minh hiệu lực hiện hành và chưa triển khai bản mới. [Checkpoint và nguồn chính thức](docs/checkpoints/HUE21-HUE35-FOURTEEN-READER.md).

### Bản 15 văn bản đã đối chiếu (nhánh phát triển)

Thêm toàn văn hợp nhất Luật Hôn nhân và gia đình 121/VBHN-VPQH xác thực 27/08/2025: 133 điều, 3 chú thích, đủ 40 trang, gồm trang cuối đọc từ bản quét. Giữ riêng bản gốc 2014 và liên kết chính xác sửa cụm từ tại khoản 3 Điều 123 theo Luật 81/2025/QH15 từ mốc 01/07/2025. Không đặt ngày hiệu lực riêng cho bản hợp nhất, không kết luận hiệu lực hiện tại. 15 văn bản, 450 mục, 7 nhóm, chưa triển khai bản mới. [Checkpoint](docs/checkpoints/VBHN121-LAW81-FIFTEEN-READER.md).

### Biên nhận thay đổi nguồn ngoại tuyến

Chạy riêng `cargo run --locked --offline --example source_queue -- /duong-dan-rieng/receipts.json` với metadata đã đối chiếu và bằng chứng PDF; đọc kết quả so sánh ở stdout, không nhập tự động vào kho. Hỗ trợ đúng từng hồ sơ Huế đã kiểm chứng; NĐ301 nhiều PDF vẫn chờ định dạng đầy đủ. [CLI và kiểm tra](docs/checkpoints/SOURCE-QUEUE-CLI.md), [quyền nguồn và hạn mức](docs/checkpoints/SOURCE-PERMISSION-RATE-POLICY.md). Chưa bật nguồn thu thập định kỳ, quyền RSS/ASMX còn phải xác minh.

### So sánh riêng nguồn hai PDF của NĐ301

Công cụ ngoại tuyến v2 `cargo run --locked --offline --example source_bundle_queue -- /duong-dan-rieng/nd301-comparison.json` dùng biên nhận cả văn bản chính **và** phụ lục của nguồn đã được duyệt, đối chiếu đúng bản ghim riêng từng PDF; kết quả chỉ là bằng chứng so sánh, không xác nhận hiệu lực hay tự nhập phiên bản mới. V1 vẫn không nhận nguồn nhiều PDF, không mở thu thập tự động. [Checkpoint NĐ301 v2](docs/checkpoints/ND301-V2-MANUAL-QUEUE.md).


### Bộ lọc loại văn bản và trang danh mục nhẹ hơn

Bản phát triển thêm loại văn bản từ metadata đã duyệt (Luật, Nghị quyết, Nghị định, Thông tư, Văn bản hợp nhất), kết hợp với từ khóa, cơ quan và ngày ban hành. Trang đầu đủ 15 văn bản/450 mục/7 nhóm còn 18.739 byte HTML trước nén; chưa xác minh hiệu lực hiện hành. [Checkpoint bộ lọc](docs/checkpoints/P2-SEARCH-DOCUMENT-KIND.md) · [Checkpoint dung lượng và tích hợp](docs/checkpoints/CATALOG-INITIAL-HTML-BUDGET.md). Chưa triển khai bản mới, AI và thu thập tự động vẫn tắt.
