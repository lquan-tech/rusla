# Plugin Equicord phù hợp với Rusla

Đối chiếu [danh mục Equicord](https://equicord.org/plugins) và [dữ liệu 381 plugin](https://github.com/Equicord/Equibored/blob/main/plugins.json) với các tính năng hiện có của Rusla, ngày 19/12/2026. Đây là đề xuất để chọn tính năng tiếp theo.

## Nên làm trước

| Ưu tiên | Ý tưởng | Cách dùng trong Rusla |
| --- | --- | --- |
| 1 | [DraftNavigator](https://equicord.org/plugins/DraftNavigator) | Thêm bộ lọc **Có nháp** vào danh sách `Ctrl+K`. Tìm theo nội dung, xem một dòng và mở đúng ô soạn. Rusla đã lưu nháp và đánh dấu từng cuộc trò chuyện nên không cần thêm thanh bên. Bỏ qua hội thoại ẩn đang khóa và ẩn nội dung khi bật StreamerMode. |
| 2 | [DownloadAllAttachments](https://equicord.org/plugins/DownloadAllAttachments) | Rusla đã có **Tải tất cả** cho album ảnh. Mở rộng sang chọn nhiều tài liệu, ảnh, video trong mục tệp của nhóm rồi tải vào một thư mục, tự xử lý trùng tên và cho thử lại từng tệp lỗi. Hữu ích cho nhóm lớp và công việc. |
| 3 | [QuickReply](https://equicord.org/plugins/QuickReply) | Dùng phím tắt để chọn tin gần nhất làm trích dẫn, chuyển qua lại các tin, `Esc` để hủy. Hiện sẵn người gửi và nội dung được chọn. Tránh chiếm phím điều hướng khi đang gõ tiếng Việt hoặc chọn `@tên`. |

## Đáng cân nhắc tiếp

- [AnonymiseFileNames](https://equicord.org/plugins/AnonymiseFileNames): đổi tên **bản gửi** ngay ở khay đính kèm, giữ đuôi tệp và tệp gốc. Hữu ích khi tên tệp chứa tên khách hàng hoặc mã nội bộ. Đổi tên không xóa thông tin nằm bên trong tài liệu.
- [VoiceMessageTranscriber](https://equicord.org/plugins/VoiceMessageTranscriber): nút **Chép lời** cho tin thoại tiếng Việt, xử lý trên máy theo yêu cầu. Cần thử độ chính xác với giọng vùng miền và đo RAM, CPU trước khi chọn mô hình.
- [QuickThemeSwitcher](https://equicord.org/plugins/QuickThemeSwitcher): lưu nhiều bộ ảnh nền và màu trong ThemeEngine rồi đổi nhanh giữa bộ dùng ở nhà và ở lớp/công ty.

## Có thể tận dụng chức năng sẵn có

**MediaPlaybackSpeed** trùng một phần với tốc độ phát tin thoại 1×, 1,5× và 2×. **MessageClickActions** trùng với nhấp đúp để trả lời. **CommandPalette** phù hợp hơn nếu bổ sung tìm thao tác vào `Ctrl+K`. **UnitConverter** có thể là lệnh mới trong QuickCommands.
