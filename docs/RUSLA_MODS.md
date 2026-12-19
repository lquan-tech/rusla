# Rusla Mods · v0.3.1

Sau khi đăng nhập, mở **Cài đặt → Rusla Mods**. Tất cả plugin đều tắt mặc định. Mỗi tài khoản có danh sách plugin, trạng thái bật/tắt và cấu hình riêng trên máy.

## Thử trong một phút

1. Chọn **+ Tạo plugin**. Giữ mẫu **Viết hoa**, nhập `Đã nhận` vào ô dữ liệu mẫu rồi bấm **Chạy thử**. Kết quả là `Bản nháp: ĐÃ NHẬN`.
2. Bấm **Cài plugin** rồi bật công tắc trên thẻ **Viết hoa** trong mục **Tự tạo**.
3. Trong một cuộc trò chuyện, gõ `/hoa hẹn gặp lại` rồi nhấn `Enter` hoặc bấm **Điền**. Ô soạn tin sẽ hiện `HẸN GẶP LẠI`. Bạn có thể sửa, xóa hoặc nhấn gửi lần nữa. Nếu đang dùng chế độ gửi bằng `Ctrl+Enter`, hãy dùng tổ hợp đó thay cho `Enter`.

## Mười plugin tích hợp

Chọn **Mới** để xem 5 plugin của v0.3.1. Bấm công tắc để dùng ngay, hoặc chọn **Tùy chỉnh → Lưu và bật**. Quay lại danh sách khi chưa lưu sẽ bỏ các chỉnh sửa.

| Plugin | Cách dùng |
| --- | --- |
| **ThemeEngine** | Chọn một trong 6 bảng màu hoặc phối màu riêng. Xem trước **Tối** và **Sáng**, chỉnh độ đậm nền và chọn có tô nền tin của bạn hay không. Có thể [nhập và xuất giao diện](#chia-sẻ-giao-diện). |
| **BetterTimestamps** | Hiện giờ gửi đến từng giây theo múi giờ trên máy. Có thể thêm ngày tháng cạnh tên người gửi và luôn hiện giờ ở các tin liên tiếp. Ô hẹp chỉ hiện giờ để dành chỗ cho tên. |
| **CharacterCounter** | Chọn đếm ký tự, từ hoặc byte UTF-8 ở ô soạn tin. Rê chuột lên con số để xem cả ba. Emoji ghép và chữ có dấu kết hợp được tính theo ký tự hiển thị. Đặt ngưỡng đổi màu để nhắc khi soạn dài; 0 là tắt cảnh báo. Bạn vẫn có thể gửi khi vượt ngưỡng. |
| **CleanLinks** | Khi bản nháp có liên kết kèm tham số theo dõi, bấm biểu tượng chổi hoặc nhấp phải vào ô soạn → **Làm sạch liên kết**. Xem lại trước khi gửi. Nhấp phải vào tin chứa liên kết → **Sao chép liên kết sạch** để lấy bản đã lọc. |
| **CopyQuote** | Nhấp phải vào tin văn bản → **Sao chép trích dẫn** để lấy tên hiển thị, thời gian và nội dung. Tùy chọn Markdown thêm `> ` vào đầu từng dòng. |
| **CustomColors** | Nhấp phải vào ảnh đại diện → **Màu hội thoại**. Chọn một màu hoặc tự pha, rồi bấm **Lưu**. Màu áp dụng cho viền ảnh, tên trong tìm kiếm và tiêu đề; Rusla điều chỉnh độ tương phản theo giao diện sáng/tối. |
| **KeywordAlert** | Trong **Tùy chỉnh**, nhập tối đa 32 từ khóa, cách nhau bằng dấu phẩy hoặc xuống dòng. Ví dụ: `deadline, khẩn`. Tin đến khớp từ khóa được đánh dấu trong chat. Tin mới còn có thông báo trong Rusla nếu hội thoại được phép báo tin. |
| **QuickCommands** | Mỗi dòng một mẫu, ví dụ `/hen = Mình hẹn bạn lúc 9 giờ nhé!`. Gõ `/` để xem gợi ý. Gõ đúng tên lệnh, ví dụ `/hen`, để chuyển thành bản nháp. Lệnh mẫu không nhận tham số. |
| **PersonalNotes** | Nhấp phải vào người hoặc nhóm → **Ghi chú riêng**. Nhập tối đa 2.048 ký tự. Bấm biểu tượng ghi chú cạnh tên để mở lại. Xóa hết rồi lưu để bỏ ghi chú. Ghi chú chỉ nằm trong cài đặt cục bộ, không gửi đến hội thoại. |
| **StreamerMode** | Khi cửa sổ Rusla đang hoạt động, nhấn `Ctrl+Shift+S` để che trò chuyện, tên tài khoản và nội dung thông báo. Nhấn lại hoặc bấm **Hiện lại trò chuyện**. Trong lúc che, plugin tự tạo tạm dừng, tin đến vẫn được tính là chưa đọc. Nếu cần yêu cầu PIN khi mở lại, dùng tính năng khóa ứng dụng. |

Tắt plugin vẫn giữ cấu hình. **Theo hội thoại** cũng cho phép mở ghi chú hoặc chọn màu cho cuộc trò chuyện đang xem.

**Ví dụ CleanLinks:** `https://example.org/?id=42&utm_source=chat#lich` trở thành `https://example.org/?id=42#lich`. Plugin bỏ `utm_*`; bạn có thể tắt việc lọc thêm mã lượt nhấp như `fbclid`, `gclid` và mã chia sẻ `si` trên YouTube, Spotify. Những URL chứa tham số như `sig`, `X-Amz-Signature` hoặc `token` được giữ nguyên. Rusla tạm dừng xem trước liên kết khi có thể làm sạch bản nháp. Nếu bạn bấm gửi trực tiếp, nội dung vẫn như bạn đã gõ.

### Chia sẻ giao diện

1. Vào **ThemeEngine → Tùy chỉnh**. **Tối** và **Sáng** chỉ thay đổi khung xem trước; ứng dụng dùng chế độ đã chọn trong **Cài đặt → Giao diện**.
2. Chọn **Xuất giao diện** và một thư mục trống để nhận tệp `.ruslatheme`. Tệp chỉ chứa hai bộ màu RGB `accent`, `surface`, độ đậm `strength` (0–100) và lựa chọn tô nền `bubbles`. Tệp có sẵn sẽ không bị ghi đè.
3. Trên tài khoản khác, chọn **Nhập .ruslatheme**, xem trước rồi lưu. Tệp phải là JSON UTF-8, tối đa 4 KiB. Để thử, dùng [mẫu Biển đêm](../examples/themes/bien-dem.ruslatheme).

ThemeEngine tự điều chỉnh độ tương phản. Khi tắt, Rusla dùng lại bảng màu trong **Giao diện** và `theme.json`.

## Cài và chia sẻ

- **Cài từ tệp** → chọn một tệp `.ruslaplugin` → xem mã, tác giả và quyền → **Chạy thử** với dữ liệu mẫu → **Cài plugin**. Plugin mới cài luôn tắt cho đến khi bạn bật.
- **Sửa** mở lại mã. Nếu đổi quyền, bạn cần bật lại plugin. Để tạo một bản riêng từ mẫu đã có, đặt ID và tên lệnh khác.
- **Xuất** tạo `rusla-<id>.ruslaplugin` trong thư mục đã chọn. Tệp chỉ chứa mô tả, quyền yêu cầu, tên lệnh và mã; trạng thái bật/tắt, ghi chú và dữ liệu chạy thử được giữ trên máy. Rusla không ghi đè tệp đã có.
- **Gỡ** → **Gỡ plugin này** để xóa plugin tự tạo khỏi tài khoản hiện tại.

## API 1 · Rhai

Mỗi gói là một tài liệu JSON UTF-8, như [Viết hoa](../examples/plugins/viet-hoa.ruslaplugin):

```json
{
  "id": "viet-hoa",
  "name": "Viết hoa",
  "author": "Rusla",
  "version": "1.0.0",
  "description": "Gõ /hoa kèm văn bản để đổi thành chữ in hoa.",
  "permissions": ["composer.write"],
  "command": "hoa",
  "code": "fn on_command(args) {\n    if args == \"\" { return \"XIN CHÀO!\"; }\n    args.to_upper()\n}"
}
```

- `composer.write` yêu cầu `command` và `fn on_command(args)`. `args` là phần văn bản sau tên lệnh. Hàm trả về bản nháp không rỗng, tối đa 4.096 byte và không bắt đầu bằng `/`. Chỉ lệnh khớp chính xác mới được xử lý. Khi lệnh điền bản nháp, Rusla tạm ngừng tải xem trước liên kết và tìm nhãn dán cho đến khi bạn sửa nội dung.
- `messages.read` đi cùng `notifications.show` và `fn on_message(message)`. Plugin nhận `message.text` (tối đa 4.096 ký tự) của tin mới đến, không nhận tin gửi đi, tin hệ thống hay lịch sử tải lại. Hội thoại ẩn, hội thoại tắt thông báo và thời gian khóa ứng dụng không phát sự kiện cho plugin. Tắt thông báo chung cũng dừng sự kiện này.
- `notify(title, body)` hiện thông báo trong Rusla, tối đa 180 ký tự. Nếu gọi nhiều lần trong một lượt xử lý tin, chỉ thông báo cuối được giữ. Xem gói [Nhắc họp](../examples/plugins/nhac-hop.ruslaplugin):

```rhai
fn on_message(message) {
    if message.text.to_lower().contains("lịch họp") {
        notify("Lịch họp", message.text);
    }
}
```

Có thể dùng cả hai hàm trong một plugin nếu khai báo đủ ba quyền. Chỉ các hàm được gọi; lệnh nằm ngoài hàm không chạy. Một số hàm chuỗi có sẵn: `contains`, `starts_with`, `ends_with`, `trim`, `to_lower`, `to_upper`, `len`. Trình chạy này độc lập với script theo hội thoại. Plugin không được cấp API tự gửi tin, đọc phiên đăng nhập, mở cơ sở dữ liệu, truy cập tệp hay mạng.

## Giới hạn và khôi phục

- ID và tên lệnh dài tối đa 32 ký tự, bắt đầu bằng `a`–`z`, dùng chữ thường ASCII, số, `-` hoặc `_`. Tên lệnh trong JSON không có `/` và không được trùng lệnh có sẵn, kể cả khi đang tắt.
- Mỗi tài khoản có tối đa 24 plugin tự tạo và 64 lệnh mẫu. Mỗi gói tối đa 64 KiB, riêng mã Rhai tối đa 12 KiB.
- Trình chạy giới hạn số thao tác, thời gian và bộ nhớ cho chuỗi, mảng, bản đồ. Khi hàng đợi đầy, một số sự kiện có thể được bỏ qua. Sau ba lần lỗi liên tiếp, plugin tự tắt. Xem lỗi trên thẻ, sửa mã và chạy thử trước khi bật lại.
- Nếu cần khởi động khi các plugin tự tạo đang tạm dừng, chọn **Thoát hoàn toàn** trong khay hệ thống rồi chạy `.\Rusla.exe --safe-mode` từ PowerShell tại thư mục chứa ứng dụng. Tắt hoặc gỡ plugin gây lỗi rồi mở lại Rusla bình thường.
