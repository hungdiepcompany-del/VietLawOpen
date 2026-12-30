# Ngân sách vận hành bằng 0

Không liên kết thanh toán, nâng Blaze, bật trial tự gia hạn, dùng khóa có tính phí, thuê runner hay mua tên miền. Không chia tải qua nhiều tài khoản để né hạn mức. Không sửa thanh toán của tài khoản dùng chung.

## Trước khi bật bất kỳ dịch vụ nào

- [ ] Ghi ngày kiểm tra, gói, hạn mức, cách chặn tính phí và nguồn chính thức vào PR. Không chứng minh được chi phí 0 đồng thì giữ tắt.
- [ ] GitHub Actions chỉ dùng runner chuẩn trong kho public cho CI và build. Không dùng làm máy chủ, CDN hoặc dịch vụ thu thập liên tục. Không tải artifact hay cache trả phí.
- [ ] Firebase chỉ dùng Spark, Hosting tĩnh. Kiểm tra dung lượng, lưu lượng và lịch reset. Không tự tạo tài nguyên Google Cloud tính phí.
- [ ] Chỉ bật AI khi có gói miễn phí phù hợp. Không gửi truy vấn riêng tư. Nếu hết hạn mức thì xếp hàng, vẫn cho đọc dữ liệu tĩnh khi Hosting còn khả dụng.
- [ ] Từ 80% hạn mức đo được, hoãn việc phụ. Từ 95%, ngừng tác vụ tiêu hao tương ứng. Không tự nâng gói khi mất dịch vụ.

Đối chiếu [Firebase](https://firebase.google.com/pricing), [Actions](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [Apps Script](https://developers.google.com/apps-script/guides/services/quotas). Miễn phí không bảo đảm uptime.
