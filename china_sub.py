# /// script
# requires-python = "==3.12.*"
# dependencies = [
#   "faster-whisper==1.2.*",
#   "av<19",  # av 19 bỏ tham số metadata_errors mà faster-whisper 1.2 dùng
#   "opencc-python-reimplemented==0.1.7",
#   "rapidocr-onnxruntime==1.4.4",  # OCR sub cứng (model PP-OCR, chạy trên onnxruntime)
#   "anthropic>=2.20",
#   # CUDA cho faster-whisper trên Windows. 12.9.3.13 không có wheel win_amd64.
#   "nvidia-cublas-cu12==12.9.2.10; sys_platform == 'win32'",
#   "nvidia-cudnn-cu12==9.*; sys_platform == 'win32'",
# ]
# ///
"""Video tiếng Trung -> <video>.csv (id, start, end, zh, vi, note), .srt, .ass, .glossary.md, .summary.md.

    uv run china_sub.py "video.mp4"      (hoặc kéo video thả vào run.bat)
    uv run china_sub.py "video.csv"      chỉ xuất lại .srt/.ass từ CSV (sau khi sửa bản dịch trong Excel)

Biến môi trường (tuỳ chọn):
    ANTHROPIC_API_KEY   key Claude API. Không có thì dịch qua Claude Code CLI (`claude -p`, tính vào gói subscription)
    CHINA_SUB_BACKEND   api | cli, mặc định: api nếu có key, không thì cli
    CHINA_SUB_MODEL     model dịch, mặc định claude-opus-5-5
    CHINA_SUB_ASR       model Whisper, mặc định large-v3-turbo
    CHINA_SUB_DEVICE    cuda | cpu, mặc định tự dò
    CHINA_SUB_SOURCE    auto | ocr | asr, mặc định auto: video có sub cứng tiếng Trung thì OCR, không thì nghe giọng nói
"""
import csv
import difflib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
STYLE_GUIDE = (HERE / "docs" / "STYLE_GUIDE.md").read_text(encoding="utf-8")
MODEL = os.environ.get("CHINA_SUB_MODEL", "claude-opus-5-5")
BACKEND = os.environ.get("CHINA_SUB_BACKEND") or ("api" if os.environ.get("ANTHROPIC_API_KEY") else "cli")
ASR_MODEL = os.environ.get("CHINA_SUB_ASR", "large-v3-turbo")
SOURCE = os.environ.get("CHINA_SUB_SOURCE", "auto")
OCR_STEP = 0.25      # giây giữa hai frame OCR
OCR_TOP = 0.55       # chỉ đọc phần khung hình từ 55% chiều cao trở xuống (vùng sub)
CHUNK = 120          # số dòng mỗi lượt dịch
CONTEXT = 8          # số dòng đã dịch gửi kèm làm ngữ cảnh
MAX_CPS = 22         # ký tự/giây, theo STYLE_GUIDE mục 4
HAN = re.compile(r"[㐀-鿿]")


def log(msg):
    print(msg, flush=True)


# ---------- ASR ----------

def add_cuda_dlls():
    """Python 3.8+ trên Windows không tìm DLL theo PATH: thêm thư mục bin của các wheel nvidia-*."""
    if sys.platform != "win32":
        return
    import site
    for sp in site.getsitepackages():
        for bin_dir in Path(sp).glob("nvidia/*/bin"):
            os.add_dll_directory(str(bin_dir))
            os.environ["PATH"] = str(bin_dir) + os.pathsep + os.environ["PATH"]


def pick_device():
    forced = os.environ.get("CHINA_SUB_DEVICE")
    if forced:
        return forced
    import ctranslate2
    return "cuda" if ctranslate2.get_cuda_device_count() > 0 else "cpu"


def transcribe(video):
    add_cuda_dlls()
    from faster_whisper import WhisperModel
    from opencc import OpenCC

    device = pick_device()
    compute = "float16" if device == "cuda" else "int8"
    log(f"[1/5] Nhận dạng giọng nói: {ASR_MODEL} trên {device} ({compute})"
        + ("" if device == "cuda" else ". Không thấy GPU NVIDIA, chạy CPU sẽ chậm."))
    model = WhisperModel(ASR_MODEL, device=device, compute_type=compute)
    segments, info = model.transcribe(
        str(video),
        language="zh",
        vad_filter=True,
        condition_on_previous_text=False,   # giảm lặp câu/hallucination
        initial_prompt="以下是普通话的句子。",  # đẩy Whisper ra giản thể
    )
    t2s = OpenCC("t2s")
    rows = []
    for s in segments:
        text = t2s.convert(s.text.strip())
        if text:
            rows.append({"id": len(rows) + 1, "start": s.start, "end": s.end, "zh": text})
            log(f"  {fmt_ts(s.start)} {text}")
    return rows


# ---------- OCR sub cứng ----------
# Cách làm giống video-subtitle-extractor (cắt vùng sub, OCR theo frame, gộp dòng trùng),
# nhưng dùng RapidOCR (cùng model PP-OCR) thay PaddlePaddle cho nhẹ.

def ocr_engine():
    from rapidocr_onnxruntime import RapidOCR
    return RapidOCR()


def ocr_text(eng, frame):
    """(chữ Hán của dòng sub, khung [x0, y0, x1, y1] theo pixel của frame); ("", None) nếu không có."""
    import cv2
    h, w = frame.shape[:2]
    top = int(h * OCR_TOP)
    crop = cv2.resize(frame[top:], None, fx=0.5, fy=0.5)
    res, _ = eng(crop)
    parts = []
    for box, text, score in res or []:
        cx = (box[0][0] + box[2][0]) / 2
        # Bỏ chữ rác, chữ không phải tiếng Trung và watermark ở hai góc.
        if float(score) >= 0.9 and HAN.search(text) and 0.2 * crop.shape[1] < cx < 0.8 * crop.shape[1]:
            parts.append((round(box[0][1] / 15), box[0][0], text, box))
    if not parts:
        return "", None
    xs = [int(p[0] * 2) for _, _, _, b in parts for p in b]
    ys = [int(p[1] * 2) + top for _, _, _, b in parts for p in b]
    return "".join(t for _, _, t, _ in sorted(parts, key=lambda p: p[:2])), [min(xs), min(ys), max(xs), max(ys)]


def frames_at(video, times):
    import av
    with av.open(str(video)) as c:
        s = c.streams.video[0]
        for t in times:
            c.seek(int(t / s.time_base), stream=s)
            f = next(c.decode(s), None)
            if f is not None:
                yield f.to_ndarray(format="bgr24")


def every_frame(video, step):
    """(giây, frame) cách nhau `step` giây."""
    import av
    with av.open(str(video)) as c:
        s = c.streams.video[0]
        s.thread_type = "AUTO"
        nxt = 0.0
        for f in c.decode(s):
            if f.time is None or f.time + 1e-6 < nxt:
                continue
            nxt = f.time + step
            yield f.time, f.to_ndarray(format="bgr24")


def has_hardsub(video, eng):
    """Lấy 20 frame rải đều; ≥ 30% có chữ ở vùng sub thì coi là video có sub cứng."""
    import av
    with av.open(str(video)) as c:
        dur = float(c.duration or 0) / 1e6
    times = [dur * (i + 0.5) / 20 for i in range(20)]
    hits = sum(bool(ocr_text(eng, f)[0]) for f in frames_at(video, times))
    return hits >= 6


def similar(a, b):
    return difflib.SequenceMatcher(None, a, b).ratio() >= 0.6


def ocr_subs(video, eng):
    from opencc import OpenCC
    t2s = OpenCC("t2s")
    log(f"[1/5] Đọc sub cứng trên hình (OCR, {1 / OCR_STEP:.0f} frame/giây)")
    rows, cur, shown = [], None, 0

    def close(seg):
        if not seg or seg["end"] - seg["start"] < 0.5:   # chữ nháy một frame: bỏ
            return
        text = seg["seen"].most_common(1)[0][0]
        last = rows[-1] if rows else None
        if last and similar(text, last["zh"]) and seg["start"] - last["end"] <= 0.6:
            last["end"] = seg["end"]                      # OCR hụt một frame giữa cùng một câu
            return
        rows.append({"id": len(rows) + 1, "start": seg["start"], "end": seg["end"], "zh": text, "box": seg["box"]})
        log(f"  {fmt_ts(seg['start'])} {text}")

    for t, frame in every_frame(video, OCR_STEP):
        text, box = ocr_text(eng, frame)
        text = t2s.convert(text)
        if cur and text and similar(text, cur["seen"].most_common(1)[0][0]):
            cur["end"] = t + OCR_STEP
            cur["seen"][text] += 1
            b = cur["box"]   # khung bao mọi frame của câu, để ASS che kín
            cur["box"] = [min(b[0], box[0]), min(b[1], box[1]), max(b[2], box[2]), max(b[3], box[3])]
            continue
        close(cur)
        cur = {"start": t, "end": t + OCR_STEP, "seen": Counter([text]), "box": box} if text else None
    close(cur)
    return rows


# ---------- Dịch ----------

def claude():
    if BACKEND == "cli":
        return None
    import anthropic
    return anthropic.Anthropic(max_retries=4)


def ask_json(client, system, user, schema):
    """Một request Claude trả JSON đúng schema. System prompt (style guide) được cache."""
    if BACKEND == "cli":
        return ask_json_cli(system, user, schema)
    with client.beta.messages.stream(
        model=MODEL,
        max_tokens=32000,
        betas=["server-side-fallback-2026-07-01"],
        fallbacks="default",
        system=[{"type": "text", "text": system, "cache_control": {"type": "ephemeral"}}],
        messages=[{"role": "user", "content": user}],
        output_config={"effort": "medium", "format": {"type": "json_schema", "schema": schema}},
    ) as stream:
        resp = stream.get_final_message()
    if resp.stop_reason == "refusal":
        raise RuntimeError(f"Claude từ chối: {resp.stop_details}")
    if resp.stop_reason == "max_tokens":
        raise RuntimeError("Hết max_tokens, giảm CHUNK.")
    return json.loads(next(b.text for b in resp.content if b.type == "text"))


def ask_json_cli(system, user, schema):
    """Như ask_json nhưng qua `claude -p` (Claude Code đã đăng nhập), không cần API key."""
    # ponytail: mỗi lượt một process claude, không cache system prompt giữa các lượt; đủ cho video vài phút.
    with tempfile.TemporaryDirectory() as tmp:   # cwd trống: không nạp CLAUDE.md, settings của project nào
        sp = Path(tmp) / "system.md"
        sp.write_text(system, encoding="utf-8")
        cmd = [shutil.which("claude"), "-p", "--output-format", "json", "--no-session-persistence",
               "--setting-sources", "project", "--tools", "", "--model", MODEL,
               "--system-prompt-file", str(sp), "--json-schema", json.dumps(schema)]
        for attempt in range(3):
            p = subprocess.run(cmd, input=user, capture_output=True, text=True, encoding="utf-8", cwd=tmp)
            try:
                out = json.loads(p.stdout)
            except json.JSONDecodeError:
                out = {"is_error": True, "result": (p.stderr or p.stdout)[-500:]}
            if not out.get("is_error"):
                data = out.get("structured_output")
                return data if data is not None else json.loads(out["result"])
            err = out.get("result", "")
            if "authenticate" in err or "login" in err.lower():
                sys.exit(f"Claude Code chưa đăng nhập ({err}). Chạy `claude` rồi gõ /login, xong chạy lại.")
            log(f"  claude -p lỗi, thử lại ({attempt + 1}/3): {err[:200]}")
    raise RuntimeError("claude -p lỗi 3 lần liền.")


SOURCE_NOTE = {
    "asr": "Lời gốc là kết quả nhận dạng giọng nói tự động (ASR): hay sai chữ đồng âm, không biết ai nói.",
    "ocr": "Lời gốc là sub cứng in trên video, đọc bằng OCR: chữ thường đúng như tác giả viết, "
           "đôi khi sai chữ có nét gần giống hoặc dính chữ trên hình; không biết ai nói.",
}


def system_prompt(source):
    return f"""Bạn là người dịch phụ đề video tiếng Trung sang tiếng Việt. Làm đúng theo hướng dẫn dưới đây.

{STYLE_GUIDE}

{SOURCE_NOTE[source]} Mỗi dòng có id, thời gian (giây) và chữ Hán."""


SYSTEM = None  # gán trong main() theo nguồn lời gốc

GLOSSARY_SCHEMA = {
    "type": "object",
    "properties": {"glossary_md": {"type": "string"}},
    "required": ["glossary_md"],
    "additionalProperties": False,
}

ITEMS_SCHEMA = {
    "type": "object",
    "properties": {
        "items": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "id": {"type": "integer"},
                    "vi": {"type": "string"},
                    "note": {"type": "string"},
                },
                "required": ["id", "vi", "note"],
                "additionalProperties": False,
            },
        }
    },
    "required": ["items"],
    "additionalProperties": False,
}


def lines_text(rows, field="zh"):
    return "\n".join(f'{r["id"]}\t{r["start"]:.1f}-{r["end"]:.1f}s\t{r[field]}' for r in rows)


def make_glossary(client, rows):
    log("[2/5] Đọc toàn bộ lời gốc, chốt keyword, nhân vật, xưng hô, glossary")
    out = ask_json(client, SYSTEM, f"""Đây là TOÀN BỘ lời gốc của video. Chưa dịch. Làm mục 2a–2c của hướng dẫn:
viết glossary.md (markdown, tiếng Việt) gồm: tệp keyword và hệ quả văn phong; danh sách nhân vật (tên Hán Việt, giới tính, vai); bảng xưng hô theo từng cặp nhân vật; bảng thuật ngữ, tên riêng; các chỗ nghi lời gốc bị nhận sai.

{lines_text(rows)}""", GLOSSARY_SCHEMA)
    return out["glossary_md"]


def translate(client, rows, glossary):
    log(f"[3/5] Dịch {len(rows)} dòng bằng {MODEL} ({BACKEND})")
    done = {}
    for i in range(0, len(rows), CHUNK):
        chunk = rows[i:i + CHUNK]
        prev = [dict(r, vi=done.get(r["id"], {}).get("vi", "")) for r in rows[max(0, i - CONTEXT):i]]
        nxt = rows[i + CHUNK:i + CHUNK + CONTEXT]
        want = {r["id"] for r in chunk}
        for attempt in range(3):
            todo = [r for r in chunk if r["id"] in want - done.keys()]
            if not todo:
                break
            user = f"""## glossary.md (bắt buộc theo)
{glossary}

## Ngữ cảnh: các dòng trước (đã dịch, không dịch lại)
{lines_text(prev, "vi") if prev else "(không có)"}

## Ngữ cảnh: các dòng sau (chưa dịch, chỉ để hiểu)
{lines_text(nxt) if nxt else "(không có)"}

## Cần dịch: trả đúng một item cho mỗi id dưới đây, giữ nguyên id
{lines_text(todo)}

`note`: để trống nếu không có gì; ghi ngắn gọn khi nghi nguồn sai, có chơi chữ, hay để trống bản dịch vì nguồn hỏng."""
            for it in ask_json(client, SYSTEM, user, ITEMS_SCHEMA)["items"]:
                if it["id"] in want:
                    done[it["id"]] = it
        log(f"  {min(i + CHUNK, len(rows))}/{len(rows)}")
    return done


def review(client, rows, glossary):
    log("[4/5] Soát đối kháng (G11) và sửa")
    fixes = 0
    for i in range(0, len(rows), CHUNK):
        chunk = rows[i:i + CHUNK]
        table = "\n".join(f'{r["id"]}\t{r["zh"]}\t{r["vi"]}' for r in chunk)
        out = ask_json(client, SYSTEM, f"""Bạn là người soát độc lập (G11). Chủ động tìm lỗi theo mục 5 của hướng dẫn: sai nghĩa, mất ý, bịa ý, sai xưng hô, tên riêng lệch glossary, mùi convert, còn chữ Hán, dòng quá dài.
Chỉ trả các dòng CẦN SỬA (vi là bản đã sửa, note ghi mức lỗi và lý do ngắn). Không có lỗi thì trả items rỗng.

## glossary.md
{glossary}

## id\tzh\tvi
{table}""", ITEMS_SCHEMA)
        by_id = {r["id"]: r for r in chunk}
        for it in out["items"]:
            r = by_id.get(it["id"])
            if r and it["vi"].strip() and it["vi"] != r["vi"]:
                r["vi"] = it["vi"]
                r["note"] = "; ".join(x for x in (r["note"], "soát: " + it["note"]) if x)
                fixes += 1
    log(f"  sửa {fixes} dòng")


SUMMARY_SCHEMA = {
    "type": "object",
    "properties": {"summary_md": {"type": "string"}},
    "required": ["summary_md"],
    "additionalProperties": False,
}


def summarize(client, rows, glossary):
    log("[5/5] Tóm tắt nội dung")
    table = "\n".join(f'{r["id"]}\t{fmt_ts(r["start"])}\t{r["vi"]}\t{r["note"]}' for r in rows)
    out = ask_json(client, SYSTEM, f"""Viết summary.md (markdown, tiếng Việt) cho người chưa xem video, chỉ dựa vào phụ đề đã dịch dưới đây:
1. Một câu: video nói về gì.
2. Tóm tắt nội dung theo trình tự, văn xuôi, dùng tên nhân vật theo glossary. Không thêm tình tiết phụ đề không có.
3. Mục "Chỗ chưa chắc": các điểm phụ đề không đủ để hiểu chắc chắn (không rõ ai nói, nguồn hỏng, mốc thời gian lệch...), kèm id dòng.

## glossary.md
{glossary}

## id\tthời điểm\tvi\tnote
{table}""", SUMMARY_SCHEMA)
    return out["summary_md"]


# ---------- QA + CSV ----------

def qa(rows):
    """Kiểm tự động theo STYLE_GUIDE mục 4–5. Trả số lỗi CRITICAL/HIGH."""
    bad = 0
    for i, r in enumerate(rows):
        issues = []
        if not r["vi"].strip() and "nguon_hong" not in r["note"]:
            issues.append("CRITICAL: bản dịch rỗng")
        if HAN.search(r["vi"]):
            issues.append("HIGH: còn chữ Hán")
        # Sub hiện tới khi dòng sau xuất hiện (tối đa 7 s), không chỉ trong khoảng ASR nghe thấy tiếng.
        nxt = rows[i + 1]["start"] if i + 1 < len(rows) else r["end"] + 2
        dur = max(min(max(nxt, r["end"]) - r["start"], 7), 0.1)
        if len(r["vi"]) / dur > MAX_CPS:
            issues.append(f"MEDIUM: {len(r['vi']) / dur:.0f} ký tự/giây")
        bad += sum(i.startswith(("CRITICAL", "HIGH")) for i in issues)
        if issues:
            r["note"] = "; ".join([r["note"]] + issues if r["note"] else issues)
    return bad


def fmt_ts(sec):
    ms = round(sec * 1000)
    return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02}.{ms % 1000:03}"


def write_srt(rows, path):
    def ts(sec):
        return fmt_ts(sec).replace(".", ",")
    with open(path, "w", encoding="utf-8") as f:
        n = 0
        for r in rows:
            if r["vi"]:
                n += 1
                f.write(f'{n}\n{ts(r["start"])} --> {ts(r["end"])}\n{r["vi"]}\n\n')


def write_ass(rows, path, size):
    """ASS: video có sub cứng thì vẽ dải nền đen che đúng chỗ chữ Trung rồi in chữ Việt lên; không thì sub ở đáy."""
    w, h = size
    def ts(sec):
        cs = round(sec * 100)
        return f"{cs // 360000}:{cs // 6000 % 60:02}:{cs // 100 % 60:02}.{cs % 100:02}"
    fs = round(h * 0.05)
    head = f"""[Script Info]
ScriptType: v4.00+
PlayResX: {w}
PlayResY: {h}
WrapStyle: 0
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Sub,Arial,{fs},&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,{max(2, fs // 16)},0,2,{w // 20},{w // 20},{round(h * 0.06)},1
Style: Cover,Arial,{fs},&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,3,{max(4, fs // 6)},0,5,{w // 20},{w // 20},0,1
Style: Box,Arial,{fs},&H00000000,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
    lines = []
    for r in rows:
        if not r["vi"]:
            continue
        text = r["vi"].replace("{", "(").replace("}", ")")
        start, end = ts(r["start"]), ts(r["end"])
        box = r.get("box")
        if box:
            pad = round((box[3] - box[1]) * 0.4)
            x0, y0, x1, y1 = box[0] - pad, box[1] - pad, box[2] + pad, box[3] + pad
            lines.append(f"Dialogue: 0,{start},{end},Box,,0,0,0,,{{\\p1\\pos(0,0)}}m {x0} {y0} l {x1} {y0} {x1} {y1} {x0} {y1}")
            fsize = max(round((box[3] - box[1]) * 0.85), round(h * 0.035))
            lines.append(f"Dialogue: 1,{start},{end},Cover,,0,0,0,,{{\\pos({w // 2},{(box[1] + box[3]) // 2})\\fs{fsize}}}{text}")
        else:
            lines.append(f"Dialogue: 0,{start},{end},Sub,,0,0,0,,{text}")
    with open(path, "w", encoding="utf-8-sig") as f:
        f.write(head + "\n".join(lines) + "\n")


def video_size(video):
    import av
    with av.open(str(video)) as c:
        s = c.streams.video[0]
        return s.width, s.height


def export_subs(rows, video):
    write_srt(rows, video.with_suffix(".srt"))
    write_ass(rows, video.with_suffix(".ass"), video_size(video))


def export_from_csv(csv_path):
    """Đọc lại CSV (có thể đã sửa trong Excel), xuất .srt/.ass. Cần video cùng tên nằm cạnh để lấy kích thước khung hình.

    Chỉ lấy cột `vi` từ CSV. Timestamp và khung chữ lấy từ cache lời gốc, vì Excel hay tự đổi
    "00:00:01.240" thành kiểu giờ và làm mất mili giây khi lưu.
    """
    def sec(t):   # dự phòng khi không có cache: chấp nhận "h:mm:ss.ms", "mm:ss.f", dấu phẩy thập phân
        parts = [float(x.replace(",", ".")) for x in t.strip().split(":")]
        return sum(v * 60 ** i for i, v in enumerate(reversed(parts)))
    try:
        text = csv_path.read_text(encoding="utf-8-sig")
    except UnicodeDecodeError:
        sys.exit("File CSV không phải UTF-8. Trong Excel chọn File > Save As > 'CSV UTF-8 (Comma delimited)' rồi thử lại.")
    dialect = csv.Sniffer().sniff(text.splitlines()[0], delimiters=",;\t")   # Excel một số máy lưu bằng dấu ;
    cache = {}
    for src in ("ocr", "asr"):
        f = csv_path.with_suffix(f".zh.{src}.json")
        if f.exists():
            cache = {r["id"]: r for r in json.loads(f.read_text(encoding="utf-8"))}
            break
    rows = []
    for r in csv.DictReader(text.splitlines(), dialect=dialect):
        c = cache.get(int(r["id"]))
        rows.append({"id": int(r["id"]), "vi": r["vi"].strip(),
                     "start": c["start"] if c else sec(r["start"]),
                     "end": c["end"] if c else sec(r["end"]),
                     "box": c.get("box") if c else None})
    skip = {".csv", ".srt", ".ass", ".md", ".json"}
    videos = [p for p in csv_path.parent.glob(csv_path.stem + ".*") if p.suffix.lower() not in skip]
    if not videos:
        sys.exit(f"Không thấy video {csv_path.stem}.* cạnh file CSV.")
    export_subs(rows, videos[0])
    log(f"Đã xuất {csv_path.with_suffix('.srt').name} và {csv_path.with_suffix('.ass').name}")


def write_csv(rows, path):
    with open(path, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(["id", "start", "end", "zh", "vi", "note"])
        for r in rows:
            w.writerow([r["id"], fmt_ts(r["start"]), fmt_ts(r["end"]), r["zh"], r["vi"], r["note"]])


def main():
    if len(sys.argv) < 2 or not Path(sys.argv[1]).is_file():
        sys.exit('Cách dùng: kéo video thả vào run.bat, hoặc: uv run china_sub.py "video.mp4"')
    if sys.argv[1].lower().endswith(".csv"):
        return export_from_csv(Path(sys.argv[1]).resolve())
    if BACKEND == "api" and not (os.environ.get("ANTHROPIC_API_KEY") or os.environ.get("ANTHROPIC_AUTH_TOKEN")):
        sys.exit("Chưa có key Claude API: chạy setup.bat (Windows) hoặc đặt biến ANTHROPIC_API_KEY.")
    if BACKEND == "cli" and not shutil.which("claude"):
        sys.exit("Không có key Claude API và cũng không có Claude Code CLI. Chạy setup.bat để nhập key.")
    video = Path(sys.argv[1]).resolve()
    out_csv = video.with_suffix(".csv")
    t0 = time.time()

    source, eng = SOURCE, None
    if source == "auto":
        cached = [s for s in ("ocr", "asr") if video.with_suffix(f".zh.{s}.json").exists()]
        if cached:
            source = cached[0]
        else:
            log("[0/5] Kiểm tra video có sub cứng tiếng Trung không")
            eng = ocr_engine()
            source = "ocr" if has_hardsub(video, eng) else "asr"
            log(f"  -> {'có sub cứng, dùng OCR' if source == 'ocr' else 'không có sub cứng, nghe giọng nói'}")

    # Cache lời gốc: dịch lỗi thì chạy lại không phải nhận dạng lại.
    cache = video.with_suffix(f".zh.{source}.json")
    if cache.exists():
        rows = json.loads(cache.read_text(encoding="utf-8"))
        log(f"[1/5] Dùng lời gốc đã có: {cache.name} ({len(rows)} dòng)")
    else:
        rows = ocr_subs(video, eng or ocr_engine()) if source == "ocr" else transcribe(video)
        cache.write_text(json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8")
    if not rows:
        sys.exit("Không đọc được lời thoại nào.")
    global SYSTEM
    SYSTEM = system_prompt(source)

    client = claude()
    glossary = make_glossary(client, rows)
    video.with_suffix(".glossary.md").write_text(glossary, encoding="utf-8")
    done = translate(client, rows, glossary)
    for r in rows:
        it = done.get(r["id"], {"vi": "", "note": "CRITICAL: thiếu bản dịch"})
        r["vi"], r["note"] = it["vi"].strip(), it["note"].strip()
    review(client, rows, glossary)
    bad = qa(rows)
    write_csv(rows, out_csv)
    export_subs(rows, video)
    video.with_suffix(".summary.md").write_text(summarize(client, rows, glossary), encoding="utf-8")
    log(f"\nXong trong {time.time() - t0:.0f}s: {out_csv}")
    log("QA: " + ("không có lỗi CRITICAL/HIGH." if not bad else f"{bad} lỗi CRITICAL/HIGH, xem cột note."))


if __name__ == "__main__":
    main()
