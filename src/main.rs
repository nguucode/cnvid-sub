//! Video tiếng Trung -> <video>.csv (id, start, end, zh, vi, note).
//!
//!     china-sub                    mở giao diện cửa sổ (double-click exe)
//!     china-sub "video.mp4"        chạy dòng lệnh (hoặc kéo video thả vào china-sub.exe)
//!     china-sub --setup            tải sẵn mọi model, kiểm ffmpeg và Claude
//!
//! Cần `ffmpeg` trong PATH hoặc nằm cạnh exe. Biến môi trường (tuỳ chọn):
//!     CHINA_SUB_ENGINE    claude | codex | antigravity: dùng trực tiếp CLI đã đăng nhập (tính vào gói subscription); api: Claude API.
//!                         Mặc định: api nếu có ANTHROPIC_API_KEY, không thì claude
//!     ANTHROPIC_API_KEY   key Claude API
//!     CHINA_SUB_MODEL     model dịch, mặc định claude-opus-5-5 (codex, antigravity: model mặc định của CLI đó)
//!     CHINA_SUB_SOURCE    auto | ocr | asr, mặc định auto: video có sub cứng tiếng Trung thì OCR, không thì nghe giọng nói

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

mod gui;

const STYLE_GUIDE: &str = include_str!("../docs/STYLE_GUIDE.md");
const OCR_STEP: f64 = 0.25; // giây giữa hai frame OCR
const OCR_TOP: f64 = 0.55; // chỉ đọc phần khung hình từ 55% chiều cao trở xuống (vùng sub)
const CHUNK: usize = 120; // số dòng mỗi lượt dịch
const CONTEXT: usize = 8; // số dòng đã dịch gửi kèm làm ngữ cảnh
const MAX_CPS: f64 = 22.0; // ký tự/giây, theo STYLE_GUIDE mục 4
const HF: &str = "https://huggingface.co";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Model dịch hết lượt dùng (hạn mức gói thuê bao, rate limit, hết tiền). Gặp lỗi này thì dừng cả hàng chờ:
/// video sau cũng sẽ dính. Lỗi khác (file hỏng) thì chạy tiếp video sau.
#[derive(Debug)]
pub struct Quota(String);

impl std::fmt::Display for Quota {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Quota {}

/// Lỗi của model có phải do hết lượt dùng không. Các cụm chữ lấy từ mã lỗi của Claude API và từ chuỗi có trong
/// Claude Code 2.1.346 ("You've hit your limit", "usage limit reached", "out of usage credits", "Credit balance too low"...).
// shortcut: chưa thấy tận mắt thông báo hết hạn mức thật của `claude -p` và `codex exec`; lọt lưới thì lỗi vẫn báo "đã lưu", chỉ là hàng chờ chạy tiếp video sau.
fn is_limit(msg: &str) -> bool {
    let m = msg.to_lowercase();
    ["http 429", "http 529", "rate limit", "rate_limit", "overloaded", "usage limit", "limit reached", "hit your", "out of usage", "out of extra usage", "credit balance", "spend limit", "quota", "exhausted"]
        .iter()
        .any(|k| m.contains(k))
}

/// Nơi nhận các dòng tiến độ. Giao diện cửa sổ gắn vào đây; không gắn thì in ra console.
pub static SINK: Mutex<Option<Box<dyn Fn(String) + Send>>> = Mutex::new(None);
/// Nút Cancel của giao diện bật cờ này; pipeline kiểm ở mỗi vòng lặp và trước mỗi lượt gọi Claude.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

/// Phần nghìn đã xong của bước đang chạy, để giao diện vẽ tiến độ; mỗi dòng "[n/4]" mở bước mới thì về 0.
pub static PART: AtomicU32 = AtomicU32::new(0);

fn emit(msg: String) {
    if msg.starts_with('[') {
        PART.store(0, Ordering::Relaxed);
    }
    match SINK.lock().unwrap().as_ref() {
        Some(send) => send(msg),
        None => println!("{msg}"),
    }
}

macro_rules! log {
    ($($a:tt)*) => { emit(format!($($a)*)) };
}

fn check_cancel() -> Res<()> {
    if CANCEL.load(Ordering::Relaxed) { Err("Đã huỷ.".into()) } else { Ok(()) }
}

/// Process con không mở cửa sổ console riêng khi chạy từ giao diện cửa sổ.
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c
}

pub struct Config {
    pub source: String,          // auto | ocr | asr
    pub engine: String,          // claude | codex | antigravity: dùng trực tiếp CLI đã đăng nhập; api: Claude API
    pub model: String,           // model dịch; rỗng thì CLI tự chọn
    pub api_key: Option<String>, // chỉ dùng khi engine = api
}

impl Config {
    fn from_env() -> Self {
        let api_key = std::env::var("ANTHROPIC_API_KEY").ok().filter(|k| !k.is_empty());
        let engine = std::env::var("CHINA_SUB_ENGINE").unwrap_or_else(|_| if api_key.is_some() { "api" } else { "claude" }.into());
        let default_model = if matches!(engine.as_str(), "codex" | "antigravity") { "" } else { "claude-opus-5-5" };
        Self {
            source: std::env::var("CHINA_SUB_SOURCE").unwrap_or_else(|_| "auto".into()),
            model: std::env::var("CHINA_SUB_MODEL").unwrap_or_else(|_| default_model.into()),
            engine,
            api_key,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Row {
    id: u32,
    start: f64,
    end: f64,
    zh: String,
    #[serde(default, skip_serializing)]
    vi: String,
    #[serde(default, skip_serializing)]
    note: String,
}

fn has_han(s: &str) -> bool {
    s.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
}

fn fmt_ts(sec: f64) -> String {
    let ms = (sec * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

// ---------- Model ----------

/// Model tải về một lần vào %LOCALAPPDATA%\china-sub\models, lần sau dùng lại.
fn model_file(name: &str, url: &str) -> Res<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache"));
    let dir = base.join("china-sub").join("models");
    let path = dir.join(name);
    if path.exists() {
        return Ok(path);
    }
    std::fs::create_dir_all(&dir)?;
    log!("  Tải model {name} (chỉ lần đầu)...");
    let part = dir.join(format!("{name}.part"));
    let mut resp = ureq::get(url).call()?;
    let mut src = resp.body_mut().with_config().limit(u64::MAX).reader();
    let mut dst = std::fs::File::create(&part)?;
    let (mut buf, mut done, mut shown) = (vec![0u8; 1 << 20], 0u64, 0u64);
    loop {
        check_cancel()?;
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])?;
        done += n as u64;
        if done - shown >= 100 << 20 {
            shown = done;
            log!("    {} MB", done >> 20);
        }
    }
    drop(dst);
    std::fs::rename(&part, &path)?; // tải dở thì chỉ còn file .part, không bị coi là model hỏng
    Ok(path)
}

// ---------- ffmpeg ----------

fn ffmpeg(video: &Path, before_input: &[&str], after_input: &[&str]) -> Res<Child> {
    command(ffmpeg_exe())
        .args(["-v", "error", "-nostdin"])
        .args(before_input)
        .arg("-i")
        .arg(video)
        .args(after_input)
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        // Giao diện cửa sổ không có console: thừa hưởng stderr ở đó làm process con không khởi động được (os error 50),
        // nên lỗi của ffmpeg ghi vào %TEMP%\\china-sub-ffmpeg.log.
        .stderr(match SINK.lock().unwrap().is_some().then(|| std::fs::File::create(std::env::temp_dir().join("china-sub-ffmpeg.log"))) {
            Some(Ok(f)) => Stdio::from(f),
            Some(Err(_)) => Stdio::null(),
            None => Stdio::inherit(),
        })
        .spawn()
        .map_err(|e| format!("Không chạy được ffmpeg ({e}). Cài bằng lệnh: winget install Gyan.FFmpeg").into())
}

/// Các frame của vùng sub (từ OCR_TOP trở xuống, nửa độ phân giải là đủ cho chữ sub), theo filter `fps`.
struct Frames {
    child: Child,
    out: BufReader<ChildStdout>,
}

impl Frames {
    fn new(video: &Path, before_input: &[&str], fps: &str, limit: Option<&str>) -> Res<Self> {
        let vf = format!("fps={fps},crop=iw:ih*{:.2}:0:ih*{OCR_TOP:.2},scale=iw/2:-2", 1.0 - OCR_TOP);
        let mut args = vec!["-an", "-vf", &vf, "-f", "image2pipe", "-c:v", "ppm"];
        if let Some(n) = limit {
            args.extend(["-frames:v", n]);
        }
        let mut child = ffmpeg(video, before_input, &args)?;
        let out = BufReader::with_capacity(1 << 20, child.stdout.take().unwrap());
        Ok(Self { child, out })
    }
}

impl Iterator for Frames {
    type Item = image::RgbImage;
    /// Đọc một ảnh PPM (P6): header "P6\nW H\n255\n" rồi W*H*3 byte RGB.
    fn next(&mut self) -> Option<Self::Item> {
        let mut head = Vec::new();
        for _ in 0..3 {
            if self.out.read_until(b'\n', &mut head).ok()? == 0 {
                return None;
            }
        }
        let head = String::from_utf8(head).ok()?;
        let mut it = head.split_ascii_whitespace().skip(1);
        let (w, h): (u32, u32) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
        let mut data = vec![0u8; (w * h * 3) as usize];
        self.out.read_exact(&mut data).ok()?;
        image::RgbImage::from_raw(w, h, data)
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Âm thanh mono 16 kHz dạng f32, đúng định dạng Whisper cần.
fn audio_16k(video: &Path) -> Res<Vec<f32>> {
    let out = ffmpeg(video, &[], &["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le"])?.wait_with_output()?;
    Ok(out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

// ---------- ASR ----------

/// (model Whisper, model VAD Silero)
fn whisper_models() -> Res<(PathBuf, PathBuf)> {
    Ok((
        model_file("ggml-large-v3-turbo-q5_0.bin", &format!("{HF}/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin"))?,
        model_file("ggml-silero-v5.1.2.bin", &format!("{HF}/ggml-org/whisper-vad/resolve/main/ggml-silero-v5.1.2.bin"))?,
    ))
}

fn transcribe(video: &Path) -> Res<Vec<Row>> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext, WhisperVadContextParams, WhisperVadParams};
    log!("[1/4] Nhận dạng giọng nói (whisper large-v3-turbo; có GPU thì chạy GPU qua Vulkan)");
    let (model, vad) = whisper_models()?;
    let audio = audio_16k(video)?;
    whisper_rs::install_logging_hooks(); // không bật backend log nào: nuốt log của whisper.cpp

    // Tự cắt theo khoảng lặng rồi nhận dạng từng đoạn: mỗi câu nói một dòng, mốc giờ lấy từ VAD nên khớp tiếng.
    // (Để whisper.cpp tự làm VAD thì nó gộp nhiều câu cách nhau cả giây thành một dòng dài.)
    let mut vp = WhisperVadParams::new();
    vp.set_min_silence_duration(400); // ms im lặng thì coi là hết câu
    vp.set_max_speech_duration(12.0); // nói liền quá 12 s thì cắt ở chỗ lặng nhất
    vp.set_speech_pad(100);
    let spans: Vec<(f64, f64)> = WhisperVadContext::new(&vad.to_string_lossy(), WhisperVadContextParams::default())?
        .segments_from_samples(vp, &audio)?
        .map(|s| (s.start as f64 / 100.0, s.end as f64 / 100.0))
        .collect();

    let ctx = WhisperContext::new_with_params(&model, WhisperContextParameters::default())?;
    let mut state = ctx.create_state()?;
    let mut rows = Vec::new();
    let n_spans = spans.len();
    for (k, (start, end)) in spans.into_iter().enumerate() {
        check_cancel()?;
        PART.store((k * 1000 / n_spans) as u32, Ordering::Relaxed);
        let mut p = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
        p.set_language(Some("zh"));
        p.set_initial_prompt("以下是普通话的句子。"); // đẩy Whisper ra giản thể
        p.set_no_context(true); // giảm lặp câu/hallucination
        p.set_n_threads(std::thread::available_parallelism().map_or(4, |n| (n.get() as i32 / 2).max(1))); // số nhân thật; siêu phân luồng làm whisper chậm đi
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        let (a, b) = ((start * 16000.0) as usize, ((end * 16000.0) as usize).min(audio.len()));
        let mut clip = audio[a.min(b)..b].to_vec();
        clip.resize(clip.len().max(17600) + 3200, 0.0); // whisper.cpp không nhận đoạn dưới 1 s; thêm chút im lặng ở đuôi
        state.full(p, &clip)?;
        let text: String = state.as_iter().filter_map(|seg| seg.to_str_lossy().ok().map(|t| t.trim().to_string())).collect();
        if !text.is_empty() {
            log!("  {} {text}", fmt_ts(start));
            rows.push(Row { id: rows.len() as u32 + 1, start, end, zh: text, ..Default::default() });
        }
    }
    Ok(rows)
}

// ---------- OCR sub cứng ----------
// Cách làm giống video-subtitle-extractor (cắt vùng sub, OCR theo frame, gộp dòng trùng), model PP-OCR chạy trên ONNX Runtime.

type Ocr = paddle_ocr_rs::ocr_lite::OcrLite;

fn ocr_engine() -> Res<Ocr> {
    let f = |name: &str, dir: &str| model_file(name, &format!("{HF}/SWHL/RapidOCR/resolve/main/{dir}/{name}"));
    let det = f("ch_PP-OCRv4_det_infer.onnx", "PP-OCRv4")?;
    let cls = f("ch_ppocr_mobile_v2.0_cls_infer.onnx", "PP-OCRv1")?;
    let rec = f("ch_PP-OCRv4_rec_infer.onnx", "PP-OCRv4")?;
    let mut eng = Ocr::new();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    eng.init_models(&det.to_string_lossy(), &cls.to_string_lossy(), &rec.to_string_lossy(), threads)?;
    Ok(eng)
}

/// Chữ Hán của dòng sub trong frame; "" nếu không có.
fn ocr_text(eng: &mut Ocr, img: &image::RgbImage) -> String {
    let Ok(res) = eng.detect(img, 50, 1024, 0.5, 0.3, 1.6, false, false) else { return String::new() };
    let w = img.width() as f64;
    let mut parts: Vec<(u32, u32, String)> = res
        .text_blocks
        .into_iter()
        .filter(|b| {
            let cx = (b.box_points[0].x + b.box_points[2].x) as f64 / 2.0;
            // Bỏ chữ rác, chữ không phải tiếng Trung và watermark ở hai góc.
            b.text_score >= 0.9 && has_han(&b.text) && 0.2 * w < cx && cx < 0.8 * w
        })
        .map(|b| ((b.box_points[0].y as f64 / 15.0).round() as u32, b.box_points[0].x, b.text))
        .collect();
    parts.sort();
    parts.into_iter().map(|p| p.2).collect()
}

/// Độ dài video (giây), hỏi ffprobe nằm cạnh ffmpeg.
fn duration(video: &Path) -> Option<f64> {
    let ffprobe = match ffmpeg_exe() {
        p if p.parent().is_some_and(|d| d.as_os_str().is_empty()) || p.parent().is_none() => PathBuf::from("ffprobe"),
        p => p.with_file_name("ffprobe.exe"),
    };
    let out = command(ffprobe)
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(video)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Lấy 20 frame rải đều; ≥ 30% có chữ ở vùng sub thì coi là video có sub cứng.
fn has_hardsub(video: &Path, eng: &mut Ocr) -> Res<bool> {
    let dur = duration(video).ok_or("Không đọc được độ dài video (ffprobe).")?;
    let (mut frames, mut hits) = (0, 0);
    for i in 0..20 {
        check_cancel()?;
        let at = format!("{:.2}", dur * (i as f64 + 0.5) / 20.0);
        if let Some(f) = Frames::new(video, &["-ss", &at], "1", Some("1"))?.next() {
            frames += 1;
            hits += !ocr_text(eng, &f).is_empty() as usize;
        }
    }
    Ok(frames > 0 && hits * 10 >= frames * 3)
}

fn similar(a: &str, b: &str) -> bool {
    strsim::normalized_levenshtein(a, b) >= 0.6
}

/// Gộp chuỗi (giây, chữ đọc được ở frame đó) thành các dòng sub.
fn merge_frames(frames: impl Iterator<Item = (f64, String)>) -> Vec<Row> {
    struct Seg {
        start: f64,
        end: f64,
        seen: HashMap<String, u32>,
    }
    impl Seg {
        fn best(&self) -> &str {
            // Chữ xuất hiện nhiều frame nhất; hoà thì lấy chuỗi nhỏ hơn cho kết quả ổn định.
            self.seen.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|x| x.0.as_str()).unwrap()
        }
    }
    fn close(rows: &mut Vec<Row>, seg: Option<Seg>) {
        let Some(seg) = seg else { return };
        if seg.end - seg.start < 0.5 {
            return; // chữ nháy một frame: bỏ
        }
        let text = seg.best();
        if let Some(last) = rows.last_mut() {
            if similar(text, &last.zh) && seg.start - last.end <= 0.6 {
                last.end = seg.end; // OCR hụt một frame giữa cùng một câu
                return;
            }
        }
        log!("  {} {text}", fmt_ts(seg.start));
        rows.push(Row { id: rows.len() as u32 + 1, start: seg.start, end: seg.end, zh: text.to_string(), ..Default::default() });
    }

    let (mut rows, mut cur): (Vec<Row>, Option<Seg>) = (Vec::new(), None);
    for (t, text) in frames {
        if let Some(seg) = cur.as_mut() {
            if !text.is_empty() && similar(&text, seg.best()) {
                seg.end = t + OCR_STEP;
                *seg.seen.entry(text).or_default() += 1;
                continue;
            }
        }
        close(&mut rows, cur.take());
        if !text.is_empty() {
            cur = Some(Seg { start: t, end: t + OCR_STEP, seen: HashMap::from([(text, 1)]) });
        }
    }
    close(&mut rows, cur);
    rows
}

fn ocr_subs(video: &Path, eng: &mut Ocr) -> Res<Vec<Row>> {
    log!("[1/4] Đọc sub cứng trên hình (OCR, {:.0} frame/giây)", 1.0 / OCR_STEP);
    let fps = format!("{:.0}", 1.0 / OCR_STEP);
    let frames = Frames::new(video, &[], &fps, None)?;
    let total = duration(video).unwrap_or(f64::INFINITY);
    let live = frames.take_while(|_| !CANCEL.load(Ordering::Relaxed));
    let rows = merge_frames(live.enumerate().map(|(i, f)| {
        let t = i as f64 * OCR_STEP;
        PART.store((t / total * 1000.0).min(1000.0) as u32, Ordering::Relaxed);
        (t, ocr_text(eng, &f))
    }));
    check_cancel()?;
    Ok(rows)
}

// ---------- Dịch ----------

struct Claude {
    engine: String,
    model: String,
    system: String,
    api_key: Option<String>,
}

fn find_exe(names: &[&str], extra_dir: Option<PathBuf>) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).chain(extra_dir).collect();
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Codex CLI của OpenAI (đăng nhập bằng tài khoản ChatGPT). npm cài ra codex.cmd, bộ cài khác ra codex.exe.
pub fn codex_cli() -> Option<PathBuf> {
    find_exe(if cfg!(windows) { &["codex.exe", "codex.cmd"] } else { &["codex"] }, None)
}

const NO_AGY: &str = "Không thấy Antigravity CLI (agy). Cài theo antigravity.google rồi chạy `agy login`.";

/// Antigravity CLI của Google (đăng nhập bằng tài khoản Google). Bộ cài trên Windows đặt agy.exe ở %LOCALAPPDATA%\agy\bin.
pub fn agy_cli() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("agy").join("bin"));
    find_exe(&[if cfg!(windows) { "agy.exe" } else { "agy" }], local)
}

/// Lấy câu trả lời từ output stream-json của agy: sự kiện `result` cuối cùng, ưu tiên `structured_output`.
fn agy_answer(stdout: &str) -> Result<Value, String> {
    let result = stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["event"] == "result")
        .last()
        .map(|v| v["result"].clone())
        .ok_or("agy không trả kết quả")?;
    if result["status"] != "SUCCESS" {
        return Err(format!("{} {}", result["status"].as_str().unwrap_or(""), result["error"].as_str().unwrap_or("")));
    }
    match &result["structured_output"] {
        Value::Null => serde_json::from_str(result["response"].as_str().unwrap_or("")).map_err(|e| format!("agy trả lời không phải JSON: {e}")),
        v => Ok(v.clone()),
    }
}

/// Ghi prompt vào stdin, chờ process xong (bấm Cancel thì kill). Trả (thành công, stdout, stderr).
fn finish(mut child: std::process::Child, input: &str) -> Res<(bool, Vec<u8>, Vec<u8>)> {
    // Đọc stdout/stderr ở luồng riêng để vừa chờ vừa kiểm nút Cancel mà không nghẽn pipe.
    let drain = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
            buf
        })
    };
    let (t_out, t_err) = (drain(Box::new(child.stdout.take().unwrap())), drain(Box::new(child.stderr.take().unwrap())));
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes()); // process chết sớm thì lỗi nằm ở stderr
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if CANCEL.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Đã huỷ.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    Ok((status.success(), t_out.join().unwrap_or_default(), t_err.join().unwrap_or_default()))
}

pub fn claude_cli() -> Option<PathBuf> {
    // Bộ cài Claude Code trên Windows đặt claude.exe ở ~/.local/bin nhưng không phải lúc nào cũng thêm vào PATH.
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
    find_exe(&[if cfg!(windows) { "claude.exe" } else { "claude" }], home.map(|h| h.join(".local").join("bin")))
}

impl Claude {
    /// Một request Claude trả JSON đúng schema.
    fn ask(&self, user: &str, schema: &Value) -> Res<Value> {
        check_cancel()?;
        let out = match (self.engine.as_str(), &self.api_key) {
            ("api", Some(key)) => self.ask_api(key, user, schema),
            ("api", None) => Err("Chưa có API key.".into()),
            ("codex", _) => self.ask_codex(user, schema),
            ("antigravity", _) => self.ask_agy(user, schema),
            _ => self.ask_cli(user, schema),
        };
        out.map_err(|e| {
            let msg: String = e.to_string().chars().take(400).collect();
            if msg == "Đã huỷ." {
                e
            } else if is_limit(&msg) {
                Box::<dyn std::error::Error>::from(Quota(format!(
                    "Model dịch đã hết lượt dùng. Phần đã dịch được lưu lại: chờ hạn mức hồi lại, hoặc đổi cách dịch trong Cài đặt, rồi chạy lại (bấm Dịch tiếp) để dịch tiếp từ chỗ dừng. Chi tiết: {msg}"
                )))
            } else {
                format!("{msg}\nPhần đã dịch được lưu lại; chạy lại (bấm Dịch tiếp) là dịch tiếp từ chỗ dừng.").into()
            }
        })
    }

    /// Messages API, streaming (output dài, tránh timeout). System prompt (style guide) được cache.
    fn ask_api(&self, key: &str, user: &str, schema: &Value) -> Res<Value> {
        let body = json!({
            "model": self.model,
            "max_tokens": 32000,
            "stream": true,
            "fallbacks": "default",
            "system": [{"type": "text", "text": self.system, "cache_control": {"type": "ephemeral"}}],
            "messages": [{"role": "user", "content": user}],
            "output_config": {"effort": "medium", "format": {"type": "json_schema", "schema": schema}},
        });
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut last = String::new();
        for attempt in 0..5 {
            if attempt > 0 {
                log!("  Claude API lỗi, thử lại ({attempt}/4): {last}");
                std::thread::sleep(Duration::from_secs(2u64.pow(attempt)));
            }
            let sent = agent
                .post("https://api.anthropic.com/v1/messages")
                .header("x-api-key", key)
                .header("anthropic-version", "2026-10-21")
                .header("anthropic-beta", "server-side-fallback-2026-07-01")
                .send_json(&body);
            let mut resp = match sent {
                Ok(r) => r,
                Err(e) => {
                    last = e.to_string();
                    continue;
                }
            };
            let status = resp.status().as_u16();
            if status != 200 {
                last = format!("HTTP {status}: {}", resp.body_mut().read_to_string().unwrap_or_default());
                if matches!(status, 408 | 409 | 429) || status >= 500 {
                    continue;
                }
                return Err(last.into());
            }
            match read_sse(BufReader::new(resp.body_mut().with_config().limit(u64::MAX).reader())) {
                Ok(text) => return Ok(serde_json::from_str(&text)?),
                Err(Sse::Retry(e)) => last = e,
                Err(Sse::Fatal(e)) => return Err(e.into()),
            }
        }
        Err(format!("Claude API lỗi 5 lần liền: {last}").into())
    }

    /// Qua `codex exec` (Codex CLI đã đăng nhập bằng tài khoản ChatGPT), không cần API key.
    fn ask_codex(&self, user: &str, schema: &Value) -> Res<Value> {
        let cli = codex_cli().ok_or("Không thấy Codex CLI. Cài bằng `npm i -g @openai/codex` rồi chạy `codex login`.")?;
        // cwd trống + sandbox chỉ đọc: Codex là agent lập trình, ở đây chỉ cần nó trả lời.
        let tmp = std::env::temp_dir().join(format!("china-sub-{}", std::process::id()));
        std::fs::create_dir_all(&tmp)?;
        let (schema_file, out_file) = (tmp.join("schema.json"), tmp.join("out.json"));
        std::fs::write(&schema_file, schema.to_string())?;
        // codex exec không có cờ system prompt nên ghép luôn vào đầu prompt.
        let prompt = format!("{}\n\n---\n\n{user}", self.system);
        let mut last = String::new();
        for attempt in 1..=3 {
            let _ = std::fs::remove_file(&out_file);
            let mut cmd = command(&cli);
            cmd.args(["exec", "--skip-git-repo-check", "--ephemeral", "--sandbox", "read-only", "--output-schema"]).arg(&schema_file).arg("-o").arg(&out_file);
            if !self.model.is_empty() {
                cmd.args(["-m", &self.model]);
            }
            let child = cmd.arg("-").current_dir(&tmp).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
            let (ok, _, stderr) = finish(child, &prompt).inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&tmp);
            })?;
            let answer = std::fs::read_to_string(&out_file).ok().and_then(|t| serde_json::from_str(&t).ok());
            if let (true, Some(v)) = (ok, answer) {
                let _ = std::fs::remove_dir_all(&tmp);
                return Ok(v);
            }
            let err = String::from_utf8_lossy(&stderr);
            last = err.lines().rev().filter(|l| !l.trim().is_empty()).take(3).collect::<Vec<_>>().join(" | ").chars().take(300).collect();
            if is_limit(&last) {
                break; // hết hạn mức thì thử lại ngay cũng vô ích
            }
            log!("  codex exec lỗi, thử lại ({attempt}/3): {last}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
        Err(format!("codex exec lỗi: {last}. Nếu chưa đăng nhập, chạy `codex login`.").into())
    }

    /// Qua `agy` chế độ headless (Antigravity CLI đã đăng nhập bằng tài khoản Google), không cần API key.
    // shortcut: viết theo antigravity.google/docs/cli/headless, chưa chạy thử với agy thật; lần chạy đầu mà lệch thì sửa cờ ở đây và agy_answer.
    fn ask_agy(&self, user: &str, schema: &Value) -> Res<Value> {
        let cli = agy_cli().ok_or(NO_AGY)?;
        // cwd trống + mode plan: agy là agent lập trình, ở đây chỉ cần nó trả lời.
        let tmp = std::env::temp_dir().join(format!("china-sub-{}", std::process::id()));
        std::fs::create_dir_all(&tmp)?;
        let schema_file = tmp.join("schema.json");
        std::fs::write(&schema_file, schema.to_string())?;
        // Prompt đi qua stdin dạng stream-json: để trên dòng lệnh thì vượt giới hạn 32K ký tự của Windows. agy không có cờ system prompt nên ghép vào đầu.
        let input = json!({"event": "user", "message": {"content": format!("{}\n\n---\n\n{user}", self.system)}}).to_string() + "\n";
        let mut last = String::new();
        for attempt in 1..=3 {
            let mut cmd = command(&cli);
            cmd.args(["--input-format", "stream-json", "--output-format", "stream-json", "--mode", "plan", "--disable-slash-commands", "--json-schema"]).arg(&schema_file);
            if !self.model.is_empty() {
                cmd.args(["--model", &self.model]);
            }
            let child = cmd.current_dir(&tmp).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
            let (_, stdout, stderr) = finish(child, &input).inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&tmp);
            })?;
            match agy_answer(&String::from_utf8_lossy(&stdout)) {
                Ok(v) => {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return Ok(v);
                }
                Err(e) => {
                    let err = String::from_utf8_lossy(&stderr);
                    let tail = err.lines().rev().filter(|l| !l.trim().is_empty()).take(3).collect::<Vec<_>>().join(" | ");
                    last = format!("{e} | {tail}").chars().take(300).collect();
                }
            }
            if is_limit(&last) {
                break; // hết hạn mức thì thử lại ngay cũng vô ích
            }
            log!("  agy lỗi, thử lại ({attempt}/3): {last}");
        }
        let _ = std::fs::remove_dir_all(&tmp);
        Err(format!("agy lỗi: {last}. Nếu chưa đăng nhập, chạy `agy login`.").into())
    }

    /// Qua `claude -p` (Claude Code đã đăng nhập), không cần API key.
    fn ask_cli(&self, user: &str, schema: &Value) -> Res<Value> {
        // shortcut: mỗi lượt một process claude, không cache system prompt giữa các lượt; đủ cho video vài phút, video dài thì dùng API key.
        let cli = claude_cli().ok_or("Không thấy Claude Code CLI.")?;
        // cwd trống + chỉ nạp settings của project: không kéo CLAUDE.md, plugin, MCP của người dùng vào prompt.
        let tmp = std::env::temp_dir().join(format!("china-sub-{}", std::process::id()));
        std::fs::create_dir_all(&tmp)?;
        let sp = tmp.join("system.md");
        std::fs::write(&sp, &self.system)?;
        let mut last = String::new();
        for attempt in 1..=3 {
            let child = command(&cli)
                .args(["-p", "--output-format", "json", "--no-session-persistence", "--setting-sources", "project"])
                .args(["--tools", "", "--model", &self.model, "--system-prompt-file"])
                .arg(&sp)
                .args(["--json-schema", &schema.to_string()])
                .current_dir(&tmp)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?;
            let (_, stdout, stderr) = finish(child, user).inspect_err(|_| {
                let _ = std::fs::remove_dir_all(&tmp);
            })?;
            let parsed: Value = serde_json::from_slice(&stdout).unwrap_or_else(|_| {
                json!({"is_error": true, "result": format!("{}{}", String::from_utf8_lossy(&stderr), String::from_utf8_lossy(&stdout))})
            });
            if parsed["is_error"] != json!(true) {
                let _ = std::fs::remove_dir_all(&tmp);
                return Ok(match &parsed["structured_output"] {
                    Value::Null => serde_json::from_str(parsed["result"].as_str().unwrap_or(""))?,
                    v => v.clone(),
                });
            }
            last = parsed["result"].as_str().unwrap_or("").chars().take(300).collect();
            if is_limit(&last) {
                break; // hết hạn mức thì thử lại ngay cũng vô ích
            }
            if last.contains("authenticate") || last.to_lowercase().contains("log") && last.to_lowercase().contains("in") {
                return Err(format!("Claude Code chưa đăng nhập ({last}). Chạy `claude` rồi gõ /login, xong chạy lại.").into());
            }
            log!("  claude -p lỗi, thử lại ({attempt}/3): {last}");
        }
        Err(format!("claude -p lỗi: {last}").into())
    }
}

enum Sse {
    Retry(String),
    Fatal(String),
}

/// Ghép text từ stream SSE của Messages API.
fn read_sse(reader: impl BufRead) -> Result<String, Sse> {
    let (mut text, mut stop) = (String::new(), String::new());
    for line in reader.lines() {
        if CANCEL.load(Ordering::Relaxed) {
            return Err(Sse::Fatal("Đã huỷ.".into()));
        }
        let line = line.map_err(|e| Sse::Retry(e.to_string()))?;
        let Some(data) = line.strip_prefix("data:") else { continue };
        let Ok(ev) = serde_json::from_str::<Value>(data) else { continue };
        match ev["type"].as_str() {
            // Model chính từ chối giữa chừng, model dự phòng viết lại từ đầu: bỏ phần dở.
            Some("content_block_start") if ev["content_block"]["type"] == "fallback" => text.clear(),
            Some("content_block_delta") if ev["delta"]["type"] == "text_delta" => text += ev["delta"]["text"].as_str().unwrap_or(""),
            Some("message_delta") => {
                if let Some(s) = ev["delta"]["stop_reason"].as_str() {
                    stop = s.to_string();
                    if s == "refusal" {
                        return Err(Sse::Fatal(format!("Claude từ chối: {}", ev["delta"]["stop_details"])));
                    }
                }
            }
            Some("error") => {
                let kind = ev["error"]["type"].as_str().unwrap_or("");
                let msg = format!("{kind}: {}", ev["error"]["message"].as_str().unwrap_or(""));
                return Err(if matches!(kind, "overloaded_error" | "api_error" | "rate_limit_error") { Sse::Retry(msg) } else { Sse::Fatal(msg) });
            }
            _ => {}
        }
    }
    match stop.as_str() {
        "end_turn" => Ok(text),
        "max_tokens" => Err(Sse::Fatal("Hết max_tokens, giảm CHUNK.".into())),
        other => Err(Sse::Retry(format!("stream dừng sớm (stop_reason={other:?})"))),
    }
}

fn system_prompt(source: &str) -> String {
    let note = match source {
        "ocr" => "Lời gốc là sub cứng in trên video, đọc bằng OCR: chữ thường đúng như tác giả viết, đôi khi sai chữ có nét gần giống hoặc dính chữ trên hình; không biết ai nói.",
        _ => "Lời gốc là kết quả nhận dạng giọng nói tự động (ASR): hay sai chữ đồng âm, không biết ai nói.",
    };
    format!("Bạn là người dịch phụ đề video tiếng Trung sang tiếng Việt. Làm đúng theo hướng dẫn dưới đây.\n\n{STYLE_GUIDE}\n\n{note} Mỗi dòng có id, thời gian (giây) và chữ Hán.")
}

fn md_schema() -> Value {
    json!({"type": "object", "properties": {"md": {"type": "string"}}, "required": ["md"], "additionalProperties": false})
}

fn items_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"items": {"type": "array", "items": {
            "type": "object",
            "properties": {"id": {"type": "integer"}, "vi": {"type": "string"}, "note": {"type": "string"}},
            "required": ["id", "vi", "note"],
            "additionalProperties": false,
        }}},
        "required": ["items"],
        "additionalProperties": false,
    })
}

#[derive(Serialize, Deserialize, Clone)]
struct Item {
    id: u32,
    vi: String,
    note: String,
}

fn items(v: Value) -> Res<Vec<Item>> {
    Ok(serde_json::from_value(v["items"].clone())?)
}

fn lines_text(rows: &[Row], field: fn(&Row) -> &str) -> String {
    if rows.is_empty() {
        return "(không có)".into();
    }
    rows.iter().map(|r| format!("{}\t{:.1}-{:.1}s\t{}", r.id, r.start, r.end, field(r))).collect::<Vec<_>>().join("\n")
}

/// Một lượt hỏi model: (prompt, schema) -> JSON. Tách khỏi `Claude` để test không phải gọi model.
type Ask<'a> = &'a dyn Fn(&str, &Value) -> Res<Value>;

/// Tiến độ dịch dở của một video, lưu ở `<video>.vi.json` sau glossary và sau mỗi lô dịch, mỗi lô soát:
/// hết token giữa chừng thì lần chạy lại không trả tiền lần hai cho phần đã xong.
#[derive(Serialize, Deserialize, Default)]
struct Progress {
    zh: Vec<String>, // lời gốc lúc lưu; lần sau lời gốc khác đi thì bỏ tiến độ này
    glossary: Option<String>,
    items: HashMap<u32, Item>, // dòng đã dịch, kể cả phần sửa của các lô đã soát
    reviewed: usize,           // số lô đã soát
    #[serde(skip)]
    path: PathBuf,
}

impl Progress {
    fn load(path: PathBuf, rows: &[Row]) -> Self {
        let zh: Vec<String> = rows.iter().map(|r| r.zh.clone()).collect();
        let saved = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Self>(&b).ok()).filter(|p| p.zh == zh);
        Self { path, ..saved.unwrap_or(Self { zh, ..Default::default() }) }
    }

    fn save(&self) -> Res<()> {
        let part = self.path.with_extension("json.part");
        std::fs::write(&part, serde_json::to_string(self)?)?;
        Ok(std::fs::rename(&part, &self.path)?) // tắt máy giữa lúc ghi thì file cũ vẫn nguyên
    }
}

fn make_glossary(ask: Ask, rows: &[Row]) -> Res<String> {
    log!("[2/4] Đọc toàn bộ lời gốc, chốt keyword, nhân vật, xưng hô, glossary");
    let out = ask(
        &format!(
            "Đây là TOÀN BỘ lời gốc của video. Chưa dịch. Làm mục 2a–2c của hướng dẫn:\n\
             viết glossary.md (markdown, tiếng Việt) gồm: tệp keyword và hệ quả văn phong; danh sách nhân vật (tên Hán Việt, giới tính, vai); \
             bảng xưng hô theo từng cặp nhân vật; bảng thuật ngữ, tên riêng; các chỗ nghi lời gốc bị nhận sai.\n\n{}",
            lines_text(rows, |r| &r.zh)
        ),
        &md_schema(),
    )?;
    Ok(out["md"].as_str().unwrap_or("").to_string())
}

fn translate(ask: Ask, rows: &mut [Row], glossary: &str, prog: &mut Progress) -> Res<()> {
    let schema = items_schema();
    let total = rows.len();
    if !prog.items.is_empty() {
        log!("  Dùng lại {} dòng đã dịch ở lần chạy trước", prog.items.len());
    }
    for i in (0..total).step_by(CHUNK) {
        let end = (i + CHUNK).min(total);
        let mut prev = rows[i.saturating_sub(CONTEXT)..i].to_vec();
        for r in &mut prev {
            r.vi = prog.items.get(&r.id).map(|it| it.vi.clone()).unwrap_or_default();
        }
        let next = &rows[end..(end + CONTEXT).min(total)];
        let mut asked = false;
        for _ in 0..3 {
            let todo: Vec<Row> = rows[i..end].iter().filter(|r| !prog.items.contains_key(&r.id)).cloned().collect();
            if todo.is_empty() {
                break;
            }
            asked = true;
            let user = format!(
                "## glossary.md (bắt buộc theo)\n{glossary}\n\n\
                 ## Ngữ cảnh: các dòng trước (đã dịch, không dịch lại)\n{}\n\n\
                 ## Ngữ cảnh: các dòng sau (chưa dịch, chỉ để hiểu)\n{}\n\n\
                 ## Cần dịch: trả đúng một item cho mỗi id dưới đây, giữ nguyên id\n{}\n\n\
                 `note`: để trống nếu không có gì; ghi ngắn gọn khi nghi nguồn sai, có chơi chữ, hay để trống bản dịch vì nguồn hỏng.",
                lines_text(&prev, |r| &r.vi),
                lines_text(next, |r| &r.zh),
                lines_text(&todo, |r| &r.zh)
            );
            for it in items(ask(&user, &schema)?)? {
                if todo.iter().any(|r| r.id == it.id) {
                    prog.items.insert(it.id, it);
                }
            }
        }
        if asked {
            prog.save()?;
        }
        log!("  {end}/{total}");
    }
    for r in rows {
        match prog.items.get(&r.id) {
            Some(it) => (r.vi, r.note) = (it.vi.trim().to_string(), it.note.trim().to_string()),
            None => r.note = "CRITICAL: thiếu bản dịch".into(),
        }
    }
    Ok(())
}

fn review(ask: Ask, rows: &mut [Row], glossary: &str, prog: &mut Progress) -> Res<()> {
    log!("[4/4] Soát đối kháng (G11) và sửa");
    let schema = items_schema();
    let mut fixes = 0;
    let n_chunks = rows.len().div_ceil(CHUNK);
    for (k, chunk) in rows.chunks_mut(CHUNK).enumerate() {
        PART.store((k * 1000 / n_chunks) as u32, Ordering::Relaxed);
        if k < prog.reviewed {
            continue; // lô này đã soát ở lần chạy trước
        }
        let table: Vec<String> = chunk.iter().map(|r| format!("{}\t{}\t{}", r.id, r.zh, r.vi)).collect();
        let user = format!(
            "Bạn là người soát độc lập (G11). Chủ động tìm lỗi theo mục 5 của hướng dẫn: sai nghĩa, mất ý, bịa ý, sai xưng hô, \
             tên riêng lệch glossary, mùi convert, còn chữ Hán, dòng quá dài.\n\
             Chỉ trả các dòng CẦN SỬA (vi là bản đã sửa, note ghi mức lỗi và lý do ngắn). Không có lỗi thì trả items rỗng.\n\n\
             ## glossary.md\n{glossary}\n\n## id\tzh\tvi\n{}",
            table.join("\n")
        );
        for it in items(ask(&user, &schema)?)? {
            if let Some(r) = chunk.iter_mut().find(|r| r.id == it.id) {
                if !it.vi.trim().is_empty() && it.vi != r.vi {
                    r.vi = it.vi;
                    r.note = [r.note.as_str(), &format!("soát: {}", it.note)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
                    prog.items.insert(r.id, Item { id: r.id, vi: r.vi.clone(), note: r.note.clone() });
                    fixes += 1;
                }
            }
        }
        prog.reviewed = k + 1;
        prog.save()?;
    }
    log!("  sửa {fixes} dòng");
    Ok(())
}

// ---------- QA + CSV ----------

/// Kiểm tự động theo STYLE_GUIDE mục 4–5. Trả số lỗi CRITICAL/HIGH.
fn qa(rows: &mut [Row]) -> usize {
    let mut bad = 0;
    for i in 0..rows.len() {
        // Sub hiện tới khi dòng sau xuất hiện (tối đa 7 s), không chỉ trong khoảng nghe thấy tiếng.
        let next = rows.get(i + 1).map_or(rows[i].end + 2.0, |n| n.start);
        let r = &mut rows[i];
        let mut issues = Vec::new();
        if r.vi.trim().is_empty() && !r.note.contains("nguon_hong") {
            issues.push("CRITICAL: bản dịch rỗng".to_string());
        }
        if has_han(&r.vi) {
            issues.push("HIGH: còn chữ Hán".to_string());
        }
        let dur = (next.max(r.end) - r.start).clamp(0.1, 7.0);
        let cps = r.vi.chars().count() as f64 / dur;
        if cps > MAX_CPS {
            issues.push(format!("MEDIUM: {cps:.0} ký tự/giây"));
        }
        bad += issues.iter().filter(|s| s.starts_with("CRITICAL") || s.starts_with("HIGH")).count();
        if !issues.is_empty() {
            if !r.note.is_empty() {
                issues.insert(0, std::mem::take(&mut r.note));
            }
            r.note = issues.join("; ");
        }
    }
    bad
}

fn csv_text(rows: &[Row]) -> String {
    fn field(s: &str) -> String {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    // BOM để Excel đọc đúng chữ Hán và dấu tiếng Việt.
    let mut out = String::from("\u{feff}id,start,end,zh,vi,note\r\n");
    for r in rows {
        out += &format!("{},{},{},{},{},{}\r\n", r.id, fmt_ts(r.start), fmt_ts(r.end), field(&r.zh), field(&r.vi), field(&r.note));
    }
    out
}

// ---------- main ----------

pub fn run(video: &Path, cfg: &Config) -> Res<PathBuf> {
    if !video.is_file() {
        return Err("không thấy file".into());
    }
    match cfg.engine.as_str() {
        "api" if cfg.api_key.is_none() => return Err("Chưa có API key (ANTHROPIC_API_KEY). Nhập key, hoặc chuyển sang dùng trực tiếp Claude/ChatGPT.".into()),
        "api" => {}
        "codex" if codex_cli().is_none() => return Err("Không thấy Codex CLI. Cài bằng `npm i -g @openai/codex` rồi chạy `codex login`.".into()),
        "codex" => {}
        "antigravity" if agy_cli().is_none() => return Err(NO_AGY.into()),
        "antigravity" => {}
        _ if claude_cli().is_none() => return Err("Không thấy Claude Code CLI. Cài Claude Code rồi đăng nhập bằng /login.".into()),
        _ => {}
    }
    let t0 = Instant::now();
    let cache_of = |s: &str| video.with_extension(format!("zh.{s}.json"));

    let mut source = cfg.source.clone();
    let mut eng = None;
    if source == "auto" {
        source = if let Some(s) = ["ocr", "asr"].into_iter().find(|s| cache_of(s).exists()) {
            s.into()
        } else {
            log!("[0/4] Kiểm tra video có sub cứng tiếng Trung không");
            let hard = has_hardsub(video, eng.insert(ocr_engine()?))?;
            log!("  -> {}", if hard { "có sub cứng, dùng OCR" } else { "không có sub cứng, nghe giọng nói" });
            if hard { "ocr" } else { "asr" }.into()
        };
    }

    // Cache lời gốc: dịch lỗi thì chạy lại không phải nhận dạng lại.
    let cache = cache_of(&source);
    let mut rows: Vec<Row> = if cache.exists() {
        let rows: Vec<Row> = serde_json::from_slice(&std::fs::read(&cache)?)?;
        log!("[1/4] Dùng lời gốc đã có: {} ({} dòng)", cache.file_name().unwrap().to_string_lossy(), rows.len());
        rows
    } else {
        let rows = match source.as_str() {
            "ocr" => ocr_subs(video, match eng.as_mut() {
                Some(e) => e,
                None => eng.insert(ocr_engine()?),
            })?,
            _ => transcribe(video)?,
        };
        std::fs::write(&cache, serde_json::to_string_pretty(&rows)?)?;
        rows
    };
    drop(eng);
    if rows.is_empty() {
        return Err("Không đọc được lời thoại nào.".into());
    }

    let claude = Claude {
        engine: cfg.engine.clone(),
        model: cfg.model.clone(),
        system: system_prompt(&source),
        api_key: cfg.api_key.clone(),
    };
    let by = format!("{} ({})", if claude.model.is_empty() { "model mặc định" } else { &claude.model }, claude.engine);
    let (out, bad) = localize(&|user, schema| claude.ask(user, schema), &by, video, &mut rows)?;
    log!("\nXong trong {:.0}s: {}", t0.elapsed().as_secs_f64(), out.display());
    log!("QA: {}", if bad == 0 { "không có lỗi CRITICAL/HIGH.".to_string() } else { format!("{bad} lỗi CRITICAL/HIGH, xem cột note.") });
    Ok(out)
}

/// Từ lời gốc tới file CSV: glossary, dịch, soát, kiểm tự động. Chạy tiếp từ `<video>.vi.json` nếu lần trước dừng giữa chừng.
/// Trả (đường dẫn CSV, số lỗi CRITICAL/HIGH).
fn localize(ask: Ask, by: &str, video: &Path, rows: &mut [Row]) -> Res<(PathBuf, usize)> {
    let mut prog = Progress::load(video.with_extension("vi.json"), rows);
    let glossary = match prog.glossary.clone() {
        Some(g) => {
            log!("[2/4] Dùng glossary đã lưu ở lần chạy trước");
            g
        }
        None => {
            let g = make_glossary(ask, rows)?;
            prog.glossary = Some(g.clone());
            prog.save()?;
            g
        }
    };
    log!("[3/4] Dịch {} dòng bằng {by}", rows.len());
    translate(ask, rows, &glossary, &mut prog)?;
    review(ask, rows, &glossary, &mut prog)?;
    let bad = qa(rows);
    let out = video.with_extension("csv");
    std::fs::write(&out, csv_text(rows))?;
    let _ = std::fs::remove_file(&prog.path); // đã có CSV: lần sau chạy video này là dịch mới từ đầu
    Ok((out, bad))
}

/// `china-sub --setup`: tải sẵn mọi model và kiểm các thứ cần có, để lần dịch đầu không phải chờ. install.ps1 gọi lệnh này.
fn setup() -> Res<()> {
    log!("Tải model OCR và model nhận dạng giọng nói (khoảng 600 MB, chỉ lần đầu)");
    ocr_engine()?;
    whisper_models()?;
    let ffmpeg_ok = ffmpeg_ok();
    log!("ffmpeg: {}", if ffmpeg_ok { "có" } else { "THIẾU. Cài bằng lệnh: winget install Gyan.FFmpeg" });
    log!("ChatGPT (Codex CLI, tuỳ chọn): {}", if codex_cli().is_some() { "có" } else { "không có" });
    log!("Gemini (Antigravity CLI, tuỳ chọn): {}", if agy_cli().is_some() { "có" } else { "không có" });
    let has_key = std::env::var("ANTHROPIC_API_KEY").is_ok_and(|k| !k.is_empty());
    log!(
        "Claude: {}",
        match (has_key, claude_cli()) {
            (true, _) => "dùng ANTHROPIC_API_KEY".to_string(),
            (false, Some(p)) => format!("dùng Claude Code CLI ({}); nhớ đăng nhập bằng /login", p.display()),
            (false, None) => "THIẾU. Đặt biến ANTHROPIC_API_KEY, hoặc cài Claude Code rồi đăng nhập".to_string(),
        }
    );
    if ffmpeg_ok { Ok(()) } else { Err("thiếu ffmpeg".into()) }
}

/// Chạy bằng cách kéo thả/double-click thì cửa sổ console là của riêng process này và sẽ đóng ngay khi xong.
#[cfg(windows)]
fn own_console() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut list = [0u32; 2];
    unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) == 1 }
}

#[cfg(not(windows))]
fn own_console() -> bool {
    false
}

/// `ffmpeg` trong PATH (hoặc cạnh exe); winget vừa cài xong thì PATH của cửa sổ đang mở chưa có, nên xem thêm thư mục Links của winget.
fn ffmpeg_exe() -> PathBuf {
    let links = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Microsoft/WinGet/Links/ffmpeg.exe"));
    let in_path = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).any(|d| d.join("ffmpeg.exe").is_file());
    match links {
        Some(p) if !in_path && p.is_file() => p,
        _ => "ffmpeg".into(),
    }
}

pub fn ffmpeg_ok() -> bool {
    command(ffmpeg_exe()).arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.is_empty() {
        // Double-click exe: bỏ cửa sổ console (nó là của riêng process này) rồi mở giao diện.
        #[cfg(windows)]
        if own_console() {
            #[link(name = "kernel32")]
            extern "system" {
                fn FreeConsole() -> i32;
            }
            unsafe { FreeConsole() };
        }
        if let Err(e) = gui::run() {
            eprintln!("LỖI: không mở được cửa sổ: {e}");
            std::process::exit(1);
        }
        return;
    }
    if args[0].as_os_str() == "--setup" {
        if let Err(e) = setup() {
            eprintln!("LỖI: {e}");
            std::process::exit(1);
        }
        return;
    }
    let cfg = Config::from_env();
    let mut failed = false;
    for (i, v) in args.iter().enumerate() {
        if let Err(e) = run(v, &cfg) {
            eprintln!("LỖI ({}): {e}", v.display());
            failed = true;
            if e.is::<Quota>() {
                // Chạy tiếp cũng dính đúng lỗi này. Video đã xong thì không đưa vào lệnh chạy lại, kẻo dịch lại từ đầu.
                let rest: Vec<String> = args[i..].iter().map(|p| format!("\"{}\"", p.display())).collect();
                eprintln!("Dừng ở đây. Khi model dùng lại được, chạy tiếp bằng: china-sub {}", rest.join(" "));
                break;
            }
        }
    }
    if own_console() {
        println!("\nBấm Enter để đóng.");
        let _ = std::io::stdin().read_line(&mut String::new());
    }
    std::process::exit(failed as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u32, start: f64, end: f64, vi: &str) -> Row {
        Row { id, start, end, zh: "你好".into(), vi: vi.into(), note: String::new() }
    }

    #[test]
    fn agy_stream() {
        let ok = "{\"event\":\"init\"}\nrác\n{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"{\\\"a\\\":1}\\n\",\"structured_output\":{\"a\":1}}}\n";
        assert_eq!(agy_answer(ok).unwrap(), json!({"a": 1}));
        let no_struct = "{\"event\":\"result\",\"result\":{\"status\":\"SUCCESS\",\"response\":\"{\\\"a\\\":2}\\n\"}}";
        assert_eq!(agy_answer(no_struct).unwrap(), json!({"a": 2}));
        let err = "{\"event\":\"result\",\"result\":{\"status\":\"ERROR\",\"response\":\"\",\"error\":\"quota exceeded\"}}";
        assert!(is_limit(&agy_answer(err).unwrap_err()));
        assert!(agy_answer("").is_err());
    }

    #[test]
    fn timestamp() {
        assert_eq!(fmt_ts(3723.4567), "01:02:03.457");
    }

    #[test]
    fn csv_quotes_and_bom() {
        let mut r = row(1, 1.24, 3.1, "Anh nói \"đi\", rồi đi");
        r.note = "a\nb".into();
        assert_eq!(csv_text(&[r]), "\u{feff}id,start,end,zh,vi,note\r\n1,00:00:01.240,00:00:03.100,你好,\"Anh nói \"\"đi\"\", rồi đi\",\"a\nb\"\r\n");
    }

    #[test]
    fn qa_flags() {
        let mut rows = vec![row(1, 0.0, 1.0, ""), row(2, 1.0, 2.0, "còn 字"), row(3, 2.0, 2.5, &"x".repeat(100)), row(4, 3.0, 4.0, "ổn")];
        assert_eq!(qa(&mut rows), 2);
        assert!(rows[0].note.starts_with("CRITICAL"));
        assert!(rows[1].note.starts_with("HIGH"));
        assert_eq!(rows[2].note, "MEDIUM: 100 ký tự/giây");
        assert_eq!(rows[3].note, "");
    }

    #[test]
    fn merge_ocr_frames() {
        let f = |t: f64, s: &str| (t, s.to_string());
        let rows = merge_frames(
            vec![
                f(0.0, "你好世界朋友"), f(0.25, "你好世界朋友"), f(0.5, "你好世界朋反"), // sai một chữ ở một frame: vẫn là một câu
                f(0.75, ""),                                                              // hụt một frame
                f(1.0, "你好世界朋友"), f(1.25, "你好世界朋友"),
                f(1.5, "闪"),                                                             // nháy một frame: bỏ
                f(1.75, ""), f(2.0, ""), f(2.25, ""),
                f(2.5, "完全不同的一句话"), f(2.75, "完全不同的一句话"),
            ]
            .into_iter(),
        );
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].zh.as_str(), rows[0].start, rows[0].end), ("你好世界朋友", 0.0, 1.5));
        assert_eq!((rows[1].id, rows[1].zh.as_str(), rows[1].start, rows[1].end), (2, "完全不同的一句话", 2.5, 3.0));
    }

    /// Model giả: glossary cố định, dịch mỗi id thành "vi<id>", soát thì sửa dòng 1. Đếm số lượt gọi; `fail_at` là lượt báo hết hạn mức.
    fn fake(calls: &std::cell::Cell<usize>, fail_at: usize) -> impl Fn(&str, &Value) -> Res<Value> + '_ {
        move |user, schema| {
            calls.set(calls.get() + 1);
            if calls.get() == fail_at {
                return Err(Box::new(Quota("hết".into())));
            }
            if *schema == md_schema() {
                return Ok(json!({"md": "glossary"}));
            }
            if user.starts_with("Bạn là người soát") {
                let has1 = user.contains("\n1\t");
                return Ok(json!({"items": if has1 { json!([{"id": 1, "vi": "đã sửa", "note": "HIGH"}]) } else { json!([]) }}));
            }
            let todo = user.split("## Cần dịch").nth(1).unwrap();
            let ids = todo.lines().filter_map(|l| l.split('\t').next()?.parse::<u32>().ok());
            Ok(json!({"items": ids.map(|id| json!({"id": id, "vi": format!("vi{id}"), "note": ""})).collect::<Vec<_>>()}))
        }
    }

    #[test]
    fn resume_skips_finished_work() {
        let dir = std::env::temp_dir().join(format!("china-sub-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (video, saved) = (dir.join("v.mp4"), dir.join("v.vi.json"));
        let fresh = || (1..=CHUNK as u32 * 2 + 10).map(|id| row(id, id as f64, id as f64 + 1.0, "")).collect::<Vec<Row>>(); // 3 lô

        // Lần 1: glossary, lô 1 xong, hết hạn mức ở lô 2.
        let calls = std::cell::Cell::new(0);
        let err = localize(&fake(&calls, 3), "test", &video, &mut fresh()).unwrap_err();
        assert!(err.is::<Quota>());
        let p = Progress::load(saved.clone(), &fresh());
        assert_eq!((p.glossary.as_deref(), p.items.len(), p.reviewed), (Some("glossary"), CHUNK, 0));

        // Lần 2: chỉ dịch lô 2 và 3 (2 lượt), soát lô 1 rồi hết hạn mức ở lô soát thứ 2.
        calls.set(0);
        assert!(localize(&fake(&calls, 4), "test", &video, &mut fresh()).is_err());
        assert_eq!(Progress::load(saved.clone(), &fresh()).reviewed, 1);

        // Lần 3: chỉ còn 2 lô soát. Bản sửa của lô đã soát vẫn còn, có CSV thì file tiến độ bị xoá.
        calls.set(0);
        let mut rows = fresh();
        let (csv, bad) = localize(&fake(&calls, 0), "test", &video, &mut rows).unwrap();
        assert_eq!((calls.get(), bad), (2, 0));
        assert_eq!((rows[0].vi.as_str(), rows[0].note.as_str(), rows[CHUNK].vi.clone()), ("đã sửa", "soát: HIGH", format!("vi{}", CHUNK + 1)));
        assert!(csv.is_file() && !saved.exists());

        // Lời gốc khác đi: bỏ tiến độ đã lưu, làm lại từ glossary.
        calls.set(0);
        assert!(localize(&fake(&calls, 3), "test", &video, &mut fresh()).is_err());
        let mut changed = fresh();
        changed[5].zh = "再见".into();
        let p = Progress::load(saved.clone(), &changed);
        assert!(p.glossary.is_none() && p.items.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn limit_wording() {
        for s in ["HTTP 429: {\"type\":\"rate_limit_error\"}", "You've hit your limit · resets 3pm", "Claude AI usage limit reached|1765000000", "Credit balance too low", "overloaded_error: Overloaded"] {
            assert!(is_limit(s), "{s}");
        }
        assert!(!is_limit("Invalid API key · Please run /login") && !is_limit("không thấy file"));
    }

    #[test]
    fn sse_text_and_stop() {
        let ok = "event: x\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"{\\\"a\\\":\"}}\n\n\
                  data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"1}\"}}\n\
                  data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\n";
        assert_eq!(read_sse(ok.as_bytes()).ok().unwrap(), "{\"a\":1}");
        assert!(matches!(read_sse("data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n".as_bytes()), Err(Sse::Fatal(_))));
        assert!(matches!(read_sse("data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"x\"}}\n".as_bytes()), Err(Sse::Retry(_))));
        assert!(matches!(read_sse("".as_bytes()), Err(Sse::Retry(_))));
    }
}
