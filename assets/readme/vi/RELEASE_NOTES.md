## Tác tử

- Trong một tab Claude, /mcp mở phần xem MCP và một lệnh /config đơn thuần mở phần cài đặt, nay khi chính Claude Code đã cung cấp cả hai; tên dài trong các cửa sổ của tác tử được xuống dòng thay vì bị cắt bớt.
- Một phiên Claude được tiếp tục giữ thời gian riêng của từng mục, một phiên Claude đã đổi tên quay lại sau khi khởi động lại, và một lần khởi động Claude thất bại chỉ hiện lỗi của nó một lần.
- Một tab Codex hoặc OpenCode đã tua lại quay lại sau khi khởi động lại cùng tác tử của chính nó, và danh sách phiên để tiếp tục chỉ hiện mỗi cuộc trò chuyện một lần.
- Một lỗi của OpenCode chỉ hiện một lần và không còn đề nghị đăng nhập vào Claude.

## Trình soạn thảo

- Shift-Tab giảm thụt lề của các dòng liên quan đi một cấp trong một bước hoàn tác duy nhất, nên Shift-Tab hoàn tác Tab; Enter thụt lề sau các từ mở một khối, và các từ đóng khối trở về độ sâu nơi khối bắt đầu.
- Gõ tại nhiều con trỏ được hoàn tác như gõ tại một con trỏ, và hai dấu cách trong mã không còn biến thành dấu chấm.
- Một tệp mở ra với con trỏ ở đầu; một tệp không thể đọc nguyên trạng, như tệp Latin-1, cho biết vì sao nó mở ở chế độ chỉ đọc, và thanh của một tệp đã bị thay đổi hoặc xóa bên ngoài Tapa giữ các nút ở mép phải.
- Khi đóng mà chỉ một tệp có thay đổi chưa lưu, câu hỏi nêu tên tệp đó và đề nghị “Lưu”.

## Tệp

- Bảng Tệp báo “Không tìm thấy thư mục” khi thư mục của nó bị đổi tên hoặc bị xóa và hiện lại ngay khi thư mục trở lại; một thư mục không có quyền đọc sẽ cho biết điều đó.
- Các tệp mà Git theo dõi không còn hiện là bị bỏ qua khi một quy tắc bỏ qua bao trùm chúng.
- Nhấp đúp giữ một tệp trong tab riêng của nó, và trong các ngôn ngữ viết từ phải sang trái, mũi tên của thư mục chỉ đúng hướng.

## Terminal, tab và Git

- Nhấp vào dòng chứa các dòng bị ẩn của một khối lệnh đã thu gọn sẽ mở rộng khối đó, và thanh của khối lệnh không còn che lệnh.
- Sau khi khởi động lại với các không gian làm việc được khôi phục, các cú nhấp trên thanh tab trúng tab nằm dưới con trỏ.
- Sau khi việc chuyển nhánh bị từ chối, bảng Git lại hiện nhánh hiện tại.

## Không gian làm việc từ xa

- Hộp thoại kết nối cho biết Git và các chương trình khác của dự án chạy trên máy chủ ngay khi bạn cho phép.

## Bảo mật

- JSON được đọc bằng serde_json 1.0.157, bản sửa hai lỗ hổng đã công bố khi phân tích dữ liệu đầu vào không đáng tin cậy (RUSTSEC-2026-0649, RUSTSEC-2026-0650).
