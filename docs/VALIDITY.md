# Phân giải hiệu lực theo thời điểm

Đây là quy tắc xử lý bằng chứng, không tự suy diễn hiệu lực pháp lý. on_date là ngày cần tra cứu. known_at giới hạn thông tin hệ thống đã biết. Mặc định dùng ngày Việt Nam hiện tại và mốc dữ liệu của release. Hiển thị rõ nếu truy vấn tương lai hoặc dữ liệu cũ.

1. Chọn các sự kiện đã xác minh có known_at không sau mốc hỏi. Xác định phạm vi toàn văn hoặc điều, khoản, điểm. Không dùng bản văn hiện tại làm nội dung lịch sử nếu thiếu bản đúng thời điểm.
2. Xét khoảng [start_on, end_exclusive). Chỉ để mở cuối khoảng khi có căn cứ. Thiếu ngày bắt đầu, thiếu phạm vi hoặc xung đột chưa giải quyết trả unknown kèm lý do. Dự thảo có nhãn draft riêng.
3. Áp dụng căn cứ toàn văn và căn cứ riêng của điều khoản. Sửa đổi chọn nội dung mới trong phạm vi ghi rõ. Đình chỉ tạm thời trả suspended. Chỉ khôi phục khi có căn cứ. Bãi bỏ hoặc thay thế toàn phần đã có hiệu lực trả expired. Không chọn sự kiện thắng chỉ theo ngày tải.
4. Chỉ trả active khi có chứng cứ đã kiểm tra trạng thái tại ngày hỏi. Trước ngày bắt đầu đã xác định trả upcoming. Khi một phần đã hết và phần còn lại được xác nhận còn hiệu lực, trả partial và liệt kê từng phần. Nếu có phần chưa rõ, gắn unknown ở cấp tổng hợp và bảo lưu kết quả từng phần.
5. Decision gồm status, scope_id, on_date, known_at, version_id nếu xác định được, evidence[], reason và checked_through. Không hiển thị nhãn chắc chắn nếu thiếu căn cứ. AI không được sửa Decision.

## Ca nghiệm thu giả lập

Giả định văn bản có hai điều, được xác nhận áp dụng 01/02/2026. Điều 1 bị bãi bỏ từ 01/04/2026, hệ thống biết ngày 03/04. Điều 2 vẫn có xác nhận riêng. Cả văn bản bị bãi bỏ từ 01/06. Trừ khi nêu khác, mọi căn cứ đã đủ và được biết.

| Ngày hỏi | Kết quả |
|---|---|
| 31/01 và 01/02 | upcoming rồi active |
| 31/03 và 01/04 | active rồi partial. Điều 1 expired, Điều 2 active |
| 02/04, chỉ biết đến 02/04 và xác nhận cũ dừng 31/03 | unknown, không dùng sự kiện biết ngày 03/04 |
| 31/05 và 01/06 | partial rồi expired |
| Hai nguồn trái nhau cùng phạm vi | unknown, hiện cả hai liên kết |

Thêm ca đình chỉ không rõ ngày khôi phục, chuyển số điều, sửa nội dung không bãi bỏ và vòng quan hệ. Chặn vòng bằng tập ID đã duyệt, đưa vào đối chiếu.
