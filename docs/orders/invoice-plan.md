# Kế hoạch invoice cho Orders

**Trạng thái:** đang triển khai
**Phạm vi:** invoice/order document có thể xem, in và export PDF từ order detail; chưa được coi là hóa đơn thuế hợp lệ.

## Mục tiêu

Cho phép nhân viên mở invoice từ `/orders/{id}`, xem tài liệu dễ đọc, in trên giấy A4 và lưu thành PDF. Nội dung phải phản ánh snapshot của order tại thời điểm đặt hàng, hiển thị nhất quán giữa UI, print và file export, hỗ trợ tiếng Việt/Anh và giá VND.

## Phạm vi

- Invoice chỉ đọc, gắn với một order; không tạo invoice độc lập và không sửa dữ liệu order.
- Header gồm tên cửa hàng/công ty, địa chỉ và thông tin liên hệ được cấu hình.
- Thông tin chứng từ gồm mã order/invoice, ngày tạo, trạng thái order, customer và delivery address snapshot.
- Bảng item gồm SKU, tên snapshot, số lượng, đơn giá và thành tiền; tổng cộng VND.
- Nút **Print** mở browser print với layout A4; **Export PDF** xuất tài liệu cùng nội dung và bố cục.
- Desktop, mobile preview, tiếng Việt/Anh, trạng thái tải/lỗi và order không có item.

## Ngoài phạm vi bản đầu

- Khẳng định tuân thủ hóa đơn điện tử hoặc quy định thuế của bất kỳ quốc gia nào.
- VAT/tax calculation, mã số thuế, chữ ký số, invoice numbering theo luật, e-invoice provider, thanh toán, hoàn tiền và credit note.
- Gửi email hoặc tích hợp dịch vụ bên thứ ba.

## Quyết định triển khai

1. Chứng từ hiển thị là **Order invoice / Phiếu đơn hàng**.
2. Tên, logo, địa chỉ và liên hệ bên bán được cấu hình lúc build qua `CATALOG_INVOICE_SELLER_NAME`, `CATALOG_INVOICE_SELLER_LOGO`, `CATALOG_INVOICE_SELLER_ADDRESS` và `CATALOG_INVOICE_SELLER_CONTACT`. Mặc định dùng tên và logo ứng dụng. Logo riêng được phục vụ trên cùng origin. Địa chỉ và liên hệ chỉ hiện khi được cấu hình.
3. Dùng snapshot người nhận và địa chỉ giao hàng, tên khách, SKU, tên sản phẩm và đơn giá. Khi đổi khách của đơn nháp, lưu tên khách mới. Migration lấy tên đang có làm snapshot cho đơn cũ vì tên ban đầu chưa được lưu; bản ghi thiếu tên khách dùng tên người nhận.
4. In và Lưu PDF dùng cùng HTML và hộp thoại in của trình duyệt. Tên gợi ý khi lưu là `order-<id>-invoice.pdf`. Người dùng chọn **Save as PDF** trong danh sách máy in.

## Thiết kế và chất lượng

- Nút xem invoice ở danh sách và chi tiết mở modal trên trang hiện tại. Liên kết trong modal mở route `/orders/{id}/invoice` để chia sẻ hoặc tải lại.
- Tạo component invoice dùng chung cho screen và print; CSS `@media print` ẩn navigation, action buttons và nền trang; giữ màu/độ tương phản, ngắt trang bảng hợp lý, lặp table header khi qua trang.
- A4 portrait mặc định; item dài được phép qua nhiều trang, không cắt giữa một dòng item.
- Định dạng ngày và VND qua formatter hiện có; mọi nhãn UI qua Fluent en/vi.
- Không lấy giá/trạng thái hiện tại của product để thay snapshot order. Không hiển thị dữ liệu tồn kho trong invoice.
- Accessibility: tiêu đề cấu trúc, bảng có header scope, focus rõ ràng, nút có nhãn, modal/route hoạt động bằng bàn phím.
- Quyền truy cập và lỗi tải order giữ theo route/API hiện có; không log thông tin liên hệ nhạy cảm trong URL hoặc console.

## Các giai đoạn

- [x] **Chốt nội dung** — tên chứng từ, cấu hình bên bán, snapshot giao hàng và lưu PDF qua hộp thoại in.
- [ ] **Invoice screen** — modal ở list/detail, route riêng, dữ liệu snapshot, bản dịch, định dạng tiền/ngày và empty/error states.
- [ ] **Print** — A4 print stylesheet, page breaks, header/footer, font tiếng Việt và 1/many-page orders.
- [ ] **Export** — hoàn thiện browser Save as PDF flow hoặc chọn renderer server theo quyết định ở trên; filename ổn định có mã order.
- [ ] **Acceptance** — browser test draft/confirmed/cancelled, không có item nếu API cho phép, tên/địa chỉ dài, 1 trang/nhiều trang, tiếng Việt có dấu, desktop/mobile, print preview và PDF mở được; xác nhận nội dung không đổi sau product/customer catalog edits.

## Tiêu chí nghiệm thu

- Print/PDF không có navigation, nút thao tác hay màu nền dashboard.
- Tên/SKU/giá/số lượng/tổng khớp order snapshot và tính toán server.
- Bản in A4 không cắt chữ tiếng Việt hoặc hàng item; nhiều trang có header bảng rõ.
- Không gọi là tax invoice trước khi xác nhận jurisdiction và yêu cầu pháp lý.
- Các lệnh build/check hiện tại pass và browser evidence được lưu trong báo cáo nghiệm thu trước khi phát hành.
