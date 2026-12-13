# china-sub

Việt sub video tiếng Trung. Kéo video vào là chạy, ra năm file cạnh video:

- `<tên video>.srt`: phụ đề tiếng Việt, mọi trình phát và app dựng video đều đọc được.
- `<tên video>.ass`: phụ đề tiếng Việt có định dạng. Nếu video có sub cứng tiếng Trung, file này vẽ dải nền đen che đúng chỗ chữ Trung rồi in chữ Việt lên đó. Đọc được bằng VLC, PotPlayer, mpv, CapCut; YouTube không đọc được.
- `<tên video>.csv`: phụ đề gốc và bản dịch kèm timestamp, xem mẫu bên dưới.
- `<tên video>.summary.md`: tóm tắt nội dung, kèm những chỗ phụ đề chưa đủ để hiểu chắc chắn.
- `<tên video>.glossary.md`: thể loại, nhân vật, bảng xưng hô, tên riêng mà bản dịch đã dùng.


| id | start | end | zh | vi | note |
|---|---|---|---|---|---|
| 1 | 00:00:01.240 | 00:00:03.100 | 要搬也是你们黑头发的搬 | … | |

CSV lưu UTF-8 có BOM, mở thẳng bằng Excel không lỗi font. Cột `note` ghi chỗ nghi nguồn sai, chỗ đã sửa ở lượt soát, và lỗi do kiểm tự động tìm ra.

## Cài một lần (Windows)

1. Giải nén thư mục `china-sub` vào chỗ nào cũng được, nên chọn đường dẫn ngắn (ví dụ `D:\china-sub`).
2. Chạy `setup.bat`. File này cài [uv](https://docs.astral.sh/uv/) rồi hỏi key Claude API. Mỗi người dùng key của riêng mình, tạo tại [platform.claude.com](https://platform.claude.com/settings/keys) và trả tiền theo lượng dùng.
3. Có card NVIDIA thì cập nhật driver mới. Không cần cài CUDA Toolkit, vì thư viện CUDA được tải qua pip.

Lần chạy đầu tải Python, các thư viện (khoảng 1 GB nếu có CUDA) và model Whisper (khoảng 1,6 GB). Những lần sau dùng lại cache.

## Dùng

- Kéo một hoặc nhiều video thả vào `run.bat` (`run-cpu.bat` nếu card đồ họa báo lỗi DLL). Hướng dẫn cho người không rành kỹ thuật: [HUONG-DAN.md](HUONG-DAN.md).
- Hoặc dùng dòng lệnh: `uv run china_sub.py "D:\video\abc.mp4"`.
- Sửa bản dịch: mở CSV bằng Excel, sửa cột `vi`, lưu lại (giữ định dạng CSV UTF-8), rồi kéo file `.csv` vào `run.bat`. Tool chỉ xuất lại `.srt`/`.ass`, không dịch lại. Video phải nằm cạnh file CSV.

## Pipeline

1. **Lấy lời gốc tiếng Trung.** Đầu tiên lấy 20 frame rải đều để xem video có sub cứng không. Có thì đọc bằng OCR, không có thì nghe giọng nói.
   - **OCR sub cứng:** dùng [RapidOCR](https://github.com/RapidAI/RapidOCR) (model PP-OCR, cùng loại với [video-subtitle-extractor](https://github.com/YaoFANGUK/video-subtitle-extractor)). Đọc 4 frame mỗi giây ở vùng dưới khung hình, bỏ chữ ở hai góc (thường là watermark), rồi gộp các frame cùng một câu thành một dòng. Chữ sub cứng đúng như tác giả viết, nên chính xác hơn ASR.
   - **Nhận dạng giọng nói:** dùng [faster-whisper](https://github.com/SYSTRAN/faster-whisper) `large-v3-turbo`. Có GPU NVIDIA thì chạy CUDA float16, không có thì chạy CPU int8 (chậm hơn nhiều).
   - Lời gốc được chuyển sang giản thể bằng OpenCC và lưu vào `<video>.zh.ocr.json` hoặc `<video>.zh.asr.json`, nên lần chạy lại sẽ bỏ qua bước này.
2. **Glossary:** Claude đọc toàn bộ lời gốc, chốt thể loại, nhân vật, xưng hô và tên riêng, rồi ghi ra `<video>.glossary.md`.
3. **Dịch:** chia lô 120 dòng, mỗi lô kèm vài dòng trước và sau làm ngữ cảnh. Output là JSON theo schema, ghép lại theo `id`; dòng nào thiếu thì gửi lại.
4. **Soát đối kháng:** một lượt Claude chỉ đi tìm lỗi và sửa.
5. **Kiểm tự động:** tìm dòng dịch rỗng, dòng còn chữ Hán, dòng quá 22 ký tự/giây, rồi ghi kết quả vào `note`.
6. **Xuất phụ đề:** ghi `.srt` và `.ass`.
7. **Tóm tắt:** Claude đọc phụ đề đã dịch và viết `<video>.summary.md`.

Văn phong dịch theo [docs/STYLE_GUIDE.md](docs/STYLE_GUIDE.md). Script nạp nguyên file này vào prompt, nên sửa file này là đổi cách dịch. Lý do chọn công cụ nằm trong [docs/research/zh-vi-subtitle-pipeline.md](docs/research/zh-vi-subtitle-pipeline.md).

## Tuỳ chỉnh (biến môi trường)

| Biến | Mặc định | |
|---|---|---|
| `CHINA_SUB_BACKEND` | `api` nếu có key, không thì `cli` | `cli` dịch qua Claude Code (`claude -p`), tính vào gói subscription, không cần API key. Máy phải cài và đăng nhập Claude Code |
| `CHINA_SUB_MODEL` | `claude-opus-5-5` | Model dịch. Đặt `claude-sonnet-5-5` cho rẻ hơn |
| `CHINA_SUB_ASR` | `large-v3-turbo` | Model Whisper. `large-v3` chậm hơn và có thể chính xác hơn |
| `CHINA_SUB_DEVICE` | tự dò | `cuda` hoặc `cpu` |
| `CHINA_SUB_SOURCE` | `auto` | `ocr` để luôn đọc sub cứng, `asr` để luôn nghe giọng nói |

## Chưa làm

- **Sub cứng nằm giữa hoặc trên đầu khung hình:** OCR chỉ đọc vùng từ 55% chiều cao trở xuống. Sub đặt chỗ khác thì đặt `CHINA_SUB_SOURCE=asr`.
- **Gắn cứng sub vào video (burn-in)** để đăng TikTok/Facebook: chưa làm, vì cần ffmpeg có libass. Tạm thời mở file `.ass` trong CapCut rồi xuất video.
- **Lỗi DLL CUDA trên Windows** (ví dụ `cudnn_ops64_9.dll`): tạm đặt `CHINA_SUB_DEVICE=cpu`, hoặc làm theo hướng dẫn Windows trong README của faster-whisper.
