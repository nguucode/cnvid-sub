//! Giao diện cửa sổ: trái là chọn video, Translate (tiến độ + Cancel) và Output; phải là App Config.

use crate::{Config, CANCEL, SINK};
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};

const MODELS: [(&str, &str); 2] = [("claude-opus-5-5", "Opus 5.5 (dịch tốt nhất)"), ("claude-sonnet-5-5", "Sonnet 5.5 (rẻ hơn)")];
const SOURCES: [(&str, &str); 3] = [("auto", "Tự nhận diện"), ("ocr", "Đọc sub cứng trên hình (OCR)"), ("asr", "Nghe giọng nói")];

enum Msg {
    Log(String),
    Done(Result<PathBuf, String>),
}

/// Phần cấu hình được nhớ giữa các lần mở. API key không lưu ra đĩa: lấy từ biến môi trường hoặc gõ lại.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    source: String,
    api: bool,           // false: dùng trực tiếp app AI đã đăng nhập; true: dùng API
    direct: String,      // claude | codex
    model: String,       // model Claude
    codex_model: String, // rỗng: model mặc định của Codex
}

impl Default for Settings {
    fn default() -> Self {
        Self { source: "auto".into(), api: false, direct: "claude".into(), model: MODELS[0].0.into(), codex_model: String::new() }
    }
}

struct App {
    video: String,
    settings: Settings,
    api_key: String,
    rx: Option<Receiver<Msg>>, // Some: đang dịch
    progress: f32,
    status: String,
    failed: bool,
    output: Option<PathBuf>,
    ffmpeg_ok: bool,
    cli: Option<PathBuf>,
    codex: Option<PathBuf>,
}

/// Tiến độ theo bước "[n/4]" ở đầu dòng log.
fn step_progress(line: &str) -> Option<f32> {
    let n: f32 = line.trim_start().strip_prefix('[')?.split_once("/4]")?.0.parse().ok()?;
    Some((n + 0.5) / 5.0)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            video: String::new(),
            settings: cc.storage.and_then(|s| eframe::get_value(s, "settings")).unwrap_or_default(),
            api_key: std::env::var("ANTHROPIC_API_KEY").unwrap_or_default(),
            rx: None,
            progress: 0.0,
            status: String::new(),
            failed: false,
            output: None,
            ffmpeg_ok: crate::ffmpeg_ok(),
            cli: crate::claude_cli(),
            codex: crate::codex_cli(),
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let video = PathBuf::from(self.video.trim().trim_matches('"'));
        let st = &self.settings;
        let codex = !st.api && st.direct == "codex";
        let cfg = Config {
            source: st.source.clone(),
            engine: if st.api { "api".into() } else { st.direct.clone() },
            model: if codex { &st.codex_model } else { &st.model }.trim().to_string(),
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
            let result = crate::run(&video, &cfg).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
        (self.rx, self.progress, self.failed, self.output) = (Some(rx), 0.0, false, None);
        self.status = "Đang bắt đầu...".into();
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        for msg in rx.try_iter() {
            match msg {
                Msg::Log(line) => {
                    if let Some(p) = step_progress(&line) {
                        self.progress = p;
                    }
                    if !line.trim().is_empty() {
                        self.status = line.trim().to_string();
                    }
                }
                Msg::Done(Ok(path)) => {
                    (self.progress, self.output, done) = (1.0, Some(path), true);
                }
                Msg::Done(Err(e)) => {
                    (self.status, self.failed, done) = (e, true, true);
                }
            }
        }
        if done {
            self.rx = None;
        }
    }

    fn config_panel(&mut self, ui: &mut egui::Ui) {
        let running = self.rx.is_some();
        ui.add_space(12.0);
        ui.heading("App Config");
        ui.add_space(12.0);
        ui.add_enabled_ui(!running, |ui| {
            ui.strong("Nguồn lời gốc");
            for (value, label) in SOURCES {
                ui.radio_value(&mut self.settings.source, value.to_string(), label);
            }
            ui.add_space(14.0);

            ui.strong("Model dịch");
            let st = &mut self.settings;
            let claude_model = |ui: &mut egui::Ui, model: &mut String| {
                for (value, label) in MODELS {
                    ui.radio_value(model, value.to_string(), label);
                }
                ui.add(egui::TextEdit::singleline(model).hint_text("id model khác").desired_width(f32::INFINITY));
            };
            ui.radio_value(&mut st.api, false, "Dùng trực tiếp Claude / ChatGPT");
            if !st.api {
                ui.indent("direct", |ui| {
                    ui.small("Qua app đã đăng nhập trên máy, tính vào gói thuê bao.");
                    ui.radio_value(&mut st.direct, "claude".to_string(), "Claude (Claude Code)");
                    if st.direct == "claude" {
                        ui.indent("claude_model", |ui| claude_model(ui, &mut st.model));
                    }
                    ui.radio_value(&mut st.direct, "codex".to_string(), "ChatGPT (Codex CLI)");
                    if st.direct == "codex" {
                        ui.indent("codex_model", |ui| ui.add(egui::TextEdit::singleline(&mut st.codex_model).hint_text("model mặc định của Codex").desired_width(f32::INFINITY)));
                    }
                });
            }
            ui.radio_value(&mut st.api, true, "Dùng API (Claude)");
            if st.api {
                ui.indent("api", |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true).hint_text("API key: sk-ant-...").desired_width(f32::INFINITY));
                    ui.small("Key không lưu ra đĩa.");
                    claude_model(ui, &mut st.model);
                });
            }
        });
        ui.add_space(14.0);

        ui.strong("Tình trạng");
        let line = |ui: &mut egui::Ui, ok: bool, text: &str| {
            ui.colored_label(if ok { ui.visuals().text_color() } else { ui.visuals().error_fg_color }, format!("{} {text}", if ok { "✔" } else { "✖" }));
        };
        line(ui, self.ffmpeg_ok, if self.ffmpeg_ok { "ffmpeg: có" } else { "ffmpeg: thiếu (winget install Gyan.FFmpeg)" });
        let st = &self.settings;
        let (ok, text) = match (st.api, st.direct.as_str()) {
            (true, _) if self.api_key.trim().is_empty() => (false, "Claude API: chưa nhập key"),
            (true, _) => (true, "Claude API: đã có key"),
            (false, "codex") if self.codex.is_some() => (true, "Codex CLI: có (đăng nhập bằng codex login)"),
            (false, "codex") => (false, "Codex CLI: thiếu (npm i -g @openai/codex)"),
            (false, _) if self.cli.is_some() => (true, "Claude Code: có"),
            (false, _) => (false, "Claude Code: chưa cài"),
        };
        line(ui, ok, text);
    }

    fn main_panel(&mut self, ui: &mut egui::Ui) {
        let running = self.rx.is_some();
        ui.add_space(12.0);
        ui.strong("Select video");
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal(|ui| {
                let browse = ui.available_width() - 90.0;
                ui.add(egui::TextEdit::singleline(&mut self.video).hint_text("Kéo video thả vào cửa sổ, hoặc bấm Browse").desired_width(browse).min_size(egui::vec2(0.0, 28.0)).align(egui::Align2::LEFT_CENTER));
                if ui.add_sized([82.0, 28.0], egui::Button::new("Browse…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Video", &["mp4", "mkv", "mov", "avi", "webm", "flv", "ts", "m4v"]).add_filter("Mọi file", &["*"]).pick_file() {
                        self.video = p.display().to_string();
                    }
                }
            });
        });
        ui.add_space(14.0);

        if running {
            ui.horizontal(|ui| {
                let bar = ui.available_width() - 100.0;
                ui.add(egui::ProgressBar::new(self.progress).desired_width(bar).desired_height(40.0).show_percentage().animate(true));
                if ui.add_sized([92.0, 40.0], egui::Button::new("Cancel")).clicked() {
                    CANCEL.store(true, Ordering::Relaxed);
                    self.status = "Đang huỷ...".into();
                }
            });
        } else {
            let ready = !self.video.trim().is_empty();
            let size = [ui.available_width(), 40.0];
            if ui.add_enabled_ui(ready, |ui| ui.add_sized(size, egui::Button::new(egui::RichText::new("Translate").size(18.0)))).inner.clicked() {
                self.start(ui.ctx());
            }
        }
        if !self.status.is_empty() {
            let color = if self.failed { ui.visuals().error_fg_color } else { ui.visuals().weak_text_color() };
            ui.add(egui::Label::new(egui::RichText::new(&self.status).color(color)).truncate());
        }

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(14.0);

        ui.strong("Output");
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(self.output.is_some(), egui::Button::new("Download").min_size(egui::vec2(92.0, 28.0))).clicked() {
                        self.download();
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| match &self.output {
                        Some(p) => ui.add(egui::Label::new(p.display().to_string()).truncate()),
                        None => ui.weak("Chưa có file CSV"),
                    });
                });
            });
        });
    }

    /// File CSV đã nằm cạnh video; Download lưu thêm một bản ở chỗ người dùng chọn.
    fn download(&mut self) {
        let Some(src) = &self.output else { return };
        let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
        if let Some(dst) = rfd::FileDialog::new().set_file_name(name).add_filter("CSV", &["csv"]).save_file() {
            match std::fs::copy(src, &dst) {
                Ok(_) => (self.status, self.failed) = (format!("Đã lưu: {}", dst.display()), false),
                Err(e) => (self.status, self.failed) = (format!("Không lưu được: {e}"), true),
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        if self.rx.is_none() {
            if let Some(p) = ui.ctx().input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
                self.video = p.display().to_string();
            }
        }
        egui::Panel::right("config").resizable(false).exact_size(300.0).show(ui, |ui| self.config_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| self.main_panel(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.settings);
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([860.0, 580.0]).with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native("china-sub", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn step_progress_from_log() {
        assert_eq!(super::step_progress("[0/4] Kiểm tra"), Some(0.1));
        assert_eq!(super::step_progress("[4/4] Soát"), Some(0.9));
        assert_eq!(super::step_progress("  12/24"), None);
    }
}
