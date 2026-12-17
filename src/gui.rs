#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    num::NonZeroUsize,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use audio_batch_speedup::{
    AudioFormat, FileResult, ProcessOptions, ProcessSummary, collect_audio_candidates,
    is_ffmpeg_available, is_ffprobe_available, process_paths,
};
use eframe::egui;

fn load_app_icon() -> Option<egui::IconData> {
    let icon_bytes = include_bytes!("../assets/app_icon.png");
    image::load_from_memory(icon_bytes).ok().map(|img| {
        let rgba = img.into_rgba8();
        egui::IconData {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        }
    })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([780.0, 750.0])
        .with_min_inner_size([620.0, 520.0])
        .with_title("音频批量调速工具 (Audio Batch Tempo Adjuster) ");

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "audio-batch-speedup",
        native_options,
        Box::new(|cc| {
            setup_custom_fonts(&cc.egui_ctx);
            apply_dark_theme(&cc.egui_ctx);
            Ok(Box::new(AudioSpeedupApp::new()))
        }),
    )
}

fn setup_custom_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let font_paths = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhl.ttc",
        "C:\\Windows\\Fonts\\simsun.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];

    for path in font_paths {
        if let Ok(font_data) = std::fs::read(path) {
            fonts.font_data.insert(
                "chinese_font".to_owned(),
                Arc::new(egui::FontData::from_owned(font_data)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "chinese_font".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "chinese_font".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

fn apply_common_styles(ctx: &egui::Context) {
    let configure_style = |style: &mut egui::Style| {
        style.spacing.item_spacing = egui::vec2(8.0, 7.0);
        style.spacing.button_padding = egui::vec2(10.0, 6.0);
        style.spacing.scroll.floating = false;
        style.spacing.scroll.bar_width = 10.0;
        style.spacing.scroll.handle_min_length = 24.0;
        style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::new(19.0, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::new(14.5, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::new(14.0, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::new(12.5, egui::FontFamily::Proportional));
        style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::new(13.5, egui::FontFamily::Monospace));
    };

    ctx.style_mut_of(egui::Theme::Light, configure_style);
    ctx.style_mut_of(egui::Theme::Dark, configure_style);
}

fn apply_light_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    let mut visuals = egui::Visuals::light();

    // 优雅明亮的全局底色
    visuals.panel_fill = egui::Color32::from_rgb(245, 247, 250); // 浅灰蓝护眼底色
    visuals.window_fill = egui::Color32::from_rgb(255, 255, 255);
    visuals.extreme_bg_color = egui::Color32::from_rgb(255, 255, 255);
    visuals.faint_bg_color = egui::Color32::from_rgb(241, 245, 249);

    // 控件描边与圆角
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(255, 255, 255);
    visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(30, 41, 59); // 极深蓝灰 Slate-800，高对比度
    visuals.widgets.noninteractive.bg_stroke.color = egui::Color32::from_rgb(226, 232, 240);

    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(248, 250, 252);
    visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(51, 65, 85);
    visuals.widgets.inactive.bg_stroke.color = egui::Color32::from_rgb(203, 213, 225);

    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(238, 242, 255);
    visuals.widgets.hovered.fg_stroke.color = egui::Color32::from_rgb(30, 58, 138);
    visuals.widgets.hovered.bg_stroke.color = egui::Color32::from_rgb(147, 197, 253);

    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(219, 234, 254);
    visuals.widgets.active.fg_stroke.color = egui::Color32::from_rgb(30, 58, 138);

    // 主题重点色（选中、滑块）
    visuals.selection.bg_fill = egui::Color32::from_rgb(37, 99, 235);
    visuals.selection.stroke.color = egui::Color32::WHITE;

    ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
    ctx.set_visuals(visuals);
    apply_common_styles(ctx);
}

fn apply_dark_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = egui::Color32::from_rgb(24, 28, 36);
    visuals.window_fill = egui::Color32::from_rgb(32, 38, 48);
    visuals.extreme_bg_color = egui::Color32::from_rgb(20, 24, 32);
    visuals.faint_bg_color = egui::Color32::from_rgb(40, 48, 60);

    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 38, 48);
    visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(240, 244, 248);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(45, 55, 72);
    visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(220, 228, 238);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(55, 65, 85);
    visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(37, 99, 235);
    visuals.widgets.active.fg_stroke.color = egui::Color32::WHITE;

    visuals.selection.bg_fill = egui::Color32::from_rgb(59, 130, 246);

    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals(visuals);
    apply_common_styles(ctx);
}

#[derive(Clone, Debug)]
enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
struct LogEntry {
    time_str: String,
    message: String,
    level: LogLevel,
}

enum WorkerMessage {
    Item(FileResult),
    Finished(Result<ProcessSummary, String>),
}

struct AudioSpeedupApp {
    // 主题切换
    dark_mode: bool,
    theme_initialized: bool,

    // 环境变量状态
    ffmpeg_ok: bool,
    ffprobe_ok: bool,

    // 输入路径（文件或目录）
    input_paths: Vec<PathBuf>,

    // 调速参数
    speed: f32,
    speed_input_str: String,

    // 格式筛选
    fmt_ogg: bool,
    fmt_mp3: bool,
    fmt_wav: bool,
    fmt_flac: bool,
    fmt_aac: bool,
    fmt_opus: bool,
    fmt_alac: bool,
    fmt_wma: bool,

    // 并行线程数
    jobs: usize,

    // 运行状态
    is_processing: bool,
    cancel_flag: Option<Arc<AtomicBool>>,
    rx: Option<Receiver<WorkerMessage>>,

    // 进度统计
    total_files: usize,
    processed_count: usize,
    skipped_count: usize,
    failed_count: usize,

    // 日志
    logs: Vec<LogEntry>,
    auto_scroll: bool,
}

fn current_time_str() -> String {
    let now = std::time::SystemTime::now();
    let duration = now.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = duration.as_secs();
    // 简易东八区 UTC+8 时间计算
    let local_secs = (secs + 8 * 3600) % 86400;
    let hours = local_secs / 3600;
    let mins = (local_secs % 3600) / 60;
    let s = local_secs % 60;
    format!("{:02}:{:02}:{:02}", hours, mins, s)
}

impl AudioSpeedupApp {
    fn new() -> Self {
        let ffmpeg_ok = is_ffmpeg_available();
        let ffprobe_ok = is_ffprobe_available();

        Self {
            dark_mode: true,
            theme_initialized: false,
            ffmpeg_ok,
            ffprobe_ok,
            input_paths: Vec::new(),
            speed: 1.25,
            speed_input_str: "1.25".to_string(),
            fmt_ogg: true,
            fmt_mp3: true,
            fmt_wav: true,
            fmt_flac: true,
            fmt_aac: true,
            fmt_opus: true,
            fmt_alac: true,
            fmt_wma: true,
            jobs: 8,
            is_processing: false,
            cancel_flag: None,
            rx: None,
            total_files: 0,
            processed_count: 0,
            skipped_count: 0,
            failed_count: 0,
            logs: vec![LogEntry {
                time_str: current_time_str(),
                message: "欢迎使用音频批量调速工具！请添加待调速的音频文件或文件夹。".to_string(),
                level: LogLevel::Info,
            }],
            auto_scroll: true,
        }
    }

    fn selected_formats(&self) -> AudioFormat {
        let mut fmt = AudioFormat::empty();
        if self.fmt_ogg {
            fmt |= AudioFormat::OGG;
        }
        if self.fmt_mp3 {
            fmt |= AudioFormat::MP3;
        }
        if self.fmt_wav {
            fmt |= AudioFormat::WAV;
        }
        if self.fmt_flac {
            fmt |= AudioFormat::FLAC;
        }
        if self.fmt_aac {
            fmt |= AudioFormat::AAC;
        }
        if self.fmt_opus {
            fmt |= AudioFormat::OPUS;
        }
        if self.fmt_alac {
            fmt |= AudioFormat::ALAC;
        }
        if self.fmt_wma {
            fmt |= AudioFormat::WMA;
        }
        fmt
    }

    fn add_paths(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            if !self.input_paths.contains(&p) {
                self.input_paths.push(p);
            }
        }
    }

    fn start_processing(&mut self) {
        if self.input_paths.is_empty() {
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "请先添加待处理的音频文件或文件夹！".to_string(),
                level: LogLevel::Warn,
            });
            return;
        }

        if !self.speed.is_finite() || self.speed <= 0.0 {
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "倍速必须为大于 0 的有效有限数值！".to_string(),
                level: LogLevel::Error,
            });
            return;
        }

        #[allow(clippy::float_cmp)]
        if self.speed == 1.0 {
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "倍速 1.0x 不会改变速度，且会带来重编码有损劣化，已被系统拒绝！".to_string(),
                level: LogLevel::Warn,
            });
            return;
        }

        let formats = self.selected_formats();
        if formats.is_empty() {
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "至少需要勾选一种音频格式！".to_string(),
                level: LogLevel::Warn,
            });
            return;
        }

        // 收集候选文件
        let candidate_files = collect_audio_candidates(&self.input_paths);
        if candidate_files.is_empty() {
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "在所选路径下未扫描到符合格式要求的音频文件！".to_string(),
                level: LogLevel::Warn,
            });
            return;
        }

        self.total_files = candidate_files.len();
        self.processed_count = 0;
        self.skipped_count = 0;
        self.failed_count = 0;
        self.is_processing = true;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flag = Some(cancel_flag.clone());

        let (tx, rx): (Sender<WorkerMessage>, Receiver<WorkerMessage>) = channel();
        self.rx = Some(rx);

        let speed = self.speed;
        let jobs = NonZeroUsize::new(self.jobs).unwrap_or(NonZeroUsize::MIN);
        let paths = self.input_paths.clone();

        self.logs.push(LogEntry {
            time_str: current_time_str(),
            message: format!(
                "🚀 开始批处理：发现 {} 个候选文件，设定倍率：{:.2}x，并行核心：{}",
                self.total_files, speed, jobs
            ),
            level: LogLevel::Info,
        });

        // 在后台工作线程启动处理
        thread::spawn(move || {
            let mut options = ProcessOptions::new(speed).formats(formats).jobs(jobs);
            options = options.verbose();

            let tx_callback = tx.clone();
            let callback = Arc::new(move |res: FileResult| {
                let _ = tx_callback.send(WorkerMessage::Item(res));
            });

            let res = process_paths(&paths, options, Some(callback), Some(cancel_flag));

            match res {
                Ok(summary) => {
                    let _ = tx.send(WorkerMessage::Finished(Ok(summary)));
                },
                Err(e) => {
                    let _ = tx.send(WorkerMessage::Finished(Err(e.to_string())));
                },
            }
        });
    }

    fn cancel_processing(&mut self) {
        if let Some(cancel) = &self.cancel_flag {
            cancel.store(true, Ordering::Relaxed);
            self.logs.push(LogEntry {
                time_str: current_time_str(),
                message: "⏹️ 正在中止处理...（转码中的单个文件完成后将停止）".to_string(),
                level: LogLevel::Warn,
            });
        }
    }

    fn handle_worker_messages(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    WorkerMessage::Item(item) => match item {
                        FileResult::Processed(p) => {
                            self.processed_count += 1;
                            let name = p.file_name().unwrap_or_default().to_string_lossy();
                            self.logs.push(LogEntry {
                                time_str: current_time_str(),
                                message: format!("✔ 处理完成: {}", name),
                                level: LogLevel::Success,
                            });
                        },
                        FileResult::Skipped(p, reason) => {
                            self.skipped_count += 1;
                            let name = p.file_name().unwrap_or_default().to_string_lossy();
                            self.logs.push(LogEntry {
                                time_str: current_time_str(),
                                message: format!("⏭ 跳过: {} ({})", name, reason),
                                level: LogLevel::Warn,
                            });
                        },
                        FileResult::Failed(p, reason) => {
                            self.failed_count += 1;
                            let name = p.file_name().unwrap_or_default().to_string_lossy();
                            self.logs.push(LogEntry {
                                time_str: current_time_str(),
                                message: format!("❌ 失败: {} ({})", name, reason),
                                level: LogLevel::Error,
                            });
                        },
                    },
                    WorkerMessage::Finished(res) => {
                        self.is_processing = false;
                        self.cancel_flag = None;
                        match res {
                            Ok(summary) => {
                                self.logs.push(LogEntry {
                                    time_str: current_time_str(),
                                    message: format!(
                                        "🎉 批处理完成！成功: {}，跳过: {}，失败: {}",
                                        summary.processed,
                                        summary.skipped,
                                        summary.failed.len()
                                    ),
                                    level: if summary.failed.is_empty() {
                                        LogLevel::Success
                                    } else {
                                        LogLevel::Warn
                                    },
                                });
                                if let Some(log_path) = summary.failure_log {
                                    self.logs.push(LogEntry {
                                        time_str: current_time_str(),
                                        message: format!("📄 失败详细日志文件: {}", log_path.display()),
                                        level: LogLevel::Error,
                                    });
                                }
                            },
                            Err(e) => {
                                self.logs.push(LogEntry {
                                    time_str: current_time_str(),
                                    message: format!("💥 批处理异常中止: {}", e),
                                    level: LogLevel::Error,
                                });
                            },
                        }
                    },
                }
            }
        }
    }
}

// 卡片容器框架封装
fn make_card(dark: bool) -> egui::Frame {
    if dark {
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(34, 40, 52))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(55, 65, 81)))
            .corner_radius(8.0)
            .inner_margin(12.0)
    } else {
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(255, 255, 255))
            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240)))
            .corner_radius(8.0)
            .inner_margin(12.0)
    }
}

impl eframe::App for AudioSpeedupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.theme_initialized {
            if self.dark_mode {
                apply_dark_theme(ui.ctx());
            } else {
                apply_light_theme(ui.ctx());
            }
            self.theme_initialized = true;
        }

        self.handle_worker_messages();

        if self.is_processing {
            ui.ctx().request_repaint();
        }

        // 文件拖拽处理
        let dropped = ui.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let mut paths = Vec::new();
            for f in dropped {
                let p = f.path();
                if !p.as_os_str().is_empty() {
                    paths.push(p.to_path_buf());
                }
            }
            if !paths.is_empty() {
                self.add_paths(paths);
            }
        }

        let is_dark = self.dark_mode;
        let primary_text_color = if is_dark { egui::Color32::from_rgb(240, 246, 255) } else { egui::Color32::from_rgb(15, 23, 42) };
        let secondary_text_color = if is_dark { egui::Color32::from_rgb(203, 213, 225) } else { egui::Color32::from_rgb(71, 85, 105) };
        let btn_text_color = if is_dark { egui::Color32::from_rgb(240, 246, 255) } else { egui::Color32::from_rgb(30, 41, 59) };

        let bg_fill = if is_dark {
            egui::Color32::from_rgb(20, 24, 32)
        } else {
            egui::Color32::from_rgb(245, 247, 250)
        };

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg_fill).inner_margin(14.0))
            .show(ui, |ui| {
            // 1. 顶部标题栏 & 状态 & 主题切换
            ui.horizontal(|ui| {
                ui.heading(
                    egui::RichText::new("🎧 音频批量调速工具")
                        .color(primary_text_color)
                        .strong()
                );
                ui.label(
                    egui::RichText::new("v0.2.0")
                        .size(12.0)
                        .color(if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(100, 116, 139) })
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 主题切换按钮
                    let theme_text = if self.dark_mode { "☀️ 浅色模式" } else { "🌙 深色模式" };
                    if ui.button(theme_text).clicked() {
                        self.dark_mode = !self.dark_mode;
                        if self.dark_mode {
                            apply_dark_theme(ui.ctx());
                        } else {
                            apply_light_theme(ui.ctx());
                        }
                    }

                    // 环境检测状态标签
                    if self.ffprobe_ok {
                        ui.label(egui::RichText::new("✔ FFprobe 已就绪").color(egui::Color32::from_rgb(22, 163, 74)).strong().size(12.5));
                    }
                    if self.ffmpeg_ok {
                        ui.label(egui::RichText::new("✔ FFmpeg 已就绪").color(egui::Color32::from_rgb(22, 163, 74)).strong().size(12.5));
                    } else {
                        ui.label(egui::RichText::new("✖ 未找到 FFmpeg").color(egui::Color32::from_rgb(220, 38, 38)).strong().size(12.5));
                    }
                });
            });

            ui.add_space(8.0);

            // 2. 卡片一：文件与目录选择
            make_card(is_dark).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("📂 待处理文件 / 目录").color(primary_text_color).strong().size(15.0));

                    if ui.add_enabled(
                        !self.is_processing,
                        egui::Button::new(egui::RichText::new("📁 添加文件夹").color(btn_text_color))
                            .fill(if is_dark { egui::Color32::from_rgb(45, 55, 72) } else { egui::Color32::from_rgb(241, 245, 249) })
                    ).clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            self.add_paths(vec![folder]);
                        }
                    }

                    if ui.add_enabled(
                        !self.is_processing,
                        egui::Button::new(egui::RichText::new("🎵 添加音频文件").color(btn_text_color))
                            .fill(if is_dark { egui::Color32::from_rgb(45, 55, 72) } else { egui::Color32::from_rgb(241, 245, 249) })
                    ).clicked() {
                        let files = rfd::FileDialog::new()
                            .add_filter("音频文件", &["mp3", "ogg", "wav", "flac", "aac", "m4a", "opus", "wma"])
                            .pick_files();
                        if let Some(files) = files {
                            self.add_paths(files);
                        }
                    }

                    if ui.add_enabled(
                        !self.is_processing && !self.input_paths.is_empty(),
                        egui::Button::new(
                            egui::RichText::new("🗑 清空列表")
                                .color(if is_dark { egui::Color32::from_rgb(252, 165, 165) } else { egui::Color32::from_rgb(185, 28, 28) })
                        )
                        .fill(if is_dark { egui::Color32::from_rgb(70, 30, 30) } else { egui::Color32::from_rgb(254, 242, 242) })
                    ).clicked() {
                        self.input_paths.clear();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("(支持直接拖拽音频/目录到窗口)")
                                .size(12.5)
                                .color(if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(100, 116, 139) })
                        );
                    });
                });

                ui.add_space(6.0);

                // 路径展示滚动列表框
                let list_bg = if is_dark { egui::Color32::from_rgb(26, 31, 42) } else { egui::Color32::from_rgb(248, 250, 252) };
                let list_stroke = if is_dark { egui::Color32::from_rgb(51, 65, 85) } else { egui::Color32::from_rgb(226, 232, 240) };
                egui::Frame::new()
                    .fill(list_bg)
                    .stroke(egui::Stroke::new(1.0, list_stroke))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_height(75.0);
                        egui::ScrollArea::vertical().max_height(95.0).show(ui, |ui| {
                            if self.input_paths.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(24.0);
                                    ui.label(
                                        egui::RichText::new("暂未添加任何项目。点击上方按钮选择，或直接拖拽文件进窗口。")
                                            .color(if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(148, 163, 184) })
                                    );
                                });
                            } else {
                                let mut to_remove = None;
                                for (idx, p) in self.input_paths.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if !self.is_processing && ui.small_button("✕").clicked() {
                                            to_remove = Some(idx);
                                        }
                                        if p.is_dir() {
                                            ui.label("📁");
                                        } else {
                                            ui.label("🎵");
                                        }
                                        ui.label(
                                            egui::RichText::new(p.to_string_lossy())
                                                .color(if is_dark { egui::Color32::from_rgb(226, 232, 240) } else { egui::Color32::from_rgb(30, 41, 59) })
                                        );
                                    });
                                }
                                if let Some(idx) = to_remove {
                                    self.input_paths.remove(idx);
                                }
                            }
                        });
                    });
            });

            ui.add_space(8.0);

            // 3. 卡片二：调速、格式与并发配置
            make_card(is_dark).show(ui, |ui| {
                // 调速参数行
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⚡ 速度倍率:").color(primary_text_color).strong().size(14.5));

                    if ui.add_enabled(
                        !self.is_processing,
                        egui::Slider::new(&mut self.speed, 0.25..=4.00)
                            .step_by(0.05)
                            .suffix("x")
                    ).changed() {
                        self.speed_input_str = format!("{:.2}", self.speed);
                    }

                    ui.label(egui::RichText::new("数值精确输入:").color(secondary_text_color));
                    let text_edit = ui.add_enabled(
                        !self.is_processing,
                        egui::TextEdit::singleline(&mut self.speed_input_str).desired_width(55.0)
                    );
                    if text_edit.lost_focus() {
                        if let Ok(val) = self.speed_input_str.parse::<f32>() {
                            if val > 0.0 && val.is_finite() {
                                self.speed = val;
                            }
                        }
                        self.speed_input_str = format!("{:.2}", self.speed);
                    }

                    // 常用快捷按钮
                    for &s in &[0.75, 1.25, 1.5, 1.75, 2.0] {
                        let is_curr = (self.speed - s).abs() < 0.01;
                        let btn = egui::Button::new(
                            egui::RichText::new(format!("{s}x"))
                                .color(if is_curr { egui::Color32::WHITE } else { btn_text_color })
                        ).fill(if is_curr {
                            egui::Color32::from_rgb(37, 99, 235)
                        } else if is_dark {
                            egui::Color32::from_rgb(45, 55, 72)
                        } else {
                            egui::Color32::from_rgb(241, 245, 249)
                        });
                        if ui.add_enabled(!self.is_processing, btn).clicked() {
                            self.speed = s;
                            self.speed_input_str = format!("{s:.2}");
                        }
                    }
                });

                #[allow(clippy::float_cmp)]
                if self.speed == 1.0 {
                    ui.label(egui::RichText::new("⚠ 1.0x 会被软件拒绝：不改变速度且会引入额外的有损重编码损失。").color(egui::Color32::from_rgb(220, 140, 0)));
                }

                ui.add_space(5.0);

                // 格式勾选行
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🎯 目标格式:").color(primary_text_color).strong().size(14.5));
                    ui.checkbox(&mut self.fmt_mp3, "MP3");
                    ui.checkbox(&mut self.fmt_ogg, "OGG");
                    ui.checkbox(&mut self.fmt_wav, "WAV");
                    ui.checkbox(&mut self.fmt_flac, "FLAC");
                    ui.checkbox(&mut self.fmt_aac, "AAC");
                    ui.checkbox(&mut self.fmt_opus, "Opus");
                    ui.checkbox(&mut self.fmt_alac, "ALAC");
                    ui.checkbox(&mut self.fmt_wma, "WMA");

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("全部取消").clicked() {
                            self.fmt_mp3 = false;
                            self.fmt_ogg = false;
                            self.fmt_wav = false;
                            self.fmt_flac = false;
                            self.fmt_aac = false;
                            self.fmt_opus = false;
                            self.fmt_alac = false;
                            self.fmt_wma = false;
                        }
                        if ui.small_button("全选").clicked() {
                            self.fmt_mp3 = true;
                            self.fmt_ogg = true;
                            self.fmt_wav = true;
                            self.fmt_flac = true;
                            self.fmt_aac = true;
                            self.fmt_opus = true;
                            self.fmt_alac = true;
                            self.fmt_wma = true;
                        }
                    });
                });

                ui.add_space(5.0);

                // 并行任务数行
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("⚙ 并发核心:").color(primary_text_color).strong().size(14.5));
                    ui.add_enabled(
                        !self.is_processing,
                        egui::Slider::new(&mut self.jobs, 1..=32).suffix(" 核心")
                    );
                });
            });

            ui.add_space(8.0);

            // 4. 安全警告横幅
            let warn_bg = if is_dark { egui::Color32::from_rgb(50, 40, 15) } else { egui::Color32::from_rgb(254, 252, 232) };
            let warn_stroke = if is_dark { egui::Color32::from_rgb(160, 120, 20) } else { egui::Color32::from_rgb(250, 204, 21) };
            let warn_text_color = if is_dark { egui::Color32::from_rgb(253, 224, 71) } else { egui::Color32::from_rgb(161, 98, 7) };

            egui::Frame::new()
                .fill(warn_bg)
                .stroke(egui::Stroke::new(1.0, warn_stroke))
                .corner_radius(6.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("⚠️ 重要提示：").color(warn_text_color).strong());
                        ui.label(egui::RichText::new("本软件处理时会【直接原地覆盖修改原音频文件】！请在批处理前确认重要音频已做好备份。").color(warn_text_color));
                    });
                });

            ui.add_space(8.0);

            // 5. 卡片三：操作按钮与进度条
            make_card(is_dark).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if !self.is_processing {
                        let start_btn = ui.add_sized(
                            [150.0, 36.0],
                            egui::Button::new(
                                egui::RichText::new("🚀 开始批量调速")
                                    .color(egui::Color32::WHITE)
                                    .strong()
                                    .size(15.0)
                            )
                            .fill(egui::Color32::from_rgb(37, 99, 235)) // Blue-600
                            .corner_radius(6.0)
                        );
                        if start_btn.clicked() {
                            self.start_processing();
                        }
                    } else {
                        let cancel_btn = ui.add_sized(
                            [150.0, 36.0],
                            egui::Button::new(
                                egui::RichText::new("⏹ 中止处理")
                                    .color(egui::Color32::WHITE)
                                    .strong()
                                    .size(15.0)
                            )
                            .fill(egui::Color32::from_rgb(220, 38, 38)) // Red-600
                            .corner_radius(6.0)
                        );
                        if cancel_btn.clicked() {
                            self.cancel_processing();
                        }
                    }

                    ui.add_space(10.0);

                    // 进度条
                    let completed = self.processed_count + self.skipped_count + self.failed_count;
                    let fraction = if self.total_files > 0 {
                        (completed as f32 / self.total_files as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };

                    let progress_bar = egui::ProgressBar::new(fraction)
                        .show_percentage()
                        .animate(self.is_processing)
                        .text(format!("{completed} / {}", self.total_files));
                    ui.add_sized([ui.available_width(), 36.0], progress_bar);
                });

                ui.add_space(6.0);

                // 统计徽章指标
                ui.horizontal(|ui| {
                    // 成功徽章
                    ui.label(
                        egui::RichText::new(format!(" ✔ 成功: {} ", self.processed_count))
                            .color(egui::Color32::from_rgb(22, 101, 52))
                            .background_color(if is_dark { egui::Color32::from_rgb(20, 50, 30) } else { egui::Color32::from_rgb(220, 252, 231) })
                            .strong()
                    );
                    // 跳过徽章
                    ui.label(
                        egui::RichText::new(format!(" ⏭ 跳过: {} ", self.skipped_count))
                            .color(egui::Color32::from_rgb(133, 77, 14))
                            .background_color(if is_dark { egui::Color32::from_rgb(50, 40, 20) } else { egui::Color32::from_rgb(254, 249, 195) })
                            .strong()
                    );
                    // 失败徽章
                    let fail_text = format!(" ❌ 失败: {} ", self.failed_count);
                    if self.failed_count > 0 {
                        ui.label(
                            egui::RichText::new(fail_text)
                                .color(egui::Color32::from_rgb(185, 28, 28))
                                .background_color(if is_dark { egui::Color32::from_rgb(60, 20, 20) } else { egui::Color32::from_rgb(254, 226, 226) })
                                .strong()
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(fail_text)
                                .color(if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(100, 116, 139) })
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("清空日志").clicked() {
                            self.logs.clear();
                        }
                        ui.checkbox(&mut self.auto_scroll, "自动滚屏");
                    });
                });
            });

            ui.add_space(8.0);

            // 6. 卡片四：实时日志视窗（纯净背景，清晰易读）
            make_card(is_dark).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("📝 实时处理日志").color(primary_text_color).strong().size(15.0));
                    ui.label(
                        egui::RichText::new(format!("({} 条记录)", self.logs.len()))
                            .size(12.5)
                            .color(if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(100, 116, 139) })
                    );
                });

                ui.add_space(4.0);

                let log_bg = if is_dark { egui::Color32::from_rgb(18, 22, 30) } else { egui::Color32::from_rgb(248, 250, 252) };
                let log_stroke = if is_dark { egui::Color32::from_rgb(51, 65, 85) } else { egui::Color32::from_rgb(226, 232, 240) };

                egui::Frame::new()
                    .fill(log_bg)
                    .stroke(egui::Stroke::new(1.0, log_stroke))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        let scroll = egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                            .max_height(220.0)
                            .min_scrolled_height(140.0)
                            .stick_to_bottom(self.auto_scroll);

                        scroll.show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            for log in &self.logs {
                                let (prefix_color, msg_color) = match log.level {
                                    LogLevel::Info => (
                                        if is_dark { egui::Color32::from_rgb(148, 163, 184) } else { egui::Color32::from_rgb(100, 116, 139) },
                                        if is_dark { egui::Color32::from_rgb(226, 232, 240) } else { egui::Color32::from_rgb(51, 65, 85) },
                                    ),
                                    LogLevel::Success => (
                                        egui::Color32::from_rgb(22, 163, 74),
                                        if is_dark { egui::Color32::from_rgb(74, 222, 128) } else { egui::Color32::from_rgb(22, 163, 74) },
                                    ),
                                    LogLevel::Warn => (
                                        egui::Color32::from_rgb(217, 119, 6),
                                        if is_dark { egui::Color32::from_rgb(251, 191, 36) } else { egui::Color32::from_rgb(217, 119, 6) },
                                    ),
                                    LogLevel::Error => (
                                        egui::Color32::from_rgb(220, 38, 38),
                                        if is_dark { egui::Color32::from_rgb(248, 113, 113) } else { egui::Color32::from_rgb(220, 38, 38) },
                                    ),
                                };

                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("[{}]", log.time_str))
                                            .color(prefix_color)
                                            .size(12.5)
                                    );
                                    ui.label(
                                        egui::RichText::new(&log.message)
                                            .color(msg_color)
                                            .size(13.5)
                                    );
                                });
                            }
                        });
                    });
            });
        });
    }
}
