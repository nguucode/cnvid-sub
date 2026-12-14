# Hướng dẫn dùng china-sub

Tool này nhận một video tiếng Trung và làm ra phụ đề tiếng Việt. Bạn chỉ cần kéo video vào là chạy. Hướng dẫn dành cho máy **Windows**.

---

## Phần 1. Cài đặt (làm một lần)

### Bước 1. Chạy lệnh cài

Bấm phím **Windows**, gõ `PowerShell`, bấm Enter. Một cửa sổ xanh hoặc đen hiện ra. Copy dòng dưới đây, dán vào cửa sổ đó (chuột phải để dán) rồi bấm Enter:

```powershell
irm https://raw.githubusercontent.com/nguucode/cnvid-sub/main/install.ps1 | iex
```

Lệnh này tự cài tool, cài thêm các chương trình tool cần (ffmpeg, Visual C++ runtime) và tải về khoảng 600 MB dữ liệu nhận dạng chữ và giọng nói. Mất 5–15 phút tuỳ mạng. Thấy dòng `Da cai: ...` là xong.

### Bước 2. Tạo key Claude

Tool dùng Claude để dịch, nên mỗi người cần một "key" (mã truy cập) của riêng mình.

1. Vào https://platform.claude.com và đăng ký hoặc đăng nhập.
2. Vào mục **Billing**, nạp tiền trả trước. Mức tối thiểu là đủ dùng lâu: mỗi video vài phút chỉ tốn vài cent.
3. Vào **Settings → API Keys**, bấm **Create Key** rồi copy dãy ký tự bắt đầu bằng `sk-ant-`.

Giữ key như giữ mật khẩu. Không gửi key cho người khác, vì ai có key cũng tiêu được tiền trong tài khoản của bạn.

### Bước 3. Lưu key vào máy

Trong cửa sổ PowerShell, gõ lệnh dưới đây, thay `sk-ant-...` bằng key của bạn, rồi bấm Enter:

```powershell
setx ANTHROPIC_API_KEY "sk-ant-..."
```

Sau đó **đóng cửa sổ PowerShell**. Key chỉ có hiệu lực với các cửa sổ mở sau lúc này.

Nếu máy đã cài Claude Code và đã đăng nhập thì bỏ qua bước 2 và 3: tool sẽ dịch qua Claude Code. Máy có Codex CLI đăng nhập bằng tài khoản ChatGPT cũng dùng được: bấm **Cài đặt**, ở mục **Dịch bằng** chọn **ChatGPT (Codex CLI)**. Máy có Antigravity CLI đăng nhập bằng tài khoản Google thì chọn **Gemini (Antigravity CLI)**. Còn nếu dùng key thì chọn **Claude API**.

---

## Phần 2. Dùng

### Dịch một video

1. Bấm phím **Windows**, gõ `china-sub`, bấm Enter. Cửa sổ của tool hiện ra.
2. Kéo video thả vào cửa sổ, hoặc bấm **Chọn video…** ở góc dưới bên phải.
3. Bấm **Dịch**. Dòng chữ vàng lớn giữa cửa sổ cho biết tool đang làm gì, góc trên bên phải là phần trăm và thời gian đã chạy. Video dài có thể chạy vài chục phút; cứ để cửa sổ mở và làm việc khác. Muốn dừng thì bấm **Huỷ**.
4. Khi hiện **Đã dịch xong**, đường dẫn file kết quả nằm ngay bên dưới. File này nằm sẵn cạnh video; bấm **Lưu bản sao…** nếu muốn lưu thêm một bản ở chỗ khác.

Hai chấm ở góc trên bên phải báo máy đã đủ ffmpeg và cách dịch đang chọn có dùng được không: xanh là được, đỏ là thiếu. Nút **Cài đặt** mở cột chọn nguồn lời gốc và cách dịch; bình thường để nguyên là được.

### Dịch nhiều video một lượt

Ở bước 2, chọn nhiều video cùng lúc: trong hộp thoại **Chọn video…** giữ phím **Ctrl** rồi bấm từng video, hoặc bôi chọn nhiều video trong thư mục rồi kéo thả cả cụm vào cửa sổ. Bấm **Dịch**, tool dịch lần lượt từng video, xong cái này mới sang cái kia.

Trong khung hình có thêm danh sách video. Mỗi dòng ghi tên video và trạng thái: **chờ**, **đang chạy**, **xong** (kèm đường dẫn file kết quả) hoặc **lỗi** (kèm lý do). Dòng tiêu đề của danh sách cho biết đang ở video thứ mấy, ví dụ "VIDEO 2 TRÊN 5". Dòng chữ vàng lớn và phần trăm là của video đang chạy.

Một video bị lỗi (ví dụ file hỏng) thì tool ghi lỗi rồi chạy tiếp video sau. Bấm **Huỷ** thì dừng video đang chạy và cả các video còn lại.

Mỗi lần chọn hoặc thả video là thay danh sách cũ bằng danh sách mới. Muốn dịch chung một lượt thì chọn tất cả trong một lần.

### Hết token thì chạy tiếp

Tool lưu lại phần đã dịch sau mỗi đoạn. Nên nếu đang chạy mà bị dừng (bạn bấm Huỷ, mất mạng, máy tắt, hoặc tài khoản AI hết lượt dùng) thì **không mất phần đã dịch và không bị tính tiền lại phần đó**.

Khi tài khoản AI hết lượt dùng, cửa sổ hiện **Tạm dừng: model hết lượt dùng**. Các video chưa dịch vẫn nằm trong danh sách ở trạng thái **chờ**. Bạn làm một trong hai cách:

- Đợi tới lúc tài khoản dùng lại được (gói thuê bao thường hồi sau vài giờ), rồi bấm **Dịch tiếp**. Cứ để cửa sổ mở trong lúc đợi.
- Bấm **Cài đặt**, đổi sang cách dịch khác ở mục **Dịch bằng**, rồi bấm **Dịch tiếp**.

Tool chạy tiếp từ đúng chỗ dừng. Nếu đã lỡ đóng cửa sổ thì mở lại tool, chọn lại các video chưa xong rồi bấm **Dịch**: tool vẫn chạy tiếp từ chỗ dừng của từng video. Đừng chọn lại video đã có file `.csv`, vì tool sẽ dịch lại video đó từ đầu.

Trong lúc dịch dở, cạnh video có file `tên-video.vi.json`. Đó là phần đã dịch được lưu tạm; đừng xoá. Dịch xong tool tự xoá nó.

Máy không có card đồ họa thì video không có chữ Trung in sẵn trên hình sẽ chạy rất lâu, vì tool phải nghe giọng nói bằng CPU.

### Kết quả

Tool ghi ra một file **cạnh video**, cùng tên với video: `tên-video.csv`. Đây là bảng gồm thời gian, câu gốc tiếng Trung, câu dịch tiếng Việt và ghi chú. Mở bằng Excel.

---

## Phần 3. Khi gặp lỗi

Khi có lỗi, cửa sổ hiện **Không dịch được** kèm lý do bên dưới. Chụp màn hình cửa sổ gửi cho người đưa tool cho bạn. Một số lỗi thường gặp:

| Thông báo | Cách xử lý |
|---|---|
| Không thấy `china-sub` trong Start Menu | Chạy lại lệnh cài ở Phần 1. |
| `Không chạy được ffmpeg` | Chạy `winget install Gyan.FFmpeg` trong PowerShell, mở cửa sổ mới rồi thử lại. |
| `Chưa có API key` | Bấm **Cài đặt** rồi nhập key, hoặc chọn **App AI đã đăng nhập trên máy**. |
| `Không thấy Claude Code CLI` / `Không thấy Codex CLI` / `Không thấy Antigravity CLI` | Cài app tương ứng và đăng nhập, hoặc bấm **Cài đặt** để chọn cách dịch khác. |
| Lỗi có chữ `401` hoặc `authentication` | Key sai hoặc đã bị xoá. Tạo key mới rồi chạy lại lệnh `setx` ở bước 3. |
| Lỗi có chữ `credit` hoặc `billing` | Tài khoản Claude hết tiền. Nạp thêm ở mục Billing, rồi bấm **Dịch tiếp**. |
| **Tạm dừng: model hết lượt dùng** | Tài khoản AI hết lượt dùng. Phần đã dịch vẫn còn. Xem mục "Hết token thì chạy tiếp" ở Phần 2. |
| `Không đọc được lời thoại nào` | Video không có tiếng nói tiếng Trung và cũng không có chữ Trung trên hình. |
| Phụ đề lệch giờ, sai câu, sai tên nhân vật | Mở file `.csv` bằng Excel và sửa cột **vi**. Khi lưu chọn kiểu **CSV UTF-8 (Comma delimited)**. |

Muốn chạy lại từ đầu cho một video, xoá các file `tên-video.zh.ocr.json` / `tên-video.zh.asr.json` và `tên-video.vi.json` (nếu có) cạnh video rồi kéo video vào lại.
