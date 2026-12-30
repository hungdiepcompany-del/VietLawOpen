# P0b — Quyết định dùng lại mã nguồn

Ngày 30/12/2026, kiểm tra tĩnh trên nền VietLawOpen feffdb7. Chưa chạy các repo, chưa nhập mã hoặc dữ liệu. Các liên kết dưới đây cố định theo commit. Giấy phép mã và quyền sử dụng dữ liệu phải kiểm tra riêng.

| Mã đã đọc | Nhận xét | Quyết định |
|---|---|---|
| [trtkiet/ViLeXa](https://github.com/trtkiet/ViLeXa/blob/96a3e3f754a2f04d9bfbe048f679b482391fc8c3/law_crawler/main.py) · [README](https://github.com/trtkiet/ViLeXa/blob/96a3e3f754a2f04d9bfbe048f679b482391fc8c3/README.md) · [LICENSE](https://github.com/trtkiet/ViLeXa/blob/96a3e3f754a2f04d9bfbe048f679b482391fc8c3/LICENSE) | Bỏ qua tệp đã tồn tại và văn bản bị đánh dấu hết hiệu lực. LICENSE ghi MIT sửa đổi, nhắc tới gist. | Tham khảo phân trang VBPL. Kiểm tra lại ID cũ, giữ bản hết hiệu lực. Xác minh phạm vi giấy phép trước khi sao chép. |
| [lehthai22072005-collab/Tool_ver2](https://github.com/lehthai22072005-collab/Tool_ver2/blob/216fbdc459d4bd2e2e7a576e70d531fd7ab233cb/pipeline.py) · [README](https://github.com/lehthai22072005-collab/Tool_ver2/blob/216fbdc459d4bd2e2e7a576e70d531fd7ab233cb/README.md) | Có chế độ tương tác và hàm run_single_url. README tách thuộc tính và lược đồ. Chưa tìm thấy LICENSE ở gốc. | Chỉ tham khảo cách tách quan hệ. Không nhập mã hoặc tập dữ liệu. |
| [mikeethanh/Vietnamese-Legal-Chatbot-RAG-System](https://github.com/mikeethanh/Vietnamese-Legal-Chatbot-RAG-System/blob/9bc927bdcac55ee1f57de90608c21d7156b3fe36/backend/src/search.py) · [README](https://github.com/mikeethanh/Vietnamese-Legal-Chatbot-RAG-System/blob/9bc927bdcac55ee1f57de90608c21d7156b3fe36/README.md) · [LICENSE](https://github.com/mikeethanh/Vietnamese-Legal-Chatbot-RAG-System/blob/9bc927bdcac55ee1f57de90608c21d7156b3fe36/LICENSE) | Có BM25 và tìm kiếm vector. MIT. | P2 đo độ chính xác từ khóa trước. P5 mới đánh giá tìm kiếm vector nếu có lợi và không phát sinh phí. |
| [pipeworx-io/mcp-vietnam-law](https://github.com/pipeworx-io/mcp-vietnam-law/blob/c2f662dc805f7d7cc52a0f230c53aa53bc18b5f7/lib/index.js) · [README](https://github.com/pipeworx-io/mcp-vietnam-law/blob/c2f662dc805f7d7cc52a0f230c53aa53bc18b5f7/README.md) · [LICENSE](https://github.com/pipeworx-io/mcp-vietnam-law/blob/c2f662dc805f7d7cc52a0f230c53aa53bc18b5f7/LICENSE) | Thư viện Node gọi gateway Pipeworx. MIT. README xác nhận không theo dõi đầy đủ bãi bỏ, thay thế, sửa đổi. | Không phụ thuộc gateway. Ngày có hiệu lực đã qua chưa đủ để xác nhận còn hiệu lực. |
| [dige04/legal-crawler](https://github.com/dige04/legal-crawler/blob/4f327aee30103f11d181eb88a7259e738d0bdfb9/processors/html_parser.py) · [README](https://github.com/dige04/legal-crawler/blob/4f327aee30103f11d181eb88a7259e738d0bdfb9/README.md) | Tách chương, điều từ HTML LuatVietnam. Chưa tìm thấy LICENSE ở gốc. | Chỉ tham khảo cấu trúc. Không lấy HTML, dữ liệu hay sao chép parser. |

## P1 — Bắt đầu bằng dữ liệu giả lập

Ưu tiên VBPL. Viết mô-đun Rust độc lập, dùng mẫu tự tạo, không gọi mạng trong test. Có thể làm phần này trong khi kiểm tra quyền truy cập nguồn. Đọc DATA.md trước khi đặt trường.

- [ ] Agent dữ liệu tạo tests/fixtures/vbpl với hai bản cùng ID, một bản trùng hoàn toàn, một văn bản khác trùng số hiệu và một bản thiếu ngày. Ghi đầu ra mong đợi. Không dùng thông tin cá nhân.
- [ ] Agent Rust tạo src/lib.rs và src/vbpl.rs. Khóa tài liệu gồm nguồn và ID. Tách phiên bản theo nội dung và thuộc tính pháp lý, loại thời điểm lấy khỏi phép so sánh. Tách ngày ban hành, ngày áp dụng và ngày quan sát. Lưu nguyên văn số hiệu.
- [ ] Agent kiểm thử tạo tests/vbpl.rs. Nhập lặp không sinh bản mới. Đổi trạng thái cùng ID tạo bản mới, truy vấn quá khứ giữ kết quả cũ. Không gộp hai ID cùng số hiệu. Thiếu chứng cứ trả “Chưa xác minh”. Sửa một điều không làm hết hiệu lực cả văn bản.
- [ ] Agent tìm kiếm P2 dùng đầu ra đã kiểm thử. Ưu tiên đúng số hiệu, tiếp đến tiêu đề có dấu và không dấu. Kiểm thử đ/Đ, dấu tổ hợp và chuỗi không khớp. Hiển thị nguyên bản và URL nguồn.

## Trước khi dùng dữ liệu thật

- [ ] Ghi URL điều khoản và ngày kiểm tra từng nguồn, phương thức truy cập được phép, giới hạn, quyền lưu, quyền công bố và cách ghi nguồn. Chưa rõ thì giữ liên kết ngoài.
- [ ] Nếu muốn nhập mã bên ngoài, lập PR riêng ghi commit, đường dẫn, giấy phép, nghĩa vụ ghi công, phụ thuộc, chi phí và phương án gỡ. Không tự động tải upstream trong CI.
- [ ] Thử một văn bản đã được phép, đối chiếu thủ công từng trường với nguồn. Kiểm tra mất mạng, thay đổi HTML và trạng thái mâu thuẫn trước khi mở rộng. Không bật lịch cloud hay xuất bản trong P1.
