//! Giao diện cửa sổ "Dải phụ đề": một khung hình tối, trạng thái của lượt dịch luôn là một dòng phụ đề vàng lớn
//! đọc được từ xa. Thanh dưới cùng giữ tên video và nút bấm; Cài đặt mở ra ở cột phải.

use crate::{Config, CANCEL, SINK};
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Layout, Rect, RichText, Stroke, StrokeKind};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const BG: Color32 = Color32::from_rgb(0x0b, 0x0b, 0x0d);
const PANEL: Color32 = Color32::from_rgb(0x11, 0x11, 0x14);
const FRAME: Color32 = Color32::from_rgb(0x17, 0x17, 0x1b);
const RAISED: Color32 = Color32::from_rgb(0x24, 0x24, 0x2a);
const RULE: Color32 = Color32::from_rgb(0x3a, 0x3a, 0x40);
const YELLOW: Color32 = Color32::from_rgb(0xff, 0xd2, 0x1f);
const TEXT: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xee);
const MUTED: Color32 = Color32::from_rgb(0xa9, 0xa9, 0xb0);
const DIM: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x92);
const ERR: Color32 = Color32::from_rgb(0xff, 0x7a, 0x6b);

const MODELS: [(&str, &str); 2] = [("claude-opus-5-5", "Opus 5.5 (dịch tốt nhất)"), ("claude-sonnet-5-5", "Sonnet 5.5 (rẻ hơn)")];
const VIDEO_EXT: [&str; 8] = ["mp4", "mkv", "mov", "avi", "webm", "flv", "ts", "m4v"];
const SOURCES: [(&str, &str); 3] = [("auto", "Tự nhận diện"), ("ocr", "Đọc sub cứng trên hình"), ("asr", "Nghe giọng nói")];

/// Các bước của pipeline, theo số n trong dòng log "[n/4]".
const STEPS: [&str; 5] = ["Kiểm tra sub cứng", "Đọc lời gốc", "Chốt nhân vật, xưng hô, glossary", "Dịch", "Soát đối kháng và sửa"];
const DOING: [&str; 5] = ["Đang kiểm tra sub cứng", "Đang đọc lời gốc", "Đang chốt nhân vật và xưng hô", "Đang dịch", "Đang soát lại bản dịch"];
/// Phần của thanh tiến độ mà mỗi bước bắt đầu (ước lượng theo thời gian chạy thật: đọc lời gốc và dịch chiếm phần lớn).
const STEP_START: [f32; 6] = [0.0, 0.03, 0.45, 0.52, 0.87, 1.0];

fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn black() -> FontFamily {
    FontFamily::Name("black".into())
}

enum Msg {
    Log(String),
    Start(usize),                                 // bắt đầu video thứ mấy trong hàng chờ
    Done(usize, Result<PathBuf, (String, bool)>), // lỗi kèm cờ "dừng cả hàng chờ": bấm Huỷ, hoặc model hết lượt dùng
}

/// Trạng thái của một video trong hàng chờ.
enum Job {
    Waiting,
    Running,
    Done(PathBuf),
    Failed(String),
}

/// Phần cấu hình được nhớ giữa các lần mở. API key không lưu ra đĩa: lấy từ biến môi trường hoặc gõ lại.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    source: String,
    api: bool,           // false: dùng trực tiếp app AI đã đăng nhập; true: dùng API
    direct: String,      // claude | codex | antigravity
    model: String,       // model Claude
    codex_model: String, // rỗng: model mặc định của Codex
    agy_model: String,   // rỗng: model mặc định của Antigravity
}

impl Default for Settings {
    fn default() -> Self {
        Self { source: "auto".into(), api: false, direct: "claude".into(), model: MODELS[0].0.into(), codex_model: String::new(), agy_model: String::new() }
    }
}

enum Phase {
    Idle,
    Running,
    Done(PathBuf),
    Failed(String),
}

/// Diễn biến của lượt dịch gần nhất, dựng từ các dòng log của pipeline.
struct Run {
    started: Instant,
    ended: Option<Instant>,
    step: Option<usize>,
    step_started: Instant,
    took: [Option<Duration>; 5],
    lines: Option<(u32, u32)>, // đã dịch / tổng số dòng
    detail: String,
    stopped_at: Option<f32>, // tiến độ lúc dừng, khi lượt chạy bị huỷ hoặc lỗi
    cached: bool,            // bước đọc lời gốc dùng lại kết quả lần trước
}

impl Run {
    fn new() -> Self {
        let now = Instant::now();
        Self { started: now, ended: None, step: None, step_started: now, took: [None; 5], lines: None, detail: String::new(), stopped_at: None, cached: false }
    }

    fn log(&mut self, line: &str) {
        let line = line.trim();
        let line = line.strip_prefix("-> ").unwrap_or(line);
        if let Some(n) = step_of(line) {
            self.close_step();
            self.cached |= line.contains("Dùng lời gốc đã có");
            // "[3/4] Dịch 960 dòng bằng ...": biết tổng số dòng ngay từ đầu bước dịch.
            if let Some(total) = line.split_once("Dịch ").and_then(|(_, rest)| rest.split(' ').next()?.parse().ok()) {
                self.lines = Some((0, total));
            }
            (self.step, self.step_started, self.detail) = (Some(n), Instant::now(), String::new());
        } else if let Some(pair) = line_count(line) {
            self.lines = Some(pair);
        } else if !line.is_empty() && !line.starts_with("Xong trong") {
            self.detail = line.to_string();
        }
    }

    fn close_step(&mut self) {
        if let Some(s) = self.step {
            self.took[s] = Some(self.step_started.elapsed());
        }
    }

    /// Chạy xong thì đóng bước cuối; bị huỷ hoặc lỗi thì bước đang dở vẫn để dở và tiến độ đứng yên tại đó.
    fn finish(&mut self, ok: bool) {
        self.stopped_at = Some(if ok { 1.0 } else { self.fraction() }); // video cuối xong mà video khác lỗi thì vẫn là 100%
        if ok {
            self.close_step();
        }
        self.ended = Some(Instant::now());
    }

    fn elapsed(&self) -> Duration {
        self.ended.unwrap_or_else(Instant::now) - self.started
    }

    fn fraction(&self) -> f32 {
        if let Some(f) = self.stopped_at {
            return f;
        }
        let Some(s) = self.step else { return 0.0 };
        let inner = match self.lines {
            Some((done, total)) if s == 3 && total > 0 => done as f32 / total as f32,
            _ => crate::PART.load(Ordering::Relaxed) as f32 / 1000.0,
        };
        STEP_START[s] + (STEP_START[s + 1] - STEP_START[s]) * inner
    }
}

/// Bước "[n/4]" ở đầu dòng log.
fn step_of(line: &str) -> Option<usize> {
    let n: usize = line.strip_prefix('[')?.split_once("/4]")?.0.parse().ok()?;
    (n < STEPS.len()).then_some(n)
}

/// Dòng đếm "a/b" của bước dịch.
fn line_count(line: &str) -> Option<(u32, u32)> {
    let (a, b) = line.split_once('/')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Primary,
    Outline,
    Quiet,
}

fn button(ui: &mut egui::Ui, text: &str, kind: Kind, enabled: bool) -> egui::Response {
    // Id theo nhãn và trả focus sau khi bấm: nếu không, focus của "Dịch" rơi sang "Huỷ" hiện ra ở cùng chỗ và phím Enter sẽ huỷ lượt chạy.
    ui.push_id(text, |ui| {
        let w = &mut ui.visuals_mut().widgets;
        let (fills, stroke, fg) = match kind {
            Kind::Primary => ([YELLOW, Color32::from_rgb(0xff, 0xe0, 0x66), YELLOW], Stroke::NONE, [BG; 3]),
            Kind::Outline => ([Color32::TRANSPARENT, RAISED, RAISED], Stroke::new(1.5, TEXT), [TEXT; 3]),
            Kind::Quiet => ([Color32::TRANSPARENT, RAISED, RAISED], Stroke::new(1.0, RULE), [MUTED, TEXT, TEXT]),
        };
        for (i, v) in [&mut w.inactive, &mut w.hovered, &mut w.active].into_iter().enumerate() {
            (v.weak_bg_fill, v.bg_fill, v.bg_stroke, v.fg_stroke, v.expansion) = (fills[i], fills[i], stroke, Stroke::new(1.0, fg[i]), 0.0);
        }
        (w.active.bg_stroke, w.active.expansion) = (Stroke::new(2.0, TEXT), 3.0); // vòng focus bàn phím: egui vẽ nút đang focus bằng trạng thái này
        let label = RichText::new(text).font(FontId::new(15.0, semibold()));
        let resp = ui.add_enabled(enabled, egui::Button::new(label).min_size(vec2(0.0, 40.0)));
        if resp.clicked() {
            resp.surrender_focus();
        }
        resp
    })
    .inner
}

fn section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(18.0);
    ui.label(RichText::new(text).font(FontId::new(12.5, semibold())).color(MUTED));
    ui.add_space(2.0);
}

/// Vẽ chuỗi căn phải, mỗi chữ số trong một ô rộng bằng số 0: Barlow có số rộng hẹp khác nhau nên đồng hồ sẽ giật mỗi giây nếu vẽ thường.
fn tabular(p: &egui::Painter, right_top: egui::Pos2, text: &str, font: FontId, color: Color32) -> f32 {
    let cell = p.layout_no_wrap("0".into(), font.clone(), color).size().x;
    let mut x = right_top.x;
    for ch in text.chars().rev() {
        let g = p.layout_no_wrap(ch.to_string(), font.clone(), color);
        let w = if ch.is_ascii_digit() { cell } else { g.size().x };
        x -= w;
        p.galley(pos2(x + (w - g.size().x) / 2.0, right_top.y), g, color);
    }
    x
}

/// Chữ phụ đề: căn giữa quanh `top_center`, viền đen như phụ đề trên phim.
fn subtitle(p: &egui::Painter, top_center: egui::Pos2, text: &str, size: f32, color: Color32, max_width: f32) {
    let galley = |c: Color32| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), FontId::new(size, black()), c, max_width);
        job.halign = Align::Center;
        p.layout_job(job)
    };
    let outline = galley(Color32::BLACK);
    for (dx, dy) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0), (0.0, 2.5), (0.0, -2.5), (2.5, 0.0), (-2.5, 0.0)] {
        p.galley(top_center + vec2(dx, dy), outline.clone(), Color32::BLACK);
    }
    p.galley(top_center, galley(color), color);
}

/// Lỗi của ffmpeg hay của CLI có thể dài cả trang: khung hình chỉ hiện dòng đầu, toàn bộ nằm trong file.
fn short_error(e: &str) -> String {
    let log = std::env::temp_dir().join("china-sub-loi.txt");
    let mut first: String = e.lines().next().unwrap_or_default().chars().take(160).collect();
    if e.contains("ffprobe") {
        first += " File có thể bị hỏng hoặc không phải video: thử mở nó bằng trình phát video, hoặc chọn file khác.";
    }
    match std::fs::write(&log, e) {
        Ok(()) if e.lines().count() > 1 => format!("{first}\nToàn bộ lỗi nằm trong file {}", log.display()),
        _ => first,
    }
}

struct App {
    queue: Vec<(PathBuf, Job)>, // các video dịch lần lượt; một video thì là hàng chờ một phần tử
    paused: bool,               // lượt chạy vừa rồi dừng vì model hết lượt dùng
    settings: Settings,
    api_key: String,
    show_settings: bool,
    rx: Option<Receiver<Msg>>,
    phase: Phase,
    run: Run,
    note: String,     // kết quả của Lưu bản sao
    rejected: String, // lý do không nhận file vừa thả vào
    stopping: bool,   // đã bấm huỷ, đang chờ pipeline dừng
    confirm_cancel: Option<Instant>,
    title: String,
    ffmpeg_ok: bool,
    cli: Option<PathBuf>,
    codex: Option<PathBuf>,
    agy: Option<PathBuf>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme(&cc.egui_ctx);
        let mut app = Self {
            // shortcut: biến này chỉ để script chạy thử điền sẵn video (nhiều video cách nhau bằng dấu ;), người dùng thì kéo thả hoặc bấm Chọn video.
            queue: std::env::var_os("CHINA_SUB_GUI_VIDEO").iter().flat_map(std::env::split_paths).map(|p| (p, Job::Waiting)).collect(),
            paused: false,
            settings: cc.storage.and_then(|s| eframe::get_value(s, "settings")).unwrap_or_default(),
            api_key: std::env::var("ANTHROPIC_API_KEY").unwrap_or_default(),
            show_settings: false,
            rx: None,
            phase: Phase::Idle,
            run: Run::new(),
            note: String::new(),
            rejected: String::new(),
            stopping: false,
            confirm_cancel: None,
            title: String::new(),
            ffmpeg_ok: crate::ffmpeg_ok(),
            cli: crate::claude_cli(),
            codex: crate::codex_cli(),
            agy: crate::agy_cli(),
        };
        app.show_settings = app.ffmpeg_ok && app.problem().is_some(); // cách dịch chưa dùng được thì mở sẵn chỗ đổi
        app
    }

    /// Tên cách dịch đang chọn và nó có dùng được không.
    fn route(&self) -> (&'static str, bool) {
        let st = &self.settings;
        match (st.api, st.direct.as_str()) {
            (true, _) => ("Claude API", !self.api_key.trim().is_empty()),
            (false, "codex") => ("ChatGPT (Codex CLI)", self.codex.is_some()),
            (false, "antigravity") => ("Gemini (Antigravity CLI)", self.agy.is_some()),
            (false, _) => ("Claude Code", self.cli.is_some()),
        }
    }

    /// Thứ đang chặn việc dịch, kèm cách xử lý.
    fn problem(&self) -> Option<&'static str> {
        let st = &self.settings;
        if !self.ffmpeg_ok {
            return Some("Máy thiếu ffmpeg. Đóng app, chạy lại lệnh cài china-sub trong file hướng dẫn, rồi mở lại.");
        }
        match (self.route().1, st.api, st.direct.as_str()) {
            (true, ..) => None,
            (false, true, _) => Some("Chưa nhập API key. Nhập key trong Cài đặt, hoặc chọn cách dịch khác."),
            (false, false, "codex") => Some("Máy chưa cài Codex CLI. Chọn cách dịch khác trong Cài đặt."),
            (false, false, "antigravity") => Some("Máy chưa cài Antigravity CLI. Chọn cách dịch khác trong Cài đặt."),
            (false, false, _) => Some("Máy chưa cài Claude Code. Chọn cách dịch khác trong Cài đặt."),
        }
    }

    fn running(&self) -> bool {
        self.rx.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        // Chạy mọi video chưa xong, kể cả video lỗi ở lượt trước: tiến độ dịch dở nằm cạnh video nên không mất gì.
        let mut todo = Vec::new();
        for (i, (video, job)) in self.queue.iter_mut().enumerate() {
            if !matches!(job, Job::Done(_)) {
                *job = Job::Waiting;
                todo.push((i, video.clone()));
            }
        }
        let st = &self.settings;
        let cfg = Config {
            source: st.source.clone(),
            engine: if st.api { "api".into() } else { st.direct.clone() },
            model: match (st.api, st.direct.as_str(), st.model.trim()) {
                (false, "codex", _) => st.codex_model.trim().to_string(),
                (false, "antigravity", _) => st.agy_model.trim().to_string(),
                (true, _, "") => MODELS[0].0.to_string(), // chọn "Model khác" mà để trống
                (_, _, m) => m.to_string(),
            },
            api_key: Some(self.api_key.trim().to_string()).filter(|k| !k.is_empty()),
        };
        CANCEL.store(false, Ordering::Relaxed);
        let (log_tx, log_ctx) = (tx.clone(), ctx.clone());
        *SINK.lock().unwrap() = Some(Box::new(move |line| {
            let _ = log_tx.send(Msg::Log(line));
            log_ctx.request_repaint();
        }));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for (i, video) in todo {
                let _ = tx.send(Msg::Start(i));
                if !video.is_file() {
                    let _ = tx.send(Msg::Done(i, Err(("Không thấy file video này nữa (đã bị xoá, đổi tên, hoặc ổ đĩa chưa cắm). Bấm Chọn video để chọn lại.".into(), false))));
                    continue;
                }
                let result = crate::run(&video, &cfg).map_err(|e| (e.to_string(), CANCEL.load(Ordering::Relaxed) || e.is::<crate::Quota>()));
                let stop = matches!(result, Err((_, true)));
                let _ = tx.send(Msg::Done(i, result));
                ctx.request_repaint();
                if stop {
                    break;
                }
            }
        });
        (self.rx, self.phase, self.run, self.note, self.paused) = (Some(rx), Phase::Running, Run::new(), String::new(), false);
        (self.stopping, self.confirm_cancel, self.rejected) = (false, None, String::new());
    }

    /// Trả về true đúng lúc cả hàng chờ vừa chạy xong hoặc dừng.
    fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut end = None; // Some(lý do dừng giữa chừng, nếu có) khi cả hàng chờ đã chạy xong hoặc dừng
        for msg in rx.try_iter() {
            match msg {
                Msg::Log(line) => self.run.log(&line),
                Msg::Start(i) => (self.queue[i].1, self.run) = (Job::Running, Run::new()),
                Msg::Done(i, result) => {
                    self.run.finish(result.is_ok());
                    // Video bị dừng giữa chừng thì quay về "chờ": lượt sau chạy tiếp từ nó.
                    let (job, halt) = match result {
                        Ok(path) => (Job::Done(path), None),
                        Err((e, true)) => (Job::Waiting, Some(e)),
                        Err((e, false)) => (Job::Failed(short_error(&e)), None),
                    };
                    self.queue[i].1 = job;
                    if halt.is_some() || !self.queue.iter().any(|j| matches!(j.1, Job::Waiting)) {
                        end = Some(halt);
                    }
                }
            }
        }
        if let Some(halt) = end {
            self.rx = None;
            self.paused = halt.as_ref().is_some_and(|e| e != "Đã huỷ.");
            let many = self.queue.len() > 1;
            let failed = self.queue.iter().find_map(|(video, job)| match job {
                Job::Failed(e) if many => Some(format!("{}: {e}", video.file_name().unwrap_or_default().to_string_lossy())),
                Job::Failed(e) => Some(e.clone()),
                _ => None,
            });
            let last = self.queue.iter().rev().find_map(|j| if let Job::Done(csv) = &j.1 { Some(csv.clone()) } else { None });
            self.phase = match (halt.or(failed), last) {
                (Some(e), _) => Phase::Failed(e),
                (None, Some(csv)) => Phase::Done(csv),
                (None, None) => Phase::Idle,
            };
            return true;
        }
        false
    }

    fn browse(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Video", &VIDEO_EXT).pick_files() {
            self.set_videos(p);
        }
    }

    /// Hàng chờ mới thay hàng chờ cũ. Video dịch dở ở hàng chờ cũ không mất tiến độ: chọn lại nó là chạy tiếp.
    fn set_videos(&mut self, videos: Vec<PathBuf>) {
        if videos.is_empty() {
            return;
        }
        let is_video = |p: &PathBuf| VIDEO_EXT.contains(&p.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str());
        self.rejected = match videos.iter().find(|p| !is_video(p)) {
            Some(p) => format!("{} không phải file video. Thả file mp4, mkv, mov, avi, webm, flv, ts hoặc m4v.", p.file_name().unwrap_or_default().to_string_lossy()),
            None => String::new(),
        };
        let videos: Vec<_> = videos.into_iter().filter(is_video).collect();
        if !videos.is_empty() {
            self.queue = videos.into_iter().map(|p| (p, Job::Waiting)).collect();
            (self.phase, self.run, self.note, self.paused) = (Phase::Idle, Run::new(), String::new(), false);
        }
    }

    /// File CSV đã nằm cạnh video; nút này lưu thêm một bản ở chỗ người dùng chọn.
    fn save_copy(&mut self) {
        let Phase::Done(src) = &self.phase else { return };
        let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
        if let Some(dst) = rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file() {
            self.note = match std::fs::copy(src, &dst) {
                Ok(_) => format!("Đã lưu bản sao: {}", dst.display()),
                Err(e) => format!("Không lưu được bản sao ({e}). Thử chọn thư mục khác."),
            };
        }
    }

    fn top_strip(&self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("CHINA-SUB").font(FontId::new(14.0, semibold())).color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (name, ok) = self.route();
                // Chỉ nói điều app biết chắc (đã cài, đã có key), và chỉ lên màu khi có thứ cần xử lý.
                let item = |ui: &mut egui::Ui, ok: bool, text: String| {
                    ui.label(RichText::new(text).size(13.0).color(if ok { MUTED } else { ERR }));
                    if !ok {
                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.0, ERR);
                    }
                    ui.add_space(10.0);
                };
                let state = if !ok { "chưa dùng được" } else if self.settings.api { "đã có key" } else { "đã cài" };
                item(ui, ok, format!("{name} {state}"));
                item(ui, self.ffmpeg_ok, format!("ffmpeg {}", if self.ffmpeg_ok { "đã cài" } else { "thiếu" }));
            });
        });
    }

    fn control_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_video = !self.queue.is_empty();
                let ready = self.problem().is_none();
                match self.phase {
                    Phase::Running => {
                        // Huỷ phải bấm hai lần: một lượt chạy dài không nên mất vì một cú bấm nhầm.
                        let armed = self.confirm_cancel.is_some_and(|t| t.elapsed() < Duration::from_secs(4));
                        if self.stopping {
                            button(ui, "Đang dừng…", Kind::Outline, false);
                        } else if armed {
                            if button(ui, "Bấm lần nữa để huỷ", Kind::Outline, true).clicked() {
                                CANCEL.store(true, Ordering::Relaxed);
                                self.stopping = true;
                            }
                        } else if button(ui, "Huỷ", Kind::Outline, true).clicked() {
                            self.confirm_cancel = Some(Instant::now());
                        }
                    }
                    Phase::Done(_) => {
                        let one = self.queue.len() == 1; // nhiều video thì mỗi CSV đã nằm cạnh video của nó
                        if one && button(ui, "Lưu bản sao…", Kind::Primary, true).clicked() {
                            self.save_copy();
                        }
                        if button(ui, "Chọn video khác…", if one { Kind::Outline } else { Kind::Primary }, true).clicked() {
                            self.browse();
                        }
                    }
                    Phase::Idle | Phase::Failed(_) => {
                        let again = matches!(self.phase, Phase::Failed(_));
                        if has_video && button(ui, if again { "Dịch tiếp" } else { "Dịch" }, Kind::Primary, ready).clicked() {
                            self.start(ui.ctx());
                        }
                        let kind = if has_video { Kind::Outline } else { Kind::Primary };
                        if button(ui, "Chọn video…", kind, true).clicked() {
                            self.browse();
                        }
                    }
                }
                let open = self.show_settings;
                if button(ui, if open { "Đóng cài đặt" } else { "Cài đặt" }, Kind::Quiet, true).clicked() {
                    self.show_settings = !open;
                }
                ui.add_space(6.0);
                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add_space((ui.available_height() - 42.0).max(0.0) / 2.0);
                    let name = match &self.queue[..] {
                        [] => None,
                        [(path, _)] => path.file_name().map(|n| n.to_string_lossy().to_string()),
                        many => Some(format!("{} video", many.len())),
                    };
                    let title = RichText::new(name.as_deref().unwrap_or("Chưa chọn video")).font(FontId::new(17.0, semibold()));
                    ui.add(egui::Label::new(title.color(if name.is_some() { TEXT } else { MUTED })).truncate());
                    let source = SOURCES.iter().find(|s| s.0 == self.settings.source).map_or("", |s| s.1);
                    let summary = format!("Lời gốc: {} · dịch bằng {}", source.to_lowercase(), self.route().0);
                    ui.add(egui::Label::new(RichText::new(summary).size(13.0).color(MUTED)).truncate());
                });
            });
        });
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let running = self.running();
        (ui.spacing_mut().item_spacing.y, ui.spacing_mut().interact_size.y) = (5.0, 24.0);
        ui.add_space(18.0);
        ui.label(RichText::new("Cài đặt").font(FontId::new(20.0, semibold())));
        if running {
            ui.label(RichText::new("Đang dịch nên chưa đổi được. Cài đặt mới áp dụng cho lượt sau.").size(13.0).color(MUTED));
        }
        if let Some(problem) = self.problem() {
            ui.label(RichText::new(problem).color(ERR));
        }
        ui.add_enabled_ui(!running, |ui| {
            section(ui, "NGUỒN LỜI GỐC");
            for (value, label) in SOURCES {
                ui.radio_value(&mut self.settings.source, value.to_string(), label);
            }

            section(ui, "DỊCH BẰNG");
            let st = &mut self.settings;
            let claude_model = |ui: &mut egui::Ui, model: &mut String| {
                for (value, label) in MODELS {
                    ui.radio_value(model, value.to_string(), label);
                }
                let other = !MODELS.iter().any(|m| m.0 == model.as_str());
                if ui.radio(other, "Model khác").clicked() && !other {
                    model.clear();
                }
                if other {
                    ui.add(egui::TextEdit::singleline(model).hint_text("id model, ví dụ claude-haiku-5-5").desired_width(f32::INFINITY));
                }
            };
            ui.radio_value(&mut st.api, false, "App AI đã đăng nhập trên máy");
            if !st.api {
                ui.indent("direct", |ui| {
                    ui.label(RichText::new("Tính vào gói thuê bao của tài khoản đó.").size(13.0).color(MUTED));
                    ui.radio_value(&mut st.direct, "claude".to_string(), "Claude (Claude Code)");
                    if st.direct == "claude" {
                        ui.indent("claude_model", |ui| claude_model(ui, &mut st.model));
                    }
                    ui.radio_value(&mut st.direct, "codex".to_string(), "ChatGPT (Codex CLI)");
                    if st.direct == "codex" {
                        ui.indent("codex_model", |ui| ui.add(egui::TextEdit::singleline(&mut st.codex_model).hint_text("model mặc định của Codex").desired_width(f32::INFINITY)));
                    }
                    ui.radio_value(&mut st.direct, "antigravity".to_string(), "Gemini (Antigravity CLI)");
                    if st.direct == "antigravity" {
                        ui.indent("agy_model", |ui| ui.add(egui::TextEdit::singleline(&mut st.agy_model).hint_text("model mặc định của Antigravity").desired_width(f32::INFINITY)));
                    }
                });
            }
            ui.radio_value(&mut st.api, true, "Claude API (trả theo lượng dùng)");
            if st.api {
                ui.indent("api", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true).hint_text("API key: sk-ant-...").desired_width(f32::INFINITY));
                    ui.label(RichText::new("Key không lưu ra đĩa; mở lại app thì nhập lại.").size(13.0).color(MUTED));
                    claude_model(ui, &mut st.model);
                });
            }
        });
    }

    /// Khung hình: danh sách bước, phần trăm, dòng phụ đề báo trạng thái, vạch tiến độ ở mép dưới.
    fn screen(&self, ui: &mut egui::Ui) {
        let r = ui.max_rect().shrink2(vec2(24.0, 0.0));
        ui.allocate_rect(r, egui::Sense::hover());
        let p = ui.painter_at(r);
        let dropping = ui.ctx().input(|i| !i.raw.hovered_files.is_empty()) && !self.running();
        p.rect_filled(r, 0.0, FRAME);
        p.rect_stroke(r, 0.0, if dropping { Stroke::new(2.0, YELLOW) } else { Stroke::new(1.0, RULE) }, StrokeKind::Inside);

        let (run, narrow) = (&self.run, r.width() < 520.0);
        let has_video = !self.queue.is_empty();
        let idle = matches!(self.phase, Phase::Idle);
        let n = self.queue.len();
        let n_done = self.queue.iter().filter(|j| matches!(j.1, Job::Done(_))).count();

        // Danh sách bước, góc trên trái. Lúc chưa chạy nó cho biết tool sẽ làm những gì.
        if !narrow && (has_video || !idle) {
            for (i, name) in STEPS.iter().enumerate() {
                let y = r.top() + 30.0 + i as f32 * 25.0;
                let here = run.step == Some(i) && run.took[i].is_none();
                let (current, stopped) = (here && run.ended.is_none() && !idle, here && run.ended.is_some());
                let done = run.took[i].is_some();
                // Bước không chạy: pipeline đã đi qua nó, hoặc người dùng đã chọn sẵn nguồn lời gốc nên không cần kiểm tra.
                let skipped = !done && (run.step.is_some_and(|s| i < s) || (i == 0 && idle && self.settings.source != "auto"));
                let c = pos2(r.left() + 30.0, y);
                match (current, stopped, done) {
                    (true, ..) => p.circle_filled(c, 4.5, YELLOW),
                    (_, true, _) => p.circle_stroke(c, 4.0, Stroke::new(1.5, TEXT)),
                    (.., true) => p.circle_filled(c, 3.5, MUTED),
                    _ => p.circle_stroke(c, 3.5, Stroke::new(1.0, DIM)),
                };
                let text = match (current, stopped, run.took[i]) {
                    (true, ..) => format!("{name} · {}", clock(run.step_started.elapsed())),
                    (_, true, _) => format!("{name} · dừng ở đây"),
                    (.., Some(d)) => format!("{name} · {}", clock(d)),
                    _ if skipped => format!("{name} · bỏ qua"),
                    _ => name.to_string(),
                };
                let current = current || stopped;
                let (font, color) = if current { (FontId::new(14.0, semibold()), TEXT) } else { (FontId::proportional(14.0), if done { MUTED } else { DIM }) };
                p.text(pos2(r.left() + 44.0, y), Align2::LEFT_CENTER, text, font, color);
            }
        }

        // Phần trăm cỡ lớn và đồng hồ, góc trên phải.
        let frac = match self.phase {
            Phase::Done(_) => 1.0,
            _ => run.fraction(),
        };
        if !idle {
            let size = if narrow { 52.0 } else { 76.0 };
            let right = r.right() - 28.0;
            // Dấu % ngồi trên cùng đường chân chữ với con số: đường chân nằm ở 0,83 chiều cao dòng của Barlow.
            let (big, small) = (FontId::new(size, black()), FontId::new(size * 0.36, black()));
            let height = |f: &FontId| p.layout_no_wrap("0".into(), f.clone(), TEXT).size().y;
            let sign = p.text(pos2(right, r.top() + 18.0 + 0.83 * (height(&big) - height(&small))), Align2::RIGHT_TOP, "%", small, TEXT);
            p.text(pos2(sign.left() - 3.0, r.top() + 18.0), Align2::RIGHT_TOP, format!("{:.0}", frac * 100.0), big, TEXT);
            let label = if run.ended.is_some() { "Tổng thời gian" } else { "Đã chạy" };
            let left = tabular(&p, pos2(right, r.top() + 22.0 + size), &clock(run.elapsed()), FontId::proportional(14.0), MUTED);
            p.text(pos2(left - 5.0, r.top() + 22.0 + size), Align2::RIGHT_TOP, label, FontId::proportional(14.0), MUTED);
        }

        // Dòng phụ đề: trạng thái hiện tại, và một dòng chi tiết bên dưới.
        let (line, detail, color) = match &self.phase {
            _ if dropping => ("Thả video vào đây".to_string(), String::new(), YELLOW),
            Phase::Idle | Phase::Done(_) | Phase::Failed(_) if !self.rejected.is_empty() => ("Không nhận file này".to_string(), self.rejected.clone(), ERR),
            Phase::Idle => match self.problem() {
                Some(problem) => ("Chưa dịch được".to_string(), problem.to_string(), ERR),
                None if !has_video => ("Kéo video thả vào đây".to_string(), "hoặc bấm Chọn video ở góc dưới".to_string(), YELLOW),
                None if n > 1 => (format!("Sẵn sàng dịch {n} video"), "Dịch lần lượt từng video, có thể mất vài giờ. Cứ để cửa sổ này mở.".to_string(), YELLOW),
                None => ("Sẵn sàng dịch".to_string(), "Video dài có thể chạy vài chục phút. Cứ để cửa sổ này mở.".to_string(), YELLOW),
            },
            Phase::Running if self.stopping => ("Đang dừng lại".to_string(), "Chờ bước đang chạy dừng hẳn.".to_string(), YELLOW),
            Phase::Running => {
                let line = match (run.step, run.lines) {
                    (Some(3), Some((done, total))) => format!("Đã dịch {done} trên {total} dòng"),
                    (Some(1), _) if run.cached => "Dùng lại lời gốc đã đọc lần trước".to_string(),
                    (Some(s), _) => DOING[s].to_string(),
                    (None, _) => "Đang bắt đầu".to_string(),
                };
                // Bước gọi model không có gì để kể từng giây, nên dòng dưới luôn có ít nhất vị trí trong quy trình.
                let detail = match run.step {
                    _ if !run.detail.is_empty() => run.detail.clone(),
                    Some(s) => format!("Bước {} trên {}", s + 1, STEPS.len()),
                    None => String::new(),
                };
                (line, detail, YELLOW)
            }
            Phase::Done(_) if n > 1 => (format!("Đã dịch xong {n} video"), "Mỗi file CSV nằm cạnh video của nó, cùng tên với video.".to_string(), YELLOW),
            Phase::Done(path) => {
                let detail = if self.note.is_empty() { format!("{}\n{}", run.detail, path.display()) } else { self.note.clone() };
                let flagged = run.detail.contains("lỗi CRITICAL/HIGH, xem");
                (if flagged { "Đã dịch xong, có dòng cần xem lại" } else { "Đã dịch xong" }.to_string(), detail, YELLOW)
            }
            Phase::Failed(e) if e == "Đã huỷ." => {
                let kept = if run.took[1].is_some() { "Phần đã làm xong được giữ lại. Bấm Dịch tiếp để chạy tiếp từ chỗ dừng." } else { "Chưa có gì được lưu. Bấm Dịch tiếp để chạy lại từ đầu." };
                ("Đã huỷ".to_string(), kept.to_string(), YELLOW)
            }
            Phase::Failed(e) if self.paused => ("Tạm dừng: model hết lượt dùng".to_string(), e.clone(), YELLOW),
            Phase::Failed(e) if n > 1 => (format!("Xong {n_done} trên {n} video"), e.clone(), ERR),
            Phase::Failed(e) => ("Không dịch được".to_string(), e.clone(), ERR),
        };
        let width = r.width() - 64.0;
        let size = if narrow { 26.0 } else { 34.0 };
        let detail_job = |c: Color32| {
            let mut job = egui::text::LayoutJob::simple(detail.clone(), FontId::new(16.0, semibold()), c, width);
            (job.halign, job.wrap.max_rows) = (Align::Center, 4);
            p.layout_job(job)
        };
        // Dòng vàng đứng yên một chỗ qua mọi trạng thái: luôn chừa sẵn hai dòng chi tiết bên dưới, dù có hay không.
        let two_rows = p.layout_no_wrap("0\n0".into(), FontId::new(16.0, semibold()), TEXT).size().y;
        let detail_h = detail_job(TEXT).size().y.max(two_rows) + 8.0;
        let line_h = p.layout(line.clone(), FontId::new(size, black()), YELLOW, width).size().y;
        let top = (r.bottom() - 30.0 - detail_h - line_h).max(r.top() + 20.0);
        subtitle(&p, pos2(r.center().x, top), &line, size, color, width);
        if !detail.is_empty() {
            let at = pos2(r.center().x, top + line_h + 8.0);
            p.galley(at + vec2(0.0, 1.5), detail_job(Color32::BLACK), Color32::BLACK);
            p.galley(at, detail_job(TEXT), TEXT);
        }

        // Hàng chờ, dưới danh sách bước: video nào xong, đang chạy, lỗi, còn chờ. Một video thì không cần.
        if n > 1 {
            let x = r.left() + 30.0;
            let list_top = r.top() + if narrow { 24.0 } else { 30.0 + STEPS.len() as f32 * 25.0 + 6.0 };
            let at = self.queue.iter().position(|j| matches!(j.1, Job::Running));
            let fit = if narrow { 0 } else { (((top - 14.0 - list_top - 24.0) / 22.0).max(0.0) as usize).min(n) };
            // Không đủ chỗ cho cả hàng chờ thì giữ video đang chạy (hoặc video chưa xong đầu tiên) trong tầm nhìn.
            let focus = at.or_else(|| self.queue.iter().position(|j| !matches!(j.1, Job::Done(_)))).unwrap_or(0);
            let first = focus.saturating_sub(1).min(n - fit);
            let mut head = match at {
                Some(i) => format!("VIDEO {} TRÊN {n}", i + 1),
                None if idle => format!("HÀNG CHỜ · {n} VIDEO"),
                None => format!("ĐÃ XONG {n_done} TRÊN {n} VIDEO"),
            };
            if (1..n).contains(&fit) {
                head += &format!(" · ĐANG HIỆN {}–{}", first + 1, first + fit);
            }
            p.text(pos2(x - 5.0, list_top + 11.0), Align2::LEFT_CENTER, head, FontId::new(12.5, semibold()), MUTED);
            for (k, (video, job)) in self.queue.iter().enumerate().skip(first).take(fit) {
                let c = pos2(x, list_top + 24.0 + (k - first) as f32 * 22.0 + 11.0);
                let (state, font, color) = match job {
                    Job::Waiting => ("chờ".to_string(), FontId::proportional(14.0), DIM),
                    Job::Running => ("đang chạy".to_string(), FontId::new(14.0, semibold()), TEXT),
                    Job::Done(csv) => (format!("xong · {}", csv.display()), FontId::proportional(14.0), MUTED),
                    Job::Failed(e) => (format!("lỗi: {}", e.replace('\n', " ")), FontId::proportional(14.0), ERR),
                };
                match job {
                    Job::Waiting => p.circle_stroke(c, 3.5, Stroke::new(1.0, DIM)),
                    Job::Running => p.circle_filled(c, 4.5, YELLOW),
                    Job::Done(_) => p.circle_filled(c, 3.5, MUTED),
                    Job::Failed(_) => p.circle_stroke(c, 4.0, Stroke::new(1.5, ERR)),
                };
                let text = format!("{} · {state}", video.file_name().unwrap_or_default().to_string_lossy());
                let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width(r.right() - 28.0 - (x + 14.0));
                let galley = p.layout_job(job);
                p.galley(pos2(x + 14.0, c.y - galley.size().y / 2.0), galley, color);
            }
        }

        // Vạch tiến độ dọc mép dưới khung.
        if !idle {
            let shown = ui.ctx().animate_value_with_time(ui.scope_id().with("progress"), frac, 0.25);
            let track = Rect::from_min_max(pos2(r.left(), r.bottom() - 6.0), r.max);
            p.rect_filled(track, 0.0, RULE);
            let failed = matches!(self.phase, Phase::Failed(_));
            p.rect_filled(Rect::from_min_max(track.min, pos2(track.left() + track.width() * shown, track.bottom())), 0.0, if failed { DIM } else { YELLOW });
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.poll() {
            // Người dùng đang làm việc khác: nháy nút trên thanh tác vụ khi xong hoặc lỗi.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        let title = match &self.phase {
            Phase::Idle => "china-sub".to_string(),
            Phase::Running => format!("{:.0}% · china-sub", self.run.fraction() * 100.0),
            Phase::Done(_) => "Xong · china-sub".to_string(),
            Phase::Failed(e) if e == "Đã huỷ." => "Đã huỷ · china-sub".to_string(),
            Phase::Failed(_) => "Lỗi · china-sub".to_string(),
        };
        if title != self.title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        if self.running() {
            ui.ctx().request_repaint_after(Duration::from_millis(500)); // đồng hồ "Đã chạy"
        } else {
            self.set_videos(ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect()));
        }
        let bar = |fill: Color32| egui::Frame::NONE.fill(fill).inner_margin(egui::Margin::symmetric(24, 0));
        egui::Panel::top("top").exact_size(52.0).show_separator_line(false).frame(bar(BG)).show(ui, |ui| self.top_strip(ui));
        egui::Panel::bottom("controls").exact_size(84.0).show_separator_line(false).frame(bar(BG)).show(ui, |ui| self.control_bar(ui));
        if self.show_settings {
            egui::Panel::right("settings").exact_size(300.0).resizable(false).frame(bar(PANEL)).show(ui, |ui| {
                egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui, |ui| self.settings_panel(ui));
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ui, |ui| self.screen(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.settings);
    }
}

/// Phông Barlow ba độ đậm (nhúng sẵn, có dấu tiếng Việt) và bảng màu của khung hình.
fn theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (name, bytes, family) in [
        ("barlow", &include_bytes!("../assets/Barlow-Regular.ttf")[..], FontFamily::Proportional),
        ("barlow-semibold", &include_bytes!("../assets/Barlow-SemiBold.ttf")[..], semibold()),
        ("barlow-extrabold", &include_bytes!("../assets/Barlow-ExtraBold.ttf")[..], black()),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes).into());
        let list = fonts.families.entry(family).or_insert_with(|| fallback.clone());
        list.insert(0, name.into());
    }
    ctx.set_fonts(fonts);

    ctx.global_style_mut(|style| {
        use egui::TextStyle::{Body, Button, Heading, Small};
        style.text_styles.insert(Body, FontId::proportional(15.0));
        style.text_styles.insert(Button, FontId::proportional(15.0));
        style.text_styles.insert(Small, FontId::proportional(13.0));
        style.text_styles.insert(Heading, FontId::new(20.0, semibold()));
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(18.0, 8.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.icon_width = 18.0;
        style.spacing.indent = 22.0;
        style.spacing.scroll = egui::style::ScrollStyle::solid(); // thanh cuộn luôn thấy được, để biết Cài đặt còn nội dung bên dưới

        let v = &mut style.visuals;
        *v = egui::Visuals::dark();
        (v.panel_fill, v.window_fill, v.extreme_bg_color, v.faint_bg_color) = (BG, PANEL, FRAME, FRAME);
        (v.error_fg_color, v.weak_text_color, v.hyperlink_color) = (ERR, Some(MUTED), YELLOW);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xff, 0xd2, 0x1f, 80);
        v.selection.stroke = Stroke::new(2.0, TEXT); // vòng focus bàn phím
        v.text_cursor.stroke = Stroke::new(2.0, YELLOW);
        let w = &mut v.widgets;
        (w.noninteractive.fg_stroke.color, w.noninteractive.bg_stroke.color) = (TEXT, RULE);
        for (state, fill, fg) in [(&mut w.inactive, RAISED, TEXT), (&mut w.hovered, RULE, TEXT), (&mut w.active, FRAME, YELLOW), (&mut w.open, RAISED, TEXT)] {
            (state.bg_fill, state.weak_bg_fill, state.fg_stroke.color, state.corner_radius) = (fill, fill, fg, 4.into());
        }
        (w.inactive.bg_stroke, w.hovered.bg_stroke) = (Stroke::new(1.0, RULE), Stroke::new(1.0, MUTED)); // viền ô nhập
    });
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 600.0]).with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("china-sub", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_follows_the_log() {
        let mut run = Run::new();
        assert_eq!(run.fraction(), 0.0);
        run.log("[1/4] Đọc sub cứng trên hình (OCR, 4 frame/giây)");
        run.log("  00:00:01.000 今天天气真好");
        assert_eq!((run.step, run.detail.as_str()), (Some(1), "00:00:01.000 今天天气真好"));
        run.log("[3/4] Dịch 4 dòng bằng claude-opus-5-5 (claude)");
        assert_eq!(run.lines, Some((0, 4)));
        run.log("  2/4");
        assert!(run.took[1].is_some() && run.detail.is_empty());
        assert_eq!(run.lines, Some((2, 4)));
        assert!((run.fraction() - 0.695).abs() < 1e-4);
        run.log("[4/4] Soát");
        crate::PART.store(500, Ordering::Relaxed);
        assert!((run.fraction() - 0.935).abs() < 1e-4);
        assert_eq!(step_of("[9/4] x"), None);
        run.log("-> có sub cứng");
        assert_eq!(run.detail, "có sub cứng");
        assert_eq!(clock(Duration::from_secs(3725)), "1:02:05");
    }
}
