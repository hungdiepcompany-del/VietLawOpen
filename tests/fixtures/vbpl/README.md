# P1 · Fixture tổng hợp cho parser và lịch sử Rust

Chỉ dùng trong kiểm thử offline. Dữ liệu tự tạo, không phải văn bản pháp luật; `demo` và `example.invalid` không bao giờ được đưa vào `dist`, bộ thu thập hay snapshot thật. Hình dạng JSONL sau chuẩn hóa theo [mô hình v1](../../../docs/DATABASE.md); **không** phải phản hồi thực của API VBPL. Không tải nguồn.

Đọc từng dòng `history-v1.jsonl` theo **thứ tự xuất hiện**, không sắp lại trước khi nhập. Đối chiếu kết quả sau mỗi dòng với `history-v1.expected.json`; hiệu ứng trong bảng là kỳ vọng độc lập, không phải tên enum bắt buộc. Dòng 2 lặp nguyên bản; dòng 3 đổi thời điểm quan sát; dòng 4 và 5 tạo A→B→A cùng ID. Dòng 6 cùng số hiệu, khác ID/cơ quan, không biết ngày ban hành. Dòng 7 đến muộn với nội dung khác bản đầu hiện tại; cách ly mà không viết lại lịch sử. Dòng 8 thiếu ID, không tạo tài liệu rỗng. Tất cả phiên bản hợp lệ đều pending, thiếu chứng cứ hiệu lực.

## Phạm vi kiểm thử Rust

- Nhập JSONL theo schema v1, so trạng thái sau **từng** dòng. Cùng ID giữ số 0 đầu; `01/TEST` không phải khóa định danh. Thiếu ngày không lấy ngày quan sát bù.
- So nội dung từng phiên bản của demo:001 là A, B, A và giữ hai mốc A riêng. Chạy lại cùng mã lô phải giữ 3+1 phiên bản, 0 bản công bố.
- Fixture không cung cấp bằng chứng hiệu lực. Khi bổ sung bộ phân giải, kỳ vọng “Chưa xác minh”. Bộ này **không** chứng minh parser HTML/XML hoạt động, lịch sử pháp luật thật, phân giải từng điều hay hiệu năng P2; những ca đó là tác vụ riêng trong [ACCEPTANCE](../../../docs/ACCEPTANCE.md).
