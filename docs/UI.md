# Giao diện tra cứu

Áp dụng hướng Accessible & Ethical của UI UX Pro Max. Bản tích hợp nằm trong .agents/skills/ui-ux-pro-max, lấy từ bản cài sẵn, chưa xác định phiên bản upstream. Chạy từ gốc kho với Python 3.

```sh
python -X utf8 .agents/skills/ui-ux-pro-max/scripts/search.py "Vietnamese public legal library minimalist accessible search" --design-system -p VietLawOpen
```

Ghi khuyến nghị được chọn vào PR. Ưu tiên đọc và đối chiếu văn bản. Không dùng banner quảng cáo, carousel hay huy hiệu mô phỏng cơ quan nhà nước.

- [ ] Nền sáng #fafbf9, chữ #132f39, liên kết #086553, khoảng cách theo bội 4px, chữ nội dung từ 16px. Văn bản dài khoảng 65–75 ký tự mỗi dòng.
- [ ] Kiểm tra 320, 390, 768 và 1440px, zoom 200%, tiếng Việt đủ dấu, không tràn ngang.
- [ ] Duyệt bàn phím, focus rõ, tương phản chữ thường ≥ 4.5:1, vùng chạm ≥ 44px. Trạng thái có chữ kèm màu.
- [ ] Khi có tìm kiếm, đặt ô tìm đầu trang, nhãn rõ, hỗ trợ không dấu, trạng thái rỗng, lỗi, dữ liệu cũ và mất kết nối.
- [ ] Trang đầu ≤ 20 KiB HTML trước nén. Đo thêm tổng tài nguyên và LCP trên thiết bị di động trước phát hành. Không suy ra tốc độ từ Rust.
