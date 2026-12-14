# Hướng dẫn dùng china-sub

Tool này nhận một video tiếng Trung và làm ra phụ đề tiếng Việt. Bạn chỉ cần kéo video vào là chạy. Hướng dẫn dành cho máy **Windows**.

---

## Phần 1. Cài đặt (làm một lần)

### Bước 1. Chạy lệnh cài

Bấm phím **Windows**, gõ `PowerShell`, bấm Enter. Một cửa sổ xanh hoặc đen hiện ra. Copy dòng dưới đây, dán vào cửa sổ đó (chuột phải để dán) rồi bấm Enter:

```powershell
irm https://raw.githubusercontent.com/nguucode/china-sub/main/install.ps1 | iex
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

Nếu máy đã cài Claude Code và đã đăng nhập thì bỏ qua bước 2 và 3: tool sẽ dịch qua Claude Code.

---

## Phần 2. Dùng

### Dịch một video

Mở cửa sổ PowerShell mới, gõ `china-sub`, một dấu cách, rồi **kéo file video thả vào cửa sổ** (đường dẫn video tự hiện ra) và bấm Enter. Ví dụ:

```powershell
china-sub "D:\video\tap-1.mp4"
```

Cách khác: mở thư mục `%LOCALAPPDATA%\Programs\china-sub` rồi kéo video thả lên file `china-sub.exe`. Muốn dịch nhiều video thì kéo nhiều video cùng lúc.

Tool báo tiến độ qua từng bước, từ `[0/4]` đến `[4/4]`. Khi thấy dòng `Xong trong ...` là xong.

Máy không có card đồ họa thì video không có chữ Trung in sẵn trên hình sẽ chạy rất lâu, vì tool phải nghe giọng nói bằng CPU.

### Kết quả

Tool ghi ra một file **cạnh video**, cùng tên với video: `tên-video.csv`. Đây là bảng gồm thời gian, câu gốc tiếng Trung, câu dịch tiếng Việt và ghi chú. Mở bằng Excel.

---

## Phần 3. Khi gặp lỗi

Chụp màn hình cửa sổ đen gửi cho người đưa tool cho bạn. Một số lỗi thường gặp:

| Cửa sổ báo | Cách xử lý |
|---|---|
| `china-sub` không được nhận là lệnh | Đóng cửa sổ PowerShell, mở cửa sổ mới rồi thử lại. Nếu vẫn vậy, chạy lại lệnh cài ở Phần 1. |
| `Không chạy được ffmpeg` | Chạy `winget install Gyan.FFmpeg` trong PowerShell, mở cửa sổ mới rồi thử lại. |
| `Không có ANTHROPIC_API_KEY` | Làm lại bước 2 và 3 ở Phần 1, rồi mở cửa sổ PowerShell mới. |
| Lỗi có chữ `401` hoặc `authentication` | Key sai hoặc đã bị xoá. Tạo key mới rồi chạy lại lệnh `setx` ở bước 3. |
| Lỗi có chữ `credit` hoặc `billing` | Tài khoản Claude hết tiền. Nạp thêm ở mục Billing. |
| `Không đọc được lời thoại nào` | Video không có tiếng nói tiếng Trung và cũng không có chữ Trung trên hình. |
| Phụ đề lệch giờ, sai câu, sai tên nhân vật | Mở file `.csv` bằng Excel và sửa cột **vi**. Khi lưu chọn kiểu **CSV UTF-8 (Comma delimited)**. |

Muốn chạy lại từ đầu cho một video, xoá các file `tên-video.zh.ocr.json` / `tên-video.zh.asr.json` cạnh video rồi kéo video vào lại.
