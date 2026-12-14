# china-sub

Việt sub video tiếng Trung. Một file `china-sub.exe` viết bằng Rust: kéo video vào là chạy, ra `<tên video>.csv` cạnh video, gồm phụ đề gốc và bản dịch kèm timestamp.

| id | start | end | zh | vi | note |
|---|---|---|---|---|---|
| 1 | 00:00:01.240 | 00:00:03.100 | 要搬也是你们黑头发的搬 | … | |

CSV lưu UTF-8 có BOM, mở thẳng bằng Excel không lỗi font. Cột `note` ghi chỗ nghi nguồn sai, chỗ đã sửa ở lượt soát, và lỗi do kiểm tự động tìm ra.

## Cài

Mở PowerShell và chạy:

```powershell
irm https://raw.githubusercontent.com/nguucode/cnvid-sub/main/install.ps1 | iex
```

Script cài mọi thứ cần thiết cho người dùng hiện tại, không cần quyền admin:

- tải `china-sub.exe` vào `%LOCALAPPDATA%\Programs\china-sub` và thêm thư mục đó vào PATH;
- cài ffmpeg và Visual C++ runtime bằng winget nếu máy chưa có;
- chạy `china-sub --setup` để tải sẵn model OCR và model nhận dạng giọng nói (khoảng 600 MB) vào `%LOCALAPPDATA%\china-sub\models`.

Cách khác: tải `china-sub.exe` ở trang [Releases](https://github.com/nguucode/cnvid-sub/releases), tự cài ffmpeg (`winget install Gyan.FFmpeg`), rồi chạy `china-sub --setup`.

Để dịch, tool cần một trong hai:

- **Dùng trực tiếp** app AI đã cài và đăng nhập trên máy, tính vào gói thuê bao: Claude Code (`claude -p`), Codex CLI của OpenAI đăng nhập bằng tài khoản ChatGPT (`codex exec`, cài bằng `npm i -g @openai/codex` rồi `codex login`), hoặc Antigravity CLI của Google đăng nhập bằng tài khoản Google (`agy`, cài theo antigravity.google rồi `agy login`). Hoặc
- **Dùng API**: key Claude API (biến `ANTHROPIC_API_KEY`, hoặc nhập trong Cài đặt).

Gemini dùng qua Antigravity CLI chứ không qua Gemini CLI: từ 18/06/2026 Google chuyển tài khoản miễn phí và Google AI Pro/Ultra khỏi Gemini CLI, và Gemini CLI không có cờ ép output theo JSON schema. Đường Codex và đường Antigravity viết theo tài liệu của OpenAI và Google, chưa chạy thử với tài khoản thật.

## Dùng

- **Giao diện cửa sổ:** mở `china-sub` trong Start Menu (hoặc chạy `china-sub` không tham số). Kéo video thả vào cửa sổ hoặc bấm **Chọn video…**, rồi bấm **Dịch**. Chọn hoặc thả nhiều video một lúc thì tool xếp thành hàng chờ và dịch lần lượt từng video; khung hình hiện thêm danh sách video với trạng thái của từng cái (chờ, đang chạy, xong kèm đường dẫn CSV, lỗi kèm lý do) và vị trí kiểu "Video 2 trên 5". Trong lúc chạy, khung hình hiện bước đang làm bằng một dòng chữ vàng lớn, phần trăm, thời gian đã chạy và danh sách các bước; **Huỷ** để dừng. Xong thì đường dẫn CSV hiện trong khung, **Lưu bản sao…** lưu thêm một bản ở chỗ khác. **Cài đặt** mở cột chọn nguồn lời gốc và cách dịch (API key không lưu ra đĩa).
- **Dòng lệnh:** `china-sub "D:\video\abc.mp4"`, nhận nhiều video một lúc và dịch lần lượt. Kéo video thả lên `china-sub.exe` cũng chạy theo kiểu này.

### Hết token giữa chừng thì chạy tiếp

Sau glossary, sau mỗi lô dịch và mỗi lô soát, tool ghi tiến độ vào `<video>.vi.json` cạnh video. Lượt chạy dừng giữa chừng (bấm Huỷ, mất mạng, tắt máy, model hết lượt dùng) thì chạy lại đúng video đó sẽ dùng lại glossary và bỏ qua các lô đã xong, nên không lô nào bị tính tiền hai lần. File này tự xoá khi CSV đã ghi xong, và bị bỏ qua nếu lời gốc của video đã khác đi.

Khi model báo hết lượt dùng (hết hạn mức gói thuê bao, rate limit hay quá tải của API, hết tiền), tool dừng cả hàng chờ với thông báo "Tạm dừng: model hết lượt dùng"; các video còn lại vẫn ở trạng thái chờ. Đợi hạn mức hồi lại, hoặc đổi cách dịch trong Cài đặt, rồi bấm **Dịch tiếp**. Video lỗi vì lý do khác (file hỏng) thì bị đánh dấu lỗi và tool chạy tiếp video sau. Ở dòng lệnh, tool in sẵn lệnh để chạy tiếp các video còn lại.

Tool nhận ra lỗi hết lượt dùng qua mã lỗi của Claude API và qua câu chữ trong thông báo của Claude Code / Codex CLI. Câu chữ của hai CLI chưa được kiểm bằng một lần hết hạn mức thật; nếu tool không nhận ra thì tiến độ vẫn được lưu, chỉ khác là hàng chờ chạy tiếp sang video sau (và cũng sẽ lỗi), bấm **Dịch tiếp** sau đó vẫn chạy tiếp bình thường.

Hướng dẫn từng bước cho người không rành máy tính, kể cả cách xử lý lỗi: [HUONG-DAN.md](HUONG-DAN.md).

## Pipeline

1. **Lấy lời gốc tiếng Trung.** Đầu tiên lấy 20 frame rải đều để xem video có sub cứng không. Có thì đọc bằng OCR, không có thì nghe giọng nói. Video được giải mã bằng ffmpeg.
   - **OCR sub cứng:** model PP-OCRv4 chạy trên ONNX Runtime (crate [paddle-ocr-rs](https://crates.io/crates/paddle-ocr-rs)). Đọc 4 frame mỗi giây ở vùng dưới khung hình, bỏ chữ ở hai góc (thường là watermark), rồi gộp các frame cùng một câu thành một dòng. Chữ sub cứng đúng như tác giả viết, nên chính xác hơn ASR.
   - **Nhận dạng giọng nói:** [whisper.cpp](https://github.com/ggml-org/whisper.cpp) `large-v3-turbo` (bản nén q5_0) qua crate [whisper-rs](https://crates.io/crates/whisper-rs), chạy GPU qua Vulkan (card NVIDIA, AMD, Intel đều được). Âm thanh được cắt theo khoảng lặng bằng Silero VAD rồi nhận dạng từng đoạn, nên mỗi câu nói là một dòng và mốc giờ khớp tiếng.
   - Lời gốc được lưu vào `<video>.zh.ocr.json` hoặc `<video>.zh.asr.json`, nên lần chạy lại sẽ bỏ qua bước này.
2. **Glossary:** Claude đọc toàn bộ lời gốc, chốt thể loại, nhân vật, xưng hô và tên riêng. Glossary chỉ dùng làm ngữ cảnh cho bước dịch và soát; nó nằm trong file tiến độ `<video>.vi.json` cho tới khi dịch xong.
3. **Dịch:** chia lô 120 dòng, mỗi lô kèm vài dòng trước và sau làm ngữ cảnh. Output là JSON theo schema, ghép lại theo `id`; dòng nào thiếu thì gửi lại.
4. **Soát đối kháng:** một lượt Claude chỉ đi tìm lỗi và sửa.
5. **Kiểm tự động:** tìm dòng dịch rỗng, dòng còn chữ Hán, dòng quá 22 ký tự/giây, rồi ghi kết quả vào `note` và xuất CSV.

Văn phong dịch theo [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md). File này được nhúng vào exe lúc build, nên sửa xong phải build lại. Bản đầu của tool viết bằng Python (xem lịch sử git); lý do chọn công cụ hồi đó nằm trong [docs/research/zh-vi-subtitle-pipeline.md](docs/research/zh-vi-subtitle-pipeline.md).

## Tuỳ chỉnh (biến môi trường)

| Biến | Mặc định | |
|---|---|---|
| `CHINA_SUB_MODEL` | `claude-opus-5-5` | Model dịch. Đặt `claude-sonnet-5-5` cho rẻ hơn |
| `CHINA_SUB_ENGINE` | `api` nếu có key, không thì `claude` | `claude`, `codex` hoặc `antigravity`: dùng trực tiếp CLI đã đăng nhập; `api`: Claude API |
| `CHINA_SUB_SOURCE` | `auto` | `ocr` để luôn đọc sub cứng, `asr` để luôn nghe giọng nói |

Các biến này chỉ áp dụng cho dòng lệnh; giao diện cửa sổ dùng lựa chọn trong Cài đặt.

## Build từ mã nguồn

Cần Rust (MSVC), CMake, libclang và [Vulkan SDK](https://vulkan.lunarg.com/) với biến `VULKAN_SDK` (whisper.cpp được build từ mã nguồn). Trên Windows nên đặt `CARGO_TARGET_DIR` thành một đường dẫn ngắn như `C:\t`, vì bước build shader Vulkan dễ vượt giới hạn 260 ký tự:

```powershell
cargo build --release
```

```powershell
.\install.ps1 -Exe C:\t\release\china-sub.exe
```

Phát hành: gắn tag `v*` rồi push, GitHub Actions build `china-sub.exe` và đưa lên Releases.

## Chưa làm

- **Máy không có GPU:** nhận dạng giọng nói chạy CPU rất chậm (khoảng 2 phút cho mỗi câu nói trên CPU 6 nhân). Video có sub cứng thì không bị ảnh hưởng vì dùng OCR.
- **Chuyển phồn thể sang giản thể:** bản Python dùng OpenCC, bản Rust giữ nguyên chữ như nguồn. Claude dịch được cả hai.
- **Sub cứng nằm giữa hoặc trên đầu khung hình:** OCR chỉ đọc vùng từ 55% chiều cao trở xuống. Sub đặt chỗ khác thì đặt `CHINA_SUB_SOURCE=asr`.
- **File phụ đề `.srt`/`.ass` và gắn cứng sub vào video:** không làm, tool chỉ xuất CSV.

## Giấy phép

MIT, xem file [LICENSE](LICENSE). Phông Barlow trong `assets/` theo giấy phép OFL (`assets/Barlow-OFL.txt`).
