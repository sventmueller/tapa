## Bảo mật

Trong một không gian làm việc chưa được tin cậy, Git không còn chạy chương trình được nêu trong cài đặt của một mô-đun con mà `.gitmodules` không liệt kê, và cài đặt của một kho lưu trữ không còn có thể khiến Tapa đọc hàng gigabyte dữ liệu. Giờ đây Tapa đọc các tệp `.git` của kho lưu trữ đúng như cách Git đọc.

## Sửa lỗi

Thay đổi kích thước cửa sổ khi lịch sử đang được cuộn ngược không còn làm Tapa gặp sự cố. Chương trình gửi hơn 64 KB vào bộ nhớ tạm không còn để lại một phần bị cắt cụt ở đó; Tapa bỏ qua toàn bộ yêu cầu. Đăng nhập vào Codex, hoặc vào máy chủ MCP qua Codex, giờ cho biết có thành công hay không, và danh sách máy chủ MCP đang mở hiển thị trạng thái mới. Nếu có sự cố khi Tapa hỏi về các tệp chưa lưu, cửa sổ vẫn mở thay vì đóng mà không hỏi. Đã sửa một trường hợp hiếm gặp khi thiết bị đầu cuối hiển thị thoáng qua một màn hình cũ hơn sau khi cuộn hoặc thay đổi kích thước.

## Đáng tin cậy hơn

Lỗi xảy ra khi Tapa xử lý tin nhắn của một tác nhân không còn kết thúc phiên Codex hoặc OpenCode. Các lỗi ở chế độ nền giờ được ghi vào nhật ký hệ thống, nơi Console.app hiển thị chúng, thay vì bị mất. Một thay đổi trong cửa sổ Cài đặt được áp dụng một lần thay vì hai lần.
