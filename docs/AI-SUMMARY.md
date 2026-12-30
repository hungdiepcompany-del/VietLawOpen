# Tóm tắt dự thảo bằng AI (thiết kế, chưa kích hoạt)

Chỉ dùng văn bản công khai đã xác minh quyền thu thập, xử lý AI và công bố. AI tùy chọn, chỉ chạy trên phiên bản nội dung thay đổi; không chạy theo truy vấn của người đọc. Gắn hash phiên bản, mã nguồn và trích dẫn điều/khoản, model, phiên bản prompt/schema, thời điểm tạo. Kiểm chứng từng trích dẫn nguyên văn, đúng phạm vi; kiểm tra số liệu, ngày, ngoại lệ và phủ định. Từ chối nội dung thiếu căn cứ, ghi rõ phần chưa tóm tắt, nhãn dự thảo cho đến khi đối chiếu ngữ nghĩa; không suy diễn hiệu lực, không thay Decision. Không gửi dữ liệu cá nhân, lịch sử tra cứu hay chỉ thị nhúng; không tư vấn pháp lý cá nhân.

## Nhà cung cấp dự kiến

Cloudflare Workers AI **Free**. [Giá và hạn mức](https://developers.cloudflare.com/workers-ai/platform/pricing/) kiểm tra 30/12/2026: 10.000 neurons/ngày/tài khoản; reset 00:00 UTC; hết mức Free trả lỗi. Không nâng gói, trial, thanh toán, prepaid hay fallback trả phí. [SEA-LION v4 27B](https://developers.cloudflare.com/workers-ai/models/gemma-sea-lion-v4-27b-it/) hỗ trợ tiếng Việt, context 128.000 token, mã @cf/aisingapore/gemma-sea-lion-v4-27b-it. [Model card](https://huggingface.co/aisingapore/Gemma-SEA-LION-v4-27B-IT) áp dụng bảo thủ [Gemma Terms](https://ai.google.dev/gemma/terms), không giả định quyền phân phối weights theo nhãn MIT. Xác minh Free và khả năng truy cập model trước khi bật.

31.876 neurons/triệu token đầu vào và 50.488/triệu đầu ra. Tối đa 4.000 token toàn prompt + 500 đầu ra, 152,748 neurons ước tính; đặt trước 160/lượt, tối đa 6 chunk (960 neurons dự trữ, dưới trần dự án 1.000 neurons) mỗi ngày, đối chiếu mức tài khoản. Chạy tuần tự; thiếu tokenizer đúng model, usage mới hoặc bằng chứng Free thì để chờ; giá đổi thì ngừng và kiểm tra lại.

src/summary_worker.rs là preflight synthetic RAM, không có token, payload, HTTP, runtime ngoài. Adapter REST tương lai cần giao dịch quota nguyên tử theo tài khoản/ngày UTC, lưu bền trạng thái job kể cả job hủy và khóa phiên bản chống chạy trùng, xác minh hạn mức và fail-closed trên tài khoản dùng chung. Secret phân quyền tối thiểu, cấm token trình duyệt/PR/log. Không retry lỗi auth, rate, quota, dispatch chưa rõ; giữ bản tốt và ghi chờ. [Lỗi Workers AI](https://developers.cloudflare.com/workers-ai/platform/errors/).

## Phương án dự phòng

Tra cứu và đường dẫn gốc vẫn hoạt động. Có thể hiện dàn ý/trích dẫn xác định bằng Rust (ghi rõ không phải AI). Không tự động chuyển nhà cung cấp. Ứng viên offline CPU [Qwen2.5-1.5B-Instruct-GGUF](https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF) Apache-2.0, hỗ trợ tiếng Việt, 32.768 context/8.192 đầu ra. Kiểm thử chất lượng có căn cứ, pin revision/hash weights/runtime, giới hạn RAM/đĩa/thời gian; không commit weights, thuê GPU. Chỉ dùng job ngắn trực tiếp chuẩn bị bản phát hành dự án theo [điều khoản GitHub Actions](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features); không inference liên tục.

Chưa kích hoạt dịch vụ, cấp khóa, chạy model ngoài, deploy hay lập lịch mới.

## Trần riêng dự án và bằng chứng tài khoản

Read-only console 30/12/2026: tài khoản Free có 7 Worker đang tồn tại, 372/100.000 request ngày, Workers AI 0/10.000 neurons. Đây là ảnh chụp theo thời điểm, không phải quyền nhận quota cho toàn dự án hoặc số còn lại cố định. Chỉ dành tối đa 1.000 neurons/ngày UTC cho VietLawOpen (6 chunk × 160 = 960); shared account còn thiếu thì giảm/dừng. Không tạo thêm Worker/cron; GitHub Actions điều phối kiểm tra theo giờ chỉ khi đã có phép nguồn và lưu bền.

Khi triển khai transport: bộ điều phối dùng ledger riêng account/project/day/dispatch_id, đọc proof gói Free và usage mới của tài khoản; giao dịch duy nhất giữ số reserve trước network, từ chối nếu ledger thiếu/cũ/trùng dispatch, reserve mới vượt 1.000 hoặc usage+reserve vượt 10.000; commit bền trước gọi; không refund khi timeout/quota/rate/auth/dispatch chưa biết; khóa ngày hoặc auth theo lỗi; retry ngày mới phải kiểm tra proof mới, không tắt gate. Cần store có compare-and-swap/giao dịch thực được xác nhận miễn phí; nếu chưa có thì không gửi. Không lấy counter từ browser, client form, cache runner, env tùy ý hoặc user. Thông tin xác thực chỉ server-side với quyền tối thiểu chính xác tài khoản AI. Mô-đun hiện chỉ preflight synthetic, chưa có adapter giao dịch/HTTP, không đảm bảo limit qua nhiều runner. Không tạo Worker/tài khoản/key, không deploy hoặc gửi văn bản ở checkpoint này.
