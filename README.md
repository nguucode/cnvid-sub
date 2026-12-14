# china-sub

Việt sub video tiếng Trung. Một file `china-sub.exe` viết bằng Rust: kéo video vào là chạy, ra `<tên video>.csv` cạnh video, gồm phụ đề gốc và bản dịch kèm timestamp.

| id | start | end | zh | vi | note |
|---|---|---|---|---|---|
| 1 | 00:00:01.240 | 00:00:03.100 | 要搬也是你们黑头发的搬 | … | |

CSV lưu UTF-8 có BOM, mở thẳng bằng Excel không lỗi font. Cột `note` ghi chỗ nghi nguồn sai, chỗ đã sửa ở lượt soát, và lỗi do kiểm tự động tìm ra.

## Cài

Mở PowerShell và chạy:

```powershell
irm https://raw.githubusercontent.com/nguucode/china-sub/main/install.ps1 | iex
```

Script cài mọi thứ cần thiết cho người dùng hiện tại, không cần quyền admin:

- tải `china-sub.exe` vào `%LOCALAPPDATA%\Programs\china-sub` và thêm thư mục đó vào PATH;
- cài ffmpeg và Visual C++ runtime bằng winget nếu máy chưa có;
- chạy `china-sub --setup` để tải sẵn model OCR và model nhận dạng giọng nói (khoảng 600 MB) vào `%LOCALAPPDATA%\china-sub\models`.

Cách khác: tải `china-sub.exe` ở trang [Releases](https://github.com/nguucode/china-sub/releases), tự cài ffmpeg (`winget install Gyan.FFmpeg`), rồi chạy `china-sub --setup`.

Để dịch, tool cần một trong hai:

- biến môi trường `ANTHROPIC_API_KEY` (key Claude API), hoặc
- Claude Code đã cài và đăng nhập. Khi đó tool dịch qua `claude -p`, tính vào gói subscription.

## Dùng

- Kéo một hoặc nhiều video thả vào `china-sub.exe`.
- Hoặc dùng dòng lệnh: `china-sub "D:\video\abc.mp4"`.

Hướng dẫn từng bước cho người không rành máy tính, kể cả cách xử lý lỗi: [HUONG-DAN.md](HUONG-DAN.md).

## Pipeline

1. **Lấy lời gốc tiếng Trung.** Đầu tiên lấy tối đa 20 frame (10 giây một frame) để xem video có sub cứng không. Có thì đọc bằng OCR, không có thì nghe giọng nói. Video được giải mã bằng ffmpeg.
   - **OCR sub cứng:** model PP-OCRv4 chạy trên ONNX Runtime (crate [paddle-ocr-rs](https://crates.io/crates/paddle-ocr-rs)). Đọc 4 frame mỗi giây ở vùng dưới khung hình, bỏ chữ ở hai góc (thường là watermark), rồi gộp các frame cùng một câu thành một dòng. Chữ sub cứng đúng như tác giả viết, nên chính xác hơn ASR.
   - **Nhận dạng giọng nói:** [whisper.cpp](https://github.com/ggml-org/whisper.cpp) `large-v3-turbo` (bản nén q5_0) qua crate [whisper-rs](https://crates.io/crates/whisper-rs), chạy CPU. Âm thanh được cắt theo khoảng lặng bằng Silero VAD rồi nhận dạng từng đoạn, nên mỗi câu nói là một dòng và mốc giờ khớp tiếng.
   - Lời gốc được lưu vào `<video>.zh.ocr.json` hoặc `<video>.zh.asr.json`, nên lần chạy lại sẽ bỏ qua bước này.
2. **Glossary:** Claude đọc toàn bộ lời gốc, chốt thể loại, nhân vật, xưng hô và tên riêng. Glossary chỉ dùng làm ngữ cảnh cho bước dịch và soát, không ghi ra file.
3. **Dịch:** chia lô 120 dòng, mỗi lô kèm vài dòng trước và sau làm ngữ cảnh. Output là JSON theo schema, ghép lại theo `id`; dòng nào thiếu thì gửi lại.
4. **Soát đối kháng:** một lượt Claude chỉ đi tìm lỗi và sửa.
5. **Kiểm tự động:** tìm dòng dịch rỗng, dòng còn chữ Hán, dòng quá 22 ký tự/giây, rồi ghi kết quả vào `note` và xuất CSV.

Văn phong dịch theo [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md). File này được nhúng vào exe lúc build, nên sửa xong phải build lại. Lý do chọn công cụ ban đầu (bản Python) nằm trong [docs/research/zh-vi-subtitle-pipeline.md](docs/research/zh-vi-subtitle-pipeline.md).

## Tuỳ chỉnh (biến môi trường)

| Biến | Mặc định | |
|---|---|---|
| `CHINA_SUB_MODEL` | `claude-opus-5-5` | Model dịch. Đặt `claude-sonnet-5-5` cho rẻ hơn |
| `CHINA_SUB_SOURCE` | `auto` | `ocr` để luôn đọc sub cứng, `asr` để luôn nghe giọng nói |

## Build từ mã nguồn

Cần Rust (MSVC), CMake và libclang (whisper.cpp được build từ mã nguồn):

```powershell
cargo build --release
```

```powershell
.\install.ps1 -Exe target\release\china-sub.exe
```

Phát hành: gắn tag `v*` rồi push, GitHub Actions build `china-sub.exe` và đưa lên Releases.

## Chưa làm

- **Nhận dạng giọng nói bằng GPU:** hiện chỉ chạy CPU. whisper-rs có feature `cuda` và `vulkan` nhưng cần CUDA Toolkit hoặc Vulkan SDK lúc build.
- **Chuyển phồn thể sang giản thể:** bản Python dùng OpenCC, bản Rust giữ nguyên chữ như nguồn. Claude dịch được cả hai.
- **Sub cứng nằm giữa hoặc trên đầu khung hình:** OCR chỉ đọc vùng từ 55% chiều cao trở xuống. Sub đặt chỗ khác thì đặt `CHINA_SUB_SOURCE=asr`.
- **File phụ đề `.srt`/`.ass` và gắn cứng sub vào video:** không làm, tool chỉ xuất CSV.
