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
"""Video tiếng Trung -> <video>.csv (id, start, end, zh, vi, note).

    uv run china_sub.py "video.mp4"      (hoặc kéo video thả vào run.bat)

Biến môi trường (tuỳ chọn):
    ANTHROPIC_API_KEY   key Claude API. Không có thì dịch qua Claude Code CLI (`claude -p`, tính vào gói subscription)
    CHINA_SUB_MODEL     model dịch, mặc định claude-opus-5-5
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
BACKEND = "api" if os.environ.get("ANTHROPIC_API_KEY") else "cli"   # cli = `claude -p`, dùng gói subscription
# Bộ cài Claude Code trên Windows đặt claude.exe ở ~/.local/bin nhưng không phải lúc nào cũng thêm vào PATH.
CLAUDE = shutil.which("claude") or shutil.which("claude", path=str(Path.home() / ".local" / "bin"))
ASR_MODEL = "large-v3-turbo"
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
    log(f"[1/4] Nhận dạng giọng nói: {ASR_MODEL} trên {device} ({compute})"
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
    """Chữ Hán của dòng sub trong frame; "" nếu không có."""
    top = int(frame.shape[0] * OCR_TOP)
    crop = frame[top::2, ::2].copy()   # nửa độ phân giải là đủ cho chữ sub, OCR nhanh gấp mấy lần
    res, _ = eng(crop)
    parts = []
    for box, text, score in res or []:
        cx = (box[0][0] + box[2][0]) / 2
        # Bỏ chữ rác, chữ không phải tiếng Trung và watermark ở hai góc.
        if float(score) >= 0.9 and HAN.search(text) and 0.2 * crop.shape[1] < cx < 0.8 * crop.shape[1]:
            parts.append((round(box[0][1] / 15), box[0][0], text))
    return "".join(t for _, _, t in sorted(parts))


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
    hits = sum(bool(ocr_text(eng, f)) for f in frames_at(video, times))
    return hits >= 6


def similar(a, b):
    return difflib.SequenceMatcher(None, a, b).ratio() >= 0.6


def ocr_subs(video, eng):
    from opencc import OpenCC
    t2s = OpenCC("t2s")
    log(f"[1/4] Đọc sub cứng trên hình (OCR, {1 / OCR_STEP:.0f} frame/giây)")
    rows, cur = [], None

    def close(seg):
        if not seg or seg["end"] - seg["start"] < 0.5:   # chữ nháy một frame: bỏ
            return
        text = seg["seen"].most_common(1)[0][0]
        last = rows[-1] if rows else None
        if last and similar(text, last["zh"]) and seg["start"] - last["end"] <= 0.6:
            last["end"] = seg["end"]                      # OCR hụt một frame giữa cùng một câu
            return
        rows.append({"id": len(rows) + 1, "start": seg["start"], "end": seg["end"], "zh": text})
        log(f"  {fmt_ts(seg['start'])} {text}")

    for t, frame in every_frame(video, OCR_STEP):
        text = t2s.convert(ocr_text(eng, frame))
        if cur and text and similar(text, cur["seen"].most_common(1)[0][0]):
            cur["end"] = t + OCR_STEP
            cur["seen"][text] += 1
            continue
        close(cur)
        cur = {"start": t, "end": t + OCR_STEP, "seen": Counter([text])} if text else None
    close(cur)
    return rows


# ---------- Dịch ----------

SYSTEM = None   # system prompt, gán trong main() theo nguồn lời gốc


def ask_json(user, schema):
    """Một request Claude trả JSON đúng schema. System prompt (style guide) được cache."""
    if BACKEND == "cli":
        return ask_json_cli(SYSTEM, user, schema)
    import anthropic
    with anthropic.Anthropic(max_retries=4).beta.messages.stream(
        model=MODEL,
        max_tokens=32000,
        betas=["server-side-fallback-2026-07-01"],
        fallbacks="default",
        system=[{"type": "text", "text": SYSTEM, "cache_control": {"type": "ephemeral"}}],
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
        cmd = [CLAUDE, "-p", "--output-format", "json", "--no-session-persistence",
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


MD_SCHEMA = {   # một file markdown: glossary
    "type": "object",
    "properties": {"md": {"type": "string"}},
    "required": ["md"],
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


def make_glossary(rows):
    log("[2/4] Đọc toàn bộ lời gốc, chốt keyword, nhân vật, xưng hô, glossary")
    out = ask_json(f"""Đây là TOÀN BỘ lời gốc của video. Chưa dịch. Làm mục 2a–2c của hướng dẫn:
viết glossary.md (markdown, tiếng Việt) gồm: tệp keyword và hệ quả văn phong; danh sách nhân vật (tên Hán Việt, giới tính, vai); bảng xưng hô theo từng cặp nhân vật; bảng thuật ngữ, tên riêng; các chỗ nghi lời gốc bị nhận sai.

{lines_text(rows)}""", MD_SCHEMA)
    return out["md"]


def translate(rows, glossary):
    log(f"[3/4] Dịch {len(rows)} dòng bằng {MODEL} ({BACKEND})")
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
            for it in ask_json(user, ITEMS_SCHEMA)["items"]:
                if it["id"] in want:
                    done[it["id"]] = it
        log(f"  {min(i + CHUNK, len(rows))}/{len(rows)}")
    return done


def review(rows, glossary):
    log("[4/4] Soát đối kháng (G11) và sửa")
    fixes = 0
    for i in range(0, len(rows), CHUNK):
        chunk = rows[i:i + CHUNK]
        table = "\n".join(f'{r["id"]}\t{r["zh"]}\t{r["vi"]}' for r in chunk)
        out = ask_json(f"""Bạn là người soát độc lập (G11). Chủ động tìm lỗi theo mục 5 của hướng dẫn: sai nghĩa, mất ý, bịa ý, sai xưng hô, tên riêng lệch glossary, mùi convert, còn chữ Hán, dòng quá dài.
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


def write_csv(rows, path):
    with open(path, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(["id", "start", "end", "zh", "vi", "note"])
        for r in rows:
            w.writerow([r["id"], fmt_ts(r["start"]), fmt_ts(r["end"]), r["zh"], r["vi"], r["note"]])


def main():
    if len(sys.argv) < 2 or not Path(sys.argv[1]).is_file():
        sys.exit('Cách dùng: kéo video thả vào run.bat, hoặc: uv run china_sub.py "video.mp4"')
    if BACKEND == "cli" and not CLAUDE:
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
            log("[0/4] Kiểm tra video có sub cứng tiếng Trung không")
            eng = ocr_engine()
            source = "ocr" if has_hardsub(video, eng) else "asr"
            log(f"  -> {'có sub cứng, dùng OCR' if source == 'ocr' else 'không có sub cứng, nghe giọng nói'}")

    # Cache lời gốc: dịch lỗi thì chạy lại không phải nhận dạng lại.
    cache = video.with_suffix(f".zh.{source}.json")
    if cache.exists():
        rows = json.loads(cache.read_text(encoding="utf-8"))
        log(f"[1/4] Dùng lời gốc đã có: {cache.name} ({len(rows)} dòng)")
    else:
        rows = ocr_subs(video, eng or ocr_engine()) if source == "ocr" else transcribe(video)
        cache.write_text(json.dumps(rows, ensure_ascii=False, indent=1), encoding="utf-8")
    if not rows:
        sys.exit("Không đọc được lời thoại nào.")
    global SYSTEM
    SYSTEM = system_prompt(source)

    glossary = make_glossary(rows)
    done = translate(rows, glossary)
    for r in rows:
        it = done.get(r["id"], {"vi": "", "note": "CRITICAL: thiếu bản dịch"})
        r["vi"], r["note"] = it["vi"].strip(), it["note"].strip()
    review(rows, glossary)
    bad = qa(rows)
    write_csv(rows, out_csv)
    log(f"\nXong trong {time.time() - t0:.0f}s: {out_csv}")
    log("QA: " + ("không có lỗi CRITICAL/HIGH." if not bad else f"{bad} lỗi CRITICAL/HIGH, xem cột note."))


if __name__ == "__main__":
    main()
