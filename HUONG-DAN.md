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

Một cửa sổ đen hiện ra và báo tiến độ qua từng bước, từ `[0/4]` đến `[4/4]`. Khi thấy dòng `Xong trong ...` thì bấm phím bất kỳ để đóng.

**Lần chạy đầu tiên khá lâu**, có thể 10–20 phút, vì tool phải tải về khoảng 1–3 GB. Từ lần thứ hai trở đi thì nhanh: một video vài phút thường xong trong 5–10 phút.

### Kết quả

Tool ghi ra một file **cạnh video**, cùng tên với video: `tên-video.csv`. Đây là bảng gồm thời gian, câu gốc tiếng Trung, câu dịch tiếng Việt và ghi chú. Mở bằng Excel.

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
| Phụ đề lệch giờ, sai câu, sai tên nhân vật | Mở file `.csv` bằng Excel và sửa cột **vi**. Khi lưu chọn kiểu **CSV UTF-8 (Comma delimited)**. |

Muốn chạy lại từ đầu cho một video, xoá các file `tên-video.zh.ocr.json` / `tên-video.zh.asr.json` cạnh video rồi kéo video vào lại.
