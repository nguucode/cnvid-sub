# Hướng dẫn dùng china-sub

Tool này nhận một video tiếng Trung và làm ra phụ đề tiếng Việt. Bạn chỉ cần kéo video vào là chạy. Hướng dẫn dành cho máy **Windows**.

---

## Phần 1. Cài đặt (làm một lần)

### Bước 1. Giải nén

Giải nén file zip vào một thư mục có đường dẫn ngắn, ví dụ `D:\china-sub`. Không nên để trong Desktop hay thư mục có tên quá dài.

Trong thư mục sẽ có `setup.bat`, `run.bat` và vài file khác. Đừng xoá hay di chuyển riêng file nào.

### Bước 2. Tạo key Claude

Tool dùng Claude để dịch, nên mỗi người cần một "key" (mã truy cập) của riêng mình.

1. Vào https://platform.claude.com và đăng ký hoặc đăng nhập.
2. Vào mục **Billing**, nạp tiền trả trước. Mức tối thiểu là đủ dùng lâu: mỗi video vài phút chỉ tốn vài cent.
3. Vào **Settings → API Keys**, bấm **Create Key** rồi copy dãy ký tự bắt đầu bằng `sk-ant-`.

Giữ key như giữ mật khẩu. Không gửi key cho người khác, vì ai có key cũng tiêu được tiền trong tài khoản của bạn.

### Bước 3. Chạy `setup.bat`

Bấm đúp vào `setup.bat`. Một cửa sổ đen hiện ra:

1. Tool tự cài một chương trình tên **uv**, mất khoảng một phút.
2. Khi cửa sổ hỏi `Key:`, dán key vừa copy vào (chuột phải để dán) rồi bấm Enter.
3. Thấy chữ `Xong` là được. Bấm phím bất kỳ để đóng.

Nếu Windows hiện cảnh báo "Windows protected your PC", bấm **More info → Run anyway**. Cảnh báo này hiện với mọi file `.bat` tải từ mạng về.

### Bước 4 (nếu máy có card đồ họa NVIDIA)

Cập nhật driver NVIDIA lên bản mới, qua GeForce Experience hoặc trang của NVIDIA. Có card NVIDIA thì tool chạy nhanh hơn nhiều. Không có thì vẫn chạy được, chỉ chậm hơn.

---

## Phần 2. Dùng

### Dịch một video

**Kéo file video thả lên `run.bat`.** Muốn dịch nhiều video thì kéo nhiều video cùng lúc.

Một cửa sổ đen hiện ra và báo tiến độ qua từng bước, từ `[0/5]` đến `[5/5]`. Khi thấy dòng `Xong trong ...` thì bấm phím bất kỳ để đóng.

**Lần chạy đầu tiên khá lâu**, có thể 10–20 phút, vì tool phải tải về khoảng 1–3 GB. Từ lần thứ hai trở đi thì nhanh: một video vài phút thường xong trong 5–10 phút.

### Kết quả

Các file mới nằm **cạnh video**, cùng tên với video:

| File | Dùng để làm gì |
|---|---|
| `tên-video.srt` | Phụ đề tiếng Việt. Mở video bằng VLC hay PotPlayer là phụ đề tự hiện. Cũng nạp được vào CapCut, Premiere, YouTube. |
| `tên-video.ass` | Phụ đề tiếng Việt có kiểu chữ. Nếu video có sẵn chữ Trung in trên hình, file này **che chữ Trung bằng một dải đen** rồi hiện chữ Việt lên. Dùng được với VLC, PotPlayer, CapCut. |
| `tên-video.csv` | Bảng gồm thời gian, câu gốc tiếng Trung, câu dịch tiếng Việt và ghi chú. Mở bằng Excel. |
| `tên-video.summary.md` | Tóm tắt nội dung video, kèm những chỗ phụ đề chưa rõ. Mở bằng Notepad. |
| `tên-video.glossary.md` | Danh sách nhân vật, cách xưng hô, tên riêng mà bản dịch đã dùng. |

Muốn xem video kèm phụ đề: để file `.srt` (hoặc `.ass`) cùng thư mục với video rồi mở video bằng **VLC**. Nếu có cả hai file, VLC có thể chọn file `.srt`. Muốn dùng bản che chữ Trung thì vào menu **Subtitle → Add Subtitle File** và chọn file `.ass`.

### Sửa bản dịch

1. Mở file `.csv` bằng Excel.
2. Sửa chữ ở cột **vi**. Đừng sửa cột `id`, đừng thêm hay xoá dòng.
3. Lưu bằng **File → Save As**, chọn kiểu **CSV UTF-8 (Comma delimited)**, giữ nguyên tên file.
4. Kéo file `.csv` thả lên `run.bat`.

Tool sẽ làm lại file `.srt` và `.ass` theo bản đã sửa, mất vài giây, không dịch lại. Video phải nằm cùng thư mục với file `.csv`.

### Đưa phụ đề vào video để đăng mạng

TikTok, Facebook, Reels không nhận file phụ đề rời. Muốn đăng lên đó, mở video trong **CapCut**, nhập file `.srt` hoặc `.ass` vào phần phụ đề, rồi xuất video mới.

---

## Phần 3. Khi gặp lỗi

Chụp màn hình cửa sổ đen gửi cho người đưa tool cho bạn. Một số lỗi thường gặp:

| Cửa sổ báo | Cách xử lý |
|---|---|
| `Chua cai uv` | Chạy lại `setup.bat`. Nếu vẫn báo vậy, khởi động lại máy rồi thử lại. |
| `Chưa có key Claude API` | Chạy lại `setup.bat` và dán key. Sau đó đóng mọi cửa sổ đen rồi thử lại. |
| Lỗi có chữ `401` hoặc `authentication` | Key sai hoặc đã bị xoá. Tạo key mới rồi chạy lại `setup.bat`. Nếu `setup.bat` báo "Da co ANTHROPIC_API_KEY", nhờ người đưa tool hướng dẫn đổi key. |
| Lỗi có chữ `credit` hoặc `billing` | Tài khoản Claude hết tiền. Nạp thêm ở mục Billing. |
| Lỗi có chữ `cudnn`, `cublas` hoặc `.dll` | Lỗi card đồ họa. Kéo video vào **`run-cpu.bat`** thay cho `run.bat`. Tool sẽ chạy bằng CPU, chậm hơn nhưng vẫn ra kết quả. |
| `Không đọc được lời thoại nào` | Video không có tiếng nói tiếng Trung và cũng không có chữ Trung trên hình. |
| Phụ đề lệch giờ, sai câu, sai tên nhân vật | Sửa trong file `.csv` theo mục "Sửa bản dịch" ở trên. |

Muốn chạy lại từ đầu cho một video, xoá các file `tên-video.zh.ocr.json` / `tên-video.zh.asr.json` cạnh video rồi kéo video vào lại.
