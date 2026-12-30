# Kiểm tra nguồn mỗi giờ và công bố

Chưa có lịch chạy thực tế. Thiết kế sử dụng [trigger Apps Script](https://developers.google.com/apps-script/guides/triggers/installable) chạy dưới danh tính người tạo. Chỉ bật sau khi kiểm tra [hạn mức script](https://developers.google.com/apps-script/guides/services/quotas), [Firestore](https://firebase.google.com/docs/firestore/quotas), [Hosting](https://firebase.google.com/docs/hosting/usage-quotas-pricing) và [chính sách chi phí](../COST_POLICY.md).

## Một lượt kiểm tra

1. Trigger mỗi giờ, không hứa đúng phút. Gán run_id, cửa sổ UTC theo nguồn. Dùng ScriptLock ngắn để nhận lease lưu bền, không giữ khóa khi gọi HTTP. Lease có owner, generation và hạn hết. Lượt tranh chấp ghi skipped. Worker cũ không được ghi khi generation đã đổi.
2. Kiểm tra danh sách nguồn và quota trước khi tải. Chỉ HTTPS đúng host và đường dẫn đã duyệt, chặn chuyển hướng ngoài phạm vi. Hạn chế kích thước và loại nội dung, không chạy mã tải về. Chưa có quyền thì chỉ dùng fixture. Hỗ trợ ETag hoặc Last-Modified nếu nguồn cung cấp.
3. 304 cập nhật lần kiểm tra thành công, không tạo phiên bản. 200 kiểm tra cấu trúc, ghi hàng đợi từng trang theo [DATABASE](DATABASE.md). Kiểm tra lại cửa sổ 48 giờ và rà luân phiên ID cũ khi đủ quota. Không coi mất khỏi danh sách là bãi bỏ.
4. Chỉ chốt cursor thu thập sau khi toàn bộ ứng viên của trang đã lưu bền. Cursor xuất bản độc lập. Khi có thay đổi, tạo bản tin nội bộ gồm số lượng phát hiện, cần đối chiếu, lỗi và giờ kiểm tra. Không lấy số bản phát hiện làm số văn bản đã công bố.
5. 429 tuân thủ Retry-After. Timeout hoặc 5xx chờ tối thiểu 5, 15, 60 phút, thử ở lượt đủ điều kiện tiếp theo, không sleep giữ runtime. Sau ba lần thử lại chuyển vào danh sách lỗi chờ xử lý. 401/403 dừng nguồn, không đổi danh tính. HTML đổi mẫu, tệp rỗng bất thường hoặc sai host thì cách ly, giữ cursor. Luôn giải phóng lease đúng owner.
6. Log run_id, source_id, thời lượng, số lượt tải, số thay đổi, cursor trước sau và mã lỗi. Không log token, truy vấn cá nhân hoặc toàn văn. Cảnh báo nội bộ sau hai chu kỳ lỗi. UI tĩnh tự tính độ cũ từ checked_through đã xuất bản, ghi “Chưa có bản cập nhật công khai mới” sau hai giờ. Không suy ra tình trạng trực tiếp của worker từ bản tĩnh.

## Đường đi từ vùng riêng đến GitHub

MVP có bước duyệt thủ công trên cloud. Worker chỉ tạo ứng viên riêng. Người duyệt kiểm tra căn cứ, quyền công bố, đối chiếu bản gốc và xuất gói JSONL đã làm sạch. Chỉ đưa nội dung được phép công khai vào PR dữ liệu trên GitHub. Kho public làm lộ nội dung ngay khi push, do đó phải rà soát trước khi tạo nhánh. Không cấp GitHub token cho crawler. Chưa tự động công bố mỗi giờ.

CI chỉ kiểm thử và build đầu vào đã duyệt. PR không có quyền ghi hoặc khóa deploy. Sau duyệt phát hành, workflow riêng trên nhánh tin cậy xác minh SHA, đúng vietlawopen, không billing, chỉ Hosting. Ưu tiên thông tin xác thực ngắn hạn. Nếu chưa có quyền phù hợp thì không deploy. Không dùng GitHub Actions làm máy chủ ứng dụng.

## Ngân sách và khôi phục

Tính trước 24 × số nguồn × số trang trung bình, cộng truy vấn kiểm tra lại, retry và chi phí ghi. Ví dụ thử nghiệm 2 nguồn × 3 trang × 24 = 144 lượt tải danh sách mỗi ngày, chưa tính chi tiết. So từng tài nguyên với hạn mức thực còn lại của tài khoản. Đặt giới hạn mỗi lượt theo phần ngân sách còn lại chia cho số lượt còn lại. Không chứng minh được mức miễn phí thì giữ tắt.

Khi lỗi phát hành, khóa đường xuất bản, phục hồi release Hosting trước đã kiểm tra, xác thực trang và chỉ mục cùng release_id. Không lùi cursor thu thập. Dùng batch_id để phát lại có kiểm soát. Khi tắt lịch, xóa trigger do đúng tài khoản tạo, xác nhận không còn lượt mới và giữ lịch sử phục vụ điều tra.
