## Bản cập nhật nhỏ hơn

Các bản cập nhật giờ chỉ tải về phần đã thay đổi thay vì toàn bộ ảnh đĩa, và bản thân ảnh đĩa cũng nhỏ hơn khoảng một phần tư.

## Nhanh hơn

Gõ tại dấu nhắc không còn phải chờ ổ đĩa: phần hoàn thành, lịch sử lệnh và màu lệnh được chuẩn bị ở chế độ nền. Phím bấm vẫn đến được chương trình ngay cả khi chương trình đó đang làm ngập terminal bằng đầu ra, và đầu ra văn bản thuần lại nhanh như trước 1.0.10. Chuyển tab tốn ít công hơn, và tab tác nhân không còn dựng lại cuộc hội thoại theo từng từ của một câu trả lời dài hay từng dòng của một lệnh đang chạy.

## Ít bộ nhớ hơn

Mọi terminal dùng chung một bộ nhớ đệm glyph với kích thước chỉ bằng một phần tư trước đây. Các cửa sổ bị ẩn và bị che trả lại bộ nhớ đồ họa của chúng, bảng Git chỉ được dựng khi được mở, và các cửa sổ của một không gian làm việc không được hiển thị trong 15 phút sẽ được giải phóng. Cuộc hội thoại của tác nhân giữ ít chế độ xem đã hoàn tất hơn.

## Đáng tin cậy hơn

Chương trình không còn có thể làm Tapa treo hoặc sập bằng hình ảnh, glyph đã đăng ký hay mô hình 3D: tệp và hình ảnh được tải ở chế độ nền với giới hạn thời gian, còn ảnh động, glyph và mô hình nằm trong giới hạn bộ nhớ. Không gian làm việc được lưu 30 giây sau mỗi thay đổi, không chỉ khi thoát Tapa, và trạng thái đã lưu không đọc được sẽ được để riêng ra thay vì bị ghi đè. Tệp cài đặt bị hỏng của tác nhân không còn bị đặt lại, và một phiên chạy Tapa thứ hai không còn chiếm lấy các yêu cầu mật khẩu SSH của phiên chạy đầu tiên. Khi một phần của Tapa gặp lỗi ở chế độ nền, tab bị ảnh hưởng sẽ kết thúc gọn gàng và lỗi được ghi vào nhật ký.
