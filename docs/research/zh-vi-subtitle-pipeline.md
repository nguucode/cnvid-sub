# Pipeline video tiếng Trung → CSV (start, end, zh, vi)

Ngày nghiên cứu: 2026-12-13. Chỉ dùng nguồn primary (docs chính thức, README/source GitHub, model card Hugging Face). Chỗ nào nguồn không nói rõ thì ghi "chưa xác minh".

## TL;DR

**Target: Windows + NVIDIA GPU, fallback CPU** (đổi scope từ macOS ngày 2026-12-13). Một file Python duy nhất chạy bằng `uv run` (PEP 723 inline deps), kèm `run.bat` để kéo-thả video vào. Pipeline: video → `faster-whisper` (đọc thẳng `.mp4` qua PyAV, **không cần cài ffmpeg**; `large-v3-turbo`, `language="zh"`, `vad_filter=True`; CUDA float16, không có GPU thì CPU int8) → `opencc` t2s → Claude Messages API (batch segment, structured output JSON theo `id`) → `csv` với `encoding="utf-8-sig"`. CUDA libs lấy qua pip wheel `nvidia-cublas-cu12` + `nvidia-cudnn-cu12` (có `win_amd64`), nạp bằng `os.add_dll_directory`. Người dùng chỉ cài uv và đặt `ANTHROPIC_API_KEY` một lần. Chi tiết ở §7–§8. Chuyển sang SenseVoice/FunASR nếu CER tiếng Trung của Whisper không đạt. Chuyển sang OCR (video-subtitle-extractor, có bản Windows) chỉ khi video có hardsub và audio bẩn hoặc chỉ có nhạc nền.

---

## 1. Tách audio (ffmpeg)

```bash
ffmpeg -i input.mp4 -vn -ac 1 -ar 16000 -c:a pcm_s16le audio.wav
```

- `-vn`: bỏ video stream ("disables video recording"). `-ac`: "Set the number of audio channels". `-ar`: "Set the audio sampling frequency". `-c:a`: chọn encoder cho audio stream. Nguồn: https://ffmpeg.org/ffmpeg.html
- **Windows: với faster-whisper có thể bỏ hẳn bước này.** README: "FFmpeg does **not** need to be installed on the system", audio được decode bằng PyAV, gói này bundle sẵn thư viện FFmpeg. https://github.com/SYSTRAN/faster-whisper. Chỉ cần ffmpeg CLI nếu dùng whisper.cpp hoặc API hosted (cách lấy ffmpeg trên Windows: §7.3).
- 16 kHz mono là định dạng các model Whisper/FunASR dùng nội bộ. Thực tế `openai-whisper`, `mlx-whisper` tự gọi ffmpeg nên có thể đưa thẳng `.mp4` vào (README yêu cầu cài ffmpeg: https://github.com/openai/whisper, https://github.com/ml-explore/mlx-examples/tree/main/whisper). Bước tách riêng vẫn đáng giữ vì: (a) whisper.cpp cần WAV 16 kHz, (b) API hosted giới hạn 25 MB nên cần file nhỏ hoặc cắt chunk (https://developers.openai.com/api/docs/guides/speech-to-text).

## 2. ASR tiếng Trung có timestamp

### 2.1 openai-whisper (reference implementation)

- Cài: `pip install -U openai-whisper` + ffmpeg. License MIT cho cả code và weights. https://github.com/openai/whisper
- Model: `turbo` (809M, ~8x nhanh hơn large) là bản tối ưu của large-v3, "minimal accuracy loss"; turbo không dùng được cho `--task translate`. Độ chính xác "varies widely depending on the language", không đưa con số riêng cho tiếng Trung trong README, trỏ sang bảng WER/CER theo ngôn ngữ và Appendix D paper https://arxiv.org/abs/2212.04356. https://github.com/openai/whisper
- Timestamp: segment mặc định; word-level qua `--word_timestamps` (ghi "experimental"). Output format: `txt, vtt, srt, tsv, json, jsonl`. https://raw.githubusercontent.com/openai/whisper/main/whisper/transcribe.py
- Chống hallucination: `--condition_on_previous_text` (default True, đặt False để giảm lặp), `--no_speech_threshold` (0.6), `--compression_ratio_threshold` (2.4), `--hallucination_silence_threshold` (cần `--word_timestamps True`). Không có VAD tích hợp. Nguồn như trên.
- Apple Silicon: README không nói gì về MPS/Metal. Không phải lựa chọn nhanh trên Mac.

### 2.2 faster-whisper (CTranslate2)

- Cài: `pip install faster-whisper`. MIT. https://github.com/SYSTRAN/faster-whisper
- Tốc độ (README, 13 phút audio): large-v2 trên RTX 3070 Ti: openai-whisper 2m23s vs faster-whisper fp16 1m03s, batched 17s; small trên CPU i7-12700K: 6m58s vs int8 1m42s.
- Timestamp: segment + `word_timestamps=True`. VAD: `vad_filter=True` dùng Silero VAD, mặc định chỉ cắt khoảng lặng > 2s, chỉnh qua `vad_parameters`.
- Không cần ffmpeg (PyAV). Python ≥3.9. `BatchedInferencePipeline` là "drop-in replacement" cho `WhisperModel.transcribe`, ví dụ README dùng `batch_size=16`, float16, model `turbo`. https://github.com/SYSTRAN/faster-whisper
- **Windows + NVIDIA**: GPU cần cuBLAS cho CUDA 12 và cuDNN 9; `ctranslate2` mới nhất chỉ hỗ trợ CUDA 12 + cuDNN 9 (CUDA 11/cuDNN 8 thì pin `ctranslate2==3.24.0`; CUDA 12/cuDNN 8 thì `4.4.0`). Cách cài bằng pip (`nvidia-cublas-cu12`, `nvidia-cudnn-cu12==9.*`) được README ghi **"Linux only"** vì dựa vào `LD_LIBRARY_PATH`; cho Windows README chỉ sang archive thư viện của Purfview (whisper-standalone-win), giải nén rồi đặt vào thư mục có trong `PATH`. https://github.com/SYSTRAN/faster-whisper
- Tuy vậy, pip wheel Windows **có tồn tại**: `nvidia-cudnn-cu12` 9.29.0.40 có `win_amd64` (698 MB) https://pypi.org/project/nvidia-cudnn-cu12/#files; `nvidia-cublas-cu12` có `win_amd64` cho đến 12.9.2.10, riêng bản mới nhất 12.9.3.13 chỉ có wheel Linux https://pypi.org/project/nvidia-cublas-cu12/#files → phải pin version có wheel Windows. Vì Python ≥3.8 không tìm DLL phụ thuộc qua `PATH`, phải gọi `os.add_dll_directory()` ("Add a path to the DLL search path... used when resolving dependencies for imported extension modules") trỏ vào thư mục chứa DLL của các wheel `nvidia-*` trước khi import `faster_whisper`. https://docs.python.org/3/library/os.html. Tên thư mục DLL trong wheel (`nvidia/cublas/bin`?) chưa xác minh, phải kiểm tra khi cài lần đầu.
- `ctranslate2` 4.9.3 có wheel `win_amd64` cho cp39–cp315 https://pypi.org/project/ctranslate2/#files; docs CTranslate2: "The Linux and Windows Python wheels support GPU execution", Windows cần Visual C++ runtime. (Trang docs này còn ghi cuDNN 8, mâu thuẫn với README faster-whisper ghi cuDNN 9; tin README vì mới hơn.) https://opennmt.net/CTranslate2/installation.html
- **CPU fallback**: `device="cpu", compute_type="int8"`. Số liệu README duy nhất cho CPU là model `small`: 13 phút audio mất 1m42s trên i7-12700K 8 threads (int8), so với 6m58s của openai-whisper fp32. Không có số liệu CPU cho large/turbo; turbo trên CPU sẽ chậm hơn nhiều (suy luận).
- **Bản standalone**: Purfview Faster-Whisper-XXL cung cấp `faster-whisper-xxl.exe` cho Windows 10, tự dùng GPU nếu phát hiện CUDA, có nhiều VAD (silero v3–v5, pyannote...). https://github.com/Purfview/whisper-standalone-win. Asset Windows mới nhất là `Faster-Whisper-XXL_r245.4_windows.7z` (GitHub releases API). README không nói license và output format; là exe đóng, nên chỉ đáng dùng nếu cài CUDA libs bằng pip thất bại.

### 2.3 mlx-whisper (Apple MLX)

- Chỉ chạy trên Apple Silicon, loại khỏi khuyến nghị sau khi đổi sang Windows. https://github.com/ml-explore/mlx-examples/tree/main/whisper

### 2.4 whisper.cpp

- Apple Silicon "first-class citizen": NEON, Accelerate, Metal, Core ML; encoder chạy trên ANE qua Core ML cho "significant speed-up". MIT. Build bằng CMake. https://github.com/ggml-org/whisper.cpp
- CLI có sẵn `-ocsv` (CSV), `-osrt`, `-oj/-ojf` (JSON), `-l zh`, `--prompt`, `--carry-initial-prompt`, `-ml` (max chars/segment), `-sow`, và VAD Silero (`--vad -vm <model>`, threshold, min silence...). https://github.com/ggml-org/whisper.cpp/tree/master/examples/cli
- **Windows prebuilt**: tag v1.9.6 (2026-11-23) không đính kèm binary; binary nằm ở các nightly build, ví dụ `b5907` (2026-11-20) có `whisper-bin-x64.zip` (CPU), `whisper-blas-bin-x64.zip` (OpenBLAS), `whisper-bin-win-cuda-11.8.0-x64.zip`, `whisper-bin-win-cuda-12.4.0-x64.zip`, cùng các bản arm64/Win32. **Không có bản Vulkan prebuilt** (muốn Vulkan phải tự build). Nguồn: GitHub releases API của https://github.com/ggml-org/whisper.cpp/releases
- Ưu: exe tự chứa, không cần Python cho bước ASR. Nhược: phải tải model GGML riêng, cần ffmpeg để ra WAV 16 kHz, vẫn phải có code dịch và ghép CSV, nên `-ocsv` không tiết kiệm nhiều. Trên Windows, lợi thế Metal/Core ML không còn ý nghĩa.

### 2.5 FunASR / SenseVoice / Paraformer (Alibaba)

- **SenseVoiceSmall**: non-autoregressive, README nói nhanh hơn Whisper-Small >5x và Whisper-Large 15x; model card: "70ms to process 10 seconds of audio". Với tiếng Trung và Quảng Đông, README nói SenseVoice-Small "has advantages" so với Whisper (AISHELL-1/2, WenetSpeech); số liệu chỉ có trong ảnh. Hỗ trợ zh, yue, en, ja, ko. https://github.com/FunAudioLLM/SenseVoice, https://huggingface.co/FunAudioLLM/SenseVoiceSmall
- Timestamp: FSMN-VAD cắt câu; `output_timestamp=True` cho `[start_ms, end_ms]` theo từng token/word. Output có tag emotion/event, cần qua `rich_transcription_postprocess`. https://github.com/FunAudioLLM/SenseVoice
- **Paraformer-zh** (220M): Model Zoo ghi "ASR + timestamps"; pipeline mẫu `vad_model="fsmn-vad"`, `punc_model="ct-punc"`, kết quả câu trong `result[0]["sentence_info"]` (start/end ms, sentence). Có thêm Fun-ASR-Nano (800M, zh/en/ja + phương ngữ). FunASR README cũng nói runtime llama.cpp của họ có CER tiếng Trung "~3× lower" so với whisper.cpp. https://github.com/modelscope/FunASR
- Cài: cài PyTorch + torchaudio trước, rồi `pip install -U funasr` (README pin `funasr==1.4.29`). https://github.com/modelscope/FunASR
- License: code MIT; weights theo FunASR Model Open Source License, maintainer nói dùng thương mại được nếu tuân thủ license model. https://github.com/FunAudioLLM/SenseVoice
- Windows: cả hai README không nói gì riêng về Windows (không xác nhận, không loại trừ); ví dụ dùng `device="cpu"` hoặc `"cuda"`, chỉ dùng CUDA khi `torch.cuda.is_available()`. https://github.com/modelscope/FunASR. Phụ thuộc chính là PyTorch, mà PyTorch có CUDA build cho Windows; với uv, gắn `torch` vào index `https://download.pytorch.org/whl/cu1xx` bằng `[tool.uv.sources]` với marker `sys_platform == 'win32'`, hoặc `uv pip install torch --torch-backend=auto`. https://docs.astral.sh/uv/guides/integration/pytorch/. Kéo thêm torch (vài GB) nên nặng hơn hẳn faster-whisper.
- Ưu điểm phụ: output vốn là chữ giản thể (model train cho Mandarin đại lục), tránh vấn đề phồn/giản của Whisper (suy luận, chưa có câu chữ trong nguồn).

### 2.6 Hosted: OpenAI audio transcription API

- `verbose_json` và `timestamp_granularities[]` (segment/word) **chỉ hỗ trợ `whisper-1`**. `gpt-4o-transcribe` / `gpt-4o-mini-transcribe` chỉ trả `json`, không có timestamp. `gpt-4o-transcribe-diarize` trả segment timing qua `diarized_json`, không nhận `prompt`. https://developers.openai.com/api/reference/resources/audio/subresources/transcriptions/methods/create
- **`whisper-1` deprecated, tắt ngày 2027-02-26.** File tối đa 25 MB. https://developers.openai.com/api/docs/guides/speech-to-text
- Kết luận: route hosted có timestamp sắp hết hạn; không nên xây trên nó.

### 2.7 Vấn đề Phồn thể / Giản thể

- Maintainer Whisper: model "may transcribe in either form since it was trained on both", khuyên dùng thư viện convert là cách đơn giản. https://github.com/openai/whisper/discussions/987
- Workaround prompt `initial_prompt="以下是普通话的句子。"` được nêu trong https://github.com/openai/whisper/discussions/277, nhưng có người báo không hiệu quả trên large-v3. Prompt chỉ tính 224 token cuối. https://developers.openai.com/cookbook/examples/whisper_prompting_guide
- Lưu ý: `initial_prompt` chỉ áp dụng cho window đầu tiên trừ khi bật `carry_initial_prompt`. https://raw.githubusercontent.com/openai/whisper/main/whisper/transcribe.py
- Fix chắc chắn: hậu xử lý bằng OpenCC. `pip install opencc`; `opencc.OpenCC('t2s.json').convert(text)`. Apache-2.0. https://github.com/BYVoid/OpenCC
- Khuyến nghị: dùng cả hai, prompt để kéo về giản thể và có dấu câu, OpenCC làm lưới an toàn.

### Bảng so sánh nhanh

| Option | Cài | Timestamp | Apple Silicon | Mandarin | VAD/anti-hallucination |
|---|---|---|---|---|---|
| openai-whisper | pip + ffmpeg + torch | segment, word (exp.) | torch CUDA | baseline | thresholds, không VAD |
| **faster-whisper** | pip, không cần ffmpeg | segment, word | CUDA 12 + cuDNN 9 (pip wheel `win_amd64`), CPU int8 | = Whisper | Silero VAD |
| mlx-whisper | pip | segment, word | không chạy | = Whisper | n/a |
| whisper.cpp | tải zip prebuilt | segment, `-ocsv` | prebuilt CPU/BLAS/CUDA 11.8/12.4, không có Vulkan | = Whisper | Silero VAD |
| SenseVoice / Paraformer | torch + funasr | câu (VAD), token | torch CUDA, README không nói Windows | README nói tốt hơn Whisper | FSMN-VAD |
| OpenAI whisper-1 | API key | segment, word | n/a | = Whisper | n/a, tắt 2027-02-26 |

(Cột "Windows" thay cột "Apple Silicon" sau khi đổi scope.)

## 3. Hardsub (chữ cứng trên màn hình)

- **video-subtitle-extractor** (YaoFANGUK): OCR local trên PaddlePaddle, xuất SRT/TXT, khử dòng trùng, hỗ trợ giản thể/phồn thể + 87 ngôn ngữ, GUI + CLI, phải chọn vùng phụ đề. macOS được liệt kê nhưng route ONNX cho Apple Silicon "未测试" (chưa test); chế độ Accurate "非常慢". Apache-2.0. https://github.com/YaoFANGUK/video-subtitle-extractor
- **VideoSubFinder**: chỉ phát hiện frame có chữ + timing và xuất ảnh đã làm sạch; OCR phải dùng tool ngoài. Windows/Linux, không có macOS; bản cuối 6.10 (2023-05-01). GPLv2. https://sourceforge.net/projects/videosubfinder/
- **Windows**: video-subtitle-extractor có bản đóng gói sẵn. Release 2.2.0 (2026-04-04): `VSE_v2.2.0_windows_x64_cpu_Setup.exe` (chỉ CPU). Release 2.0.3 (2025-04-24) có bản `windows-cpu`, `windows-directml` (GPU không cần CUDA), và `windows-nvidia-cuda-10.2/11.8/12.3`. Nguồn: GitHub releases API của https://github.com/YaoFANGUK/video-subtitle-extractor
- PaddlePaddle trên Windows: pip 64-bit, Python 3.9–3.13; CPU `paddlepaddle` 3.3.0; GPU `paddlepaddle-gpu` 3.2.2 cho CUDA 11.8 / 12.6 / 12.9 (index `https://www.paddlepaddle.org.cn/packages/stable/cu126/`...), yêu cầu GPU có compute capability > 7.5. https://www.paddlepaddle.org.cn/documentation/docs/en/install/pip/windows-pip_en.html. `pip install paddleocr`, Python ≥3.9. https://www.paddleocr.ai/latest/en/version3.x/installation.html
- Đánh giá: đáng làm chỉ khi audio không dùng được (nhạc nền, voice-over khác ngôn ngữ, lồng tiếng AI khó nghe). Với Douyin có giọng nói rõ, ASR đơn giản hơn nhiều. Nếu cần, chạy video-subtitle-extractor riêng ra SRT rồi đưa SRT vào bước dịch; không nhúng vào pipeline chính lúc đầu.

## 4. Dịch zh → vi

| Option | Chất lượng/giới hạn (theo nguồn) | Chi phí |
|---|---|---|
| **Claude API** | LLM, dịch có ngữ cảnh cả đoạn hội thoại. Structured outputs: `output_config.format = {type: "json_schema", schema}` đảm bảo JSON đúng schema, không cần beta header; Python có `client.messages.parse(output_format=PydanticModel)`. Hỗ trợ Haiku 5.5, Sonnet 5.5, Opus 5.5... https://platform.claude.com/docs/en/build-with-claude/structured-outputs | Haiku 5.5: $0.10 / $0.50 per MTok in/out (prompt ≤100k); Sonnet 5.5: $2 / $10; Batch API giảm 50%. https://platform.claude.com/docs/en/about-claude/pricing |
| **Google Cloud Translation** | Hỗ trợ `zh`/`zh-CN` và `vi` cho cả NMT và Translation LLM. https://docs.cloud.google.com/translate/docs/languages. Dịch từng câu, không có ngữ cảnh hội thoại. | NMT $20 / 1M ký tự, 500k ký tự đầu mỗi tháng miễn phí; Translation LLM $10 in + $10 out / 1M ký tự. https://cloud.google.com/translate/pricing |
| **NLLB-200** (local) | License **CC-BY-NC** (phi thương mại), "research model... not released for production deployment", dịch từng câu, input tối đa 512 token. https://huggingface.co/facebook/nllb-200-distilled-600M | Miễn phí, chạy local |
| **argos-translate** | Không có package zh→vi trực tiếp; index chỉ có `zh_en` và `en_vi`, nên phải pivot qua tiếng Anh, README thừa nhận pivot "at the cost of some loss of translation quality". MIT/CC0. https://raw.githubusercontent.com/argosopentech/argospm-index/main/index.json, https://github.com/argosopentech/argos-translate | Miễn phí, offline |

Cách giữ alignment với Claude: gửi một batch kiểu `[{"id": 0, "zh": "..."}, ...]` (ví dụ 50-100 segment/lần, kèm vài segment trước làm context), schema yêu cầu `{"items": [{"id": int, "vi": string}]}`; sau đó join theo `id` và assert đủ số lượng, không tin vào thứ tự. Structured outputs đảm bảo hình dạng JSON chứ không đảm bảo đủ id, nên vẫn cần kiểm tra và retry phần thiếu.

Ước lượng chi phí (suy luận): video 10 phút khoảng vài nghìn ký tự Trung, cỡ vài nghìn token mỗi chiều; với Haiku 5.5 chỉ cỡ một phần mười cent, Sonnet 5.5 cỡ vài cent. Chi phí không phải yếu tố quyết định; chất lượng mới là.

## 5. Dự án open-source end-to-end

| Repo | Làm gì | zh→vi | Export | License | Hoạt động |
|---|---|---|---|---|---|
| VideoLingo https://github.com/Huanshere/VideoLingo | ASR (mặc định Qwen3-ASR + ForcedAligner, MLX trên Apple Silicon), cắt câu, dịch bằng LLM (OpenAI-compatible, JSON), dubbing; UI Streamlit | Input có Chinese; target vi không được liệt kê trong README (chưa xác minh, LLM về lý thuyết dịch được) | file phụ đề + video; README không nói CSV | Apache-2.0 | 19.6k stars, 1,097 commits; không thấy ngày release |
| pyVideoTrans https://github.com/jianchang512/pyvideotrans | ASR (faster-whisper, WhisperX, Qwen3-ASR...), dịch (Claude, DeepSeek, Google, M2M100...), TTS, diarization | Không liệt kê target trong README (chưa xác minh) | SRT; không đề cập CSV | GPL-3.0 | 20.1k stars, 2,144 commits; prebuilt chỉ Windows, macOS chạy từ source |
| Subtitle Edit https://github.com/SubtitleEdit/subtitleedit | Editor phụ đề; speech-to-text, dịch, OCR qua dịch vụ online tuỳ chọn | Không nêu engine | README không nói CSV | MIT | 15.3k stars, có bản .dmg cho macOS 13+ Apple Silicon |
| auto-subtitle https://github.com/m1guelpf/auto-subtitle | ffmpeg + Whisper, burn sub vào video | Chỉ dịch sang tiếng Anh (`--task translate`) | Video đã burn sub | MIT | 12 commits, gần như không phát triển |

Kết luận: không tool nào xuất thẳng CSV 4 cột như yêu cầu. VideoLingo/pyVideoTrans là app lớn (UI, TTS, dubbing) để giải bài toán to hơn nhiều; dùng chúng rồi convert SRT → CSV vẫn phải viết code. Script tự viết ~100 dòng là ít phụ thuộc hơn.

## 6. CSV gotchas

- Mở file với `newline=''`, nếu không xuống dòng trong field quoted bị hỏng và có thể thêm `\r`. Default quoting là `QUOTE_MINIMAL` (chỉ quote field chứa delimiter, quotechar, `\r`, `\n`), đủ an toàn cho text có dấu phẩy. https://docs.python.org/3/library/csv.html
- Ghi với `encoding="utf-8-sig"`: codec này ghi BOM `EF BB BF` một lần ở đầu file. Python docs nói BOM trong UTF-8 "is discouraged", nhưng đây đúng là trường hợp ngoại lệ vì Excel. https://docs.python.org/3/library/codecs.html
- Excel mở CSV UTF-8 đúng nếu file có BOM; nếu không phải import qua Data > Get Data > From Text/CSV. https://support.microsoft.com/en-us/office/opening-csv-utf-8-files-correctly-in-excel-8a935af5-3416-4edd-ba7e-3dfd2bc4a032
- Timestamp: ghi dạng `HH:MM:SS.mmm` dạng text. Ghi số giây float dễ bị Excel format lại; dạng `00:01:02,500` (dấu phẩy SRT) dễ nhầm với delimiter ở locale dùng `;`. (Suy luận, không có nguồn primary.)

```python
import csv
with open(out, "w", newline="", encoding="utf-8-sig") as f:
    w = csv.writer(f)
    w.writerow(["start", "end", "zh", "vi"])
    w.writerows(rows)
```

## 7. Windows: đóng gói một-click và gotchas

### 7.1 Chạy bằng uv + PEP 723 (khuyến nghị)

- Khai báo deps ngay trong file `.py` bằng block `# /// script` (PEP 723); `uv run script.py` tự tạo môi trường với các deps đó, và "The Python version will download if it is not installed", tức máy không cần cài Python sẵn. Có `[[tool.uv.index]]` trong metadata cho index riêng, `exclude-newer` để đóng băng phiên bản, `uv lock --script` tạo lockfile cạnh script. https://docs.astral.sh/uv/guides/scripts/
- Cài uv trên Windows bằng một lệnh: `powershell -ExecutionPolicy ByPass -c "irm https://astral.sh/uv/install.ps1 | iex"` (đặt `uv.exe` vào `$HOME\.local\bin`) hoặc `winget install --id=astral-sh.uv -e`. Docs không nói có cần admin hay không. https://docs.astral.sh/uv/getting-started/installation/
- Nếu sau này cần torch CUDA (FunASR): dùng `[tool.uv.sources]` trỏ `torch` vào index PyTorch `cu126`/`cu128`/`cu130` với marker `sys_platform == 'win32'`. https://docs.astral.sh/uv/guides/integration/pytorch/
- Lần chạy đầu sẽ tải Python, wheels (cuDNN wheel ~700 MB) và model Whisper (~1.6 GB với turbo, suy luận theo kích thước model); các lần sau dùng cache.

### 7.2 Các phương án khác

- **Embeddable Python**: ZIP tối giản để nhúng vào app, không có pip, package bên thứ ba phải vendor tay, có file `._pth` giới hạn search path. https://docs.python.org/3/using/windows.html. Nhiều bước thủ công hơn uv mà không được gì thêm.
- **PyInstaller**: bundle interpreter + deps nên người dùng không cần Python; one-folder (mặc định) hoặc `--onefile` (giải nén vào `_MEIxxxxxx` mỗi lần chạy, khởi động chậm hơn); phải build trên chính OS/phiên bản Python đích. https://pyinstaller.org/en/stable/operating-mode.html. Với CUDA DLL hàng trăm MB, gói sẽ rất nặng và phải build trên máy Windows; chỉ đáng làm khi cần phát cho người không được phép cài uv.
- Kết luận: uv ít bước nhất (1 lệnh cài uv, sau đó chỉ kéo-thả).

### 7.3 ffmpeg trên Windows (chỉ cần nếu không dùng faster-whisper)

- faster-whisper không cần ffmpeg (PyAV), xem §1.
- Nếu cần CLI: gyan.dev liệt kê `winget install "FFmpeg (Essentials Build)"`, `winget install ffmpeg` (full), `winget install "FFmpeg (Shared)"`; build là GPLv3. https://www.gyan.dev/ffmpeg/builds/ (trang này không ghi id `Gyan.FFmpeg`; chưa xác minh id winget chính xác).
- Hoặc dùng pip: `imageio-ffmpeg` có wheel `win_amd64` chứa sẵn binary ffmpeg (BSD-2 cho package, license binary cần kiểm riêng) https://pypi.org/project/imageio-ffmpeg/; `static-ffmpeg` 3.0 (MIT, "Cross platform ffmpeg") https://pypi.org/project/static-ffmpeg/. Cách pip đi chung với uv nên không thêm bước thủ công.

### 7.4 Nhận video bằng kéo-thả

- Kéo file vào `.bat` thì Windows truyền đường dẫn file làm `%1`. Trong batch: `%~1` là "%1" đã bỏ ngoặc kép bao ngoài, `%~dp0` là ổ đĩa + thư mục của chính file .bat (để gọi script nằm cạnh nó), `%~dpn1` là đường dẫn + tên file không có đuôi (để đặt tên CSV output). https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/call
- `run.bat` tối thiểu (bản nháp, chưa chạy thử):

```bat
@echo off
chcp 65001 >nul
uv run --script "%~dp0china_sub.py" "%~1"
pause
```

`chcp 65001` và `pause` là tuỳ chọn: một cái để console hiện đúng tiếng Việt/Trung khi in ra, một cái để cửa sổ không tự đóng khi có lỗi (suy luận, không có nguồn primary).

### 7.5 Gotchas đường dẫn và encoding

- **Tên file tiếng Trung**: Python trên Windows dùng UTF-8 cho console I/O (PEP 528) và filesystem encoding (PEP 529) kể cả khi UTF-8 mode tắt, nên `sys.argv` và `open()` với tên file Unicode không có vấn đề trong Python. https://docs.python.org/3/using/windows.html. Điểm rủi ro là các tool ngoài được gọi qua subprocess hoặc qua cmd; truyền path dạng list args, không ghép chuỗi.
- **UTF-8 mode / `PYTHONUTF8`**: Python 3.15 bật UTF-8 mode mặc định (PEP 686); bản cũ hơn thì `open()` không chỉ định encoding sẽ dùng code page ANSI. Cách an toàn: luôn ghi rõ `encoding=` khi mở file (CSV đã dùng `utf-8-sig`), không phụ thuộc vào `PYTHONUTF8`. Docs khuyên không đặt `PYTHONUTF8` ở biến môi trường hệ thống vì ảnh hưởng mọi app Python 3.7+. https://docs.python.org/3/using/windows.html, https://docs.python.org/3/library/os.html
- **Long path**: MAX_PATH = 260 ký tự. Bỏ giới hạn cần registry `LongPathsEnabled=1` (admin + reboot) và app manifest `longPathAware`. https://learn.microsoft.com/en-us/windows/win32/fileio/maximum-file-path-limitation. Python không cần cấu hình thêm sau khi bật registry. https://docs.python.org/3/using/windows.html. Thực tế: ghi output cạnh video, giữ tên ngắn; chỉ hướng dẫn bật long path nếu người dùng gặp lỗi.
- **DLL CUDA**: xem §2.2: phải `os.add_dll_directory()` cho DLL của wheel `nvidia-*`, vì `PATH` không được dùng cho DLL phụ thuộc. https://docs.python.org/3/library/os.html

## 8. Khuyến nghị (Windows + NVIDIA là chính, CPU là fallback)

**Người dùng làm gì:** một lần cài uv (1 lệnh PowerShell hoặc winget) và đặt `ANTHROPIC_API_KEY` (biến môi trường, hoặc file `.env` cạnh script). Sau đó **kéo video thả vào `run.bat`**, file `<tên video>.csv` sẽ được ghi ra cạnh video. Cũng chạy được bằng lệnh `uv run china_sub.py video.mp4`. Không có bước thủ công nào giữa ASR và dịch.

**Repo gồm 2 file:** `china_sub.py` (PEP 723 inline deps) và `run.bat`.

Deps trong block PEP 723: `faster-whisper`, `nvidia-cublas-cu12` (pin bản có wheel `win_amd64`, ví dụ `==12.9.2.10`, phải kiểm tra lại khi viết code), `nvidia-cudnn-cu12==9.*`, `opencc`, `anthropic`. Pin `requires-python` về một bản cố định (ví dụ 3.12) để uv không tự chọn bản Python quá mới. Không cần ffmpeg, không cần torch.

Luồng trong `china_sub.py`:

1. Nhận path từ `sys.argv[1]`; nếu thiếu thì in hướng dẫn và thoát.
2. Thêm thư mục DLL của các wheel `nvidia-*` bằng `os.add_dll_directory()`, rồi load `WhisperModel("large-v3-turbo", device="cuda", compute_type="float16")`. Nếu lỗi (không có GPU/driver/DLL) thì fallback `device="cpu", compute_type="int8"` và in cảnh báo rằng sẽ chậm (có thể hạ xuống `small`/`medium` trên CPU, đổi lại kém chính xác hơn với tiếng Trung).
3. `transcribe(video_path, language="zh", vad_filter=True, initial_prompt="以下是普通话的句子。", condition_on_previous_text=False)`; trên GPU có thể dùng `BatchedInferencePipeline` cho nhanh hơn. Ghi chú: README faster-whisper không nhắc `initial_prompt`; tham số này có trong `WhisperModel.transcribe` của source, cần xác minh khi code.
4. `OpenCC('t2s.json').convert()` cho từng segment.
5. Claude (bắt đầu bằng Haiku 5.5, nâng lên Sonnet 5.5 nếu bản dịch cứng): gửi theo chunk, structured output `{items:[{id, vi}]}`, join theo `id`, kiểm tra đủ, retry phần thiếu.
6. Ghi `<video>.csv` bằng `csv.writer`, `encoding="utf-8-sig"`, `newline=''`, timestamp dạng `HH:MM:SS.mmm`.

**Khi nào đổi:**

- Cài CUDA libs qua pip lỗi DLL: dùng archive thư viện của Purfview (README faster-whisper chỉ tới), hoặc thay bước ASR bằng `faster-whisper-xxl.exe` / `whisper-bin-win-cuda-12.4.0-x64.zip` của whisper.cpp, rồi đọc file output.
- CER tiếng Trung kém (từ lóng, giọng địa phương, nhạc nền): đổi bước ASR sang SenseVoiceSmall hoặc Paraformer-zh qua FunASR; thêm torch CUDA bằng `[tool.uv.sources]`. Bỏ được bước OpenCC.
- Video chỉ có hardsub, audio không dùng được: chạy video-subtitle-extractor (bản Windows CPU, DirectML hoặc CUDA) ra SRT, đưa SRT vào bước 4–6.
- Cần offline hoàn toàn / không có API key: không có option local zh→vi tốt. NLLB bị CC-BY-NC và "not for production"; argos phải pivot qua tiếng Anh. Google NMT rẻ (500k ký tự/tháng miễn phí) nếu chấp nhận dịch không ngữ cảnh.
- Phải phát cho người không được cài uv: đóng gói bằng PyInstaller one-folder trên máy Windows, chấp nhận gói rất nặng vì có CUDA DLL.
- Không dùng OpenAI `whisper-1` làm nền: đây là model hosted duy nhất có timestamp và sẽ tắt ngày 2027-02-26.
