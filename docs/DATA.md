# Kiểm chứng dữ liệu

Áp dụng [mô hình v1](DATABASE.md) và [quy tắc hiệu lực](VALIDITY.md) cho từng phiên bản.

Ưu tiên vbpl.vn, vanban.chinhphu.vn và congbao.chinhphu.vn. Trước khi thu thập, ghi điều kiện sử dụng, quyền lưu và công bố lại, giới hạn truy cập và ví dụ URL. Khi chưa rõ, chỉ liên kết nguồn.

- [ ] Lưu ID nguồn, số hiệu, cơ quan, loại, tiêu đề, ngày ban hành, ngày hiệu lực, URL gốc, thời điểm lấy UTC, mã kiểm tra nội dung và phiên bản.
- [ ] Lưu quan hệ sửa đổi, thay thế, đình chỉ và bãi bỏ theo từng điều khoản, thời gian áp dụng và căn cứ. Không ghi đè bản cũ.
- [ ] Kiểm tra trước, đúng và sau ngày hiệu lực, hết hiệu lực một phần, trùng số hiệu và nguồn mâu thuẫn. Thiếu căn cứ phải ghi “Chưa xác minh”.
- [ ] Phân biệt dự thảo, bản chính thức và tóm tắt AI. Mỗi nhận định cần điều, khoản và liên kết bản gốc. Không dùng AI để tự kết luận hiệu lực.
- [ ] Chỉ nhận URL từ danh sách nguồn đã duyệt, kiểm tra chuyển hướng, giới hạn kích thước, escape HTML và loại dữ liệu cá nhân khỏi log. Cách ly bản lỗi trước khi xuất bản.
