# P1 · Phân giải hiệu lực mẫu

Baseline: 474f920e8c54274af89a346b3f4a44e9b3c05791 (PR P1 dữ liệu mẫu). Mô-đun Rust `src/validity.rs` nhận Event và trả Decision. Chỉ nhận ID demo, liên kết example.invalid, không tải hay xác minh pháp lý thật. Không thay đổi parser/lịch sử P1 trước đó. Không cấp quyền, bật lịch, công bố hoặc triển khai.

## Hợp đồng và giới hạn

- Truy vấn cần `on_date` YYYY-MM-DD và `known_at` UTC đến giây. Chỉ sự kiện có cờ xác minh và biết không muộn hơn mốc hỏi. Dùng khoảng [start_on, end_exclusive); dấu hiệu active và khoảng mở cần checked_through bao phủ.
- Mô hình scope v1 thử nghiệm chỉ hỗ trợ toàn văn và danh sách scope lá có ID ổn định. Không tự suy luận thứ tự điều/khoản, ưu tiên nguồn hoặc ánh xạ số điều mới. Căn cứ mơ hồ, scope thiếu, trùng ID, vòng tham chiếu, xung đột hoặc dữ liệu cũ bất lợi => Unknown.
- Sự kiện sửa/đính chính có thể đổi định danh phiên bản khi trạng thái active được xác nhận độc lập, không tự chứng minh hiệu lực. Version ID dạng demo:. Đình chỉ cần bằng chứng khôi phục; hết khoảng đình chỉ không tự active. Hết hiệu lực toàn phần và một phần phân biệt theo phạm vi đã xác minh.
- Bằng chứng mẫu chỉ phản ánh các giả định do test đưa vào. Không có kết nối với dữ liệu nguồn thật, lịch sử luật, quyền công bố, kiểm tra chữ ký, liên kết version_id đến Version lưu bền, hoặc cây điều khoản thực. Quy tắc xung đột bảo thủ; không đồng nhất ngày quan sát với ngày hiệu lực.

## Bằng chứng chạy local cloud

Rust stable 1.101.0, dependency khóa như baseline. `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, `cargo test --locked --offline` gồm 11 test cũ + 8 ca validity độc lập. Hợp đồng docs/VALIDITY: Jan-Feb, March-April, cutoff trước 03/04, May-June, conflict giữ hai link; thêm đình chỉ chưa có restore, restore có chứng cứ, sửa/đính chính có phiên bản, thay thế, vòng tham chiếu, scope thiếu, ngày sai, và tình trạng cũ.

## Tiếp theo
- P1 tiếp tục PARTIAL: nối version/event nhập mẫu với snapshot lịch sử có kiểm tra khóa ngoại, lưu bền và version đúng thời điểm, kiểm tra ánh xạ scope ổn định khi chuyển nhãn, không mặc định có dữ liệu thực. Không cần lặp parser/lịch sử đã PASS hoặc viết một resolver thứ hai.
- P0b.2 còn quyền truy cập/lưu/công bố dữ liệu và kiểm tra UI; không tự thu thập nguồn thật.
- P2 tìm kiếm dùng Decision/snapshot đã chốt, không công bố demo. GitHub Actions chỉ CI; scheduler và Firebase vẫn tắt.
