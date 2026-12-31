use crate::api::{
    fetch_remote_bytes, parse_cookies_file, validate_cookies, ApiClient, QrPoll, QrSession,
};
use crate::download::{run_download, DownloadError, DownloadOutcome, DownloadProgress};
use crate::models::*;
use crate::storage;
use crate::util::*;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

const BG: Color32 = Color32::from_rgb(11, 14, 20);
const CARD: Color32 = Color32::from_rgb(20, 25, 34);
const CARD_SOFT: Color32 = Color32::from_rgb(26, 33, 45);
const INPUT_BG: Color32 = Color32::from_rgb(13, 18, 26);
const BORDER: Color32 = Color32::from_rgb(36, 45, 60);
const TEXT: Color32 = Color32::from_rgb(235, 240, 247);
const MUTED: Color32 = Color32::from_rgb(145, 157, 176);
const FAINT: Color32 = Color32::from_rgb(104, 117, 136);
const ACCENT: Color32 = Color32::from_rgb(0, 174, 236);
const ACCENT_HOVER: Color32 = Color32::from_rgb(44, 197, 246);
const ACCENT_ACTIVE: Color32 = Color32::from_rgb(0, 142, 194);
const PINK: Color32 = Color32::from_rgb(251, 114, 153);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const RED: Color32 = Color32::from_rgb(248, 113, 113);
const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const WHITE: Color32 = Color32::from_rgb(255, 255, 255);

const APP_TITLE: &str = "BiliExtract · 哔哩视频提取器";
const APP_VERSION: &str = "1.2.1";
const ISSUE_URL: &str = "https://github.com/ZacharyWZH114514/BiliExtract/issues";
const LICENSE_TEXT: &str = include_str!("../LICENSE");
const THIRD_PARTY_TEXT: &str = include_str!("../THIRD_PARTY_NOTICES.md");

#[derive(Clone, Copy, PartialEq, Eq)]
enum AboutTab {
    About,
    Licenses,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LoginStatusKind {
    Waiting,
    Scanned,
    Success,
    Expired,
    Error,
}

struct ParsedBundle {
    media: ParsedMedia,
    formats: PlayFormats,
}

enum AppEvent {
    Parsed {
        task_id: u64,
        result: Result<ParsedBundle, String>,
    },
    Qualities {
        task_id: u64,
        page_idx: usize,
        result: Result<PlayFormats, String>,
    },
    Cover {
        task_id: u64,
        url: String,
        result: Result<Vec<u8>, String>,
    },
    StartupUser {
        epoch: u64,
        result: Result<Option<UserInfo>, String>,
    },
    LoginQr {
        worker_id: u64,
        url: String,
    },
    LoginStatus {
        worker_id: u64,
        kind: LoginStatusKind,
        message: String,
    },
    LoginSuccess {
        worker_id: u64,
        cookies: Vec<Cookie>,
        user: UserInfo,
    },
    LoginFailed {
        worker_id: u64,
        message: String,
    },
    DownloadProgress {
        task_id: u64,
        progress: DownloadProgress,
    },
    DownloadDone {
        task_id: u64,
        outcome: DownloadOutcome,
    },
    DownloadFailed {
        task_id: u64,
        message: String,
    },
    DownloadCancelled {
        task_id: u64,
    },
}

struct LoginUi {
    open: bool,
    qr_texture: Option<TextureHandle>,
    status: String,
    kind: LoginStatusKind,
    busy: bool,
}

impl Default for LoginUi {
    fn default() -> Self {
        Self {
            open: false,
            qr_texture: None,
            status: "请使用哔哩哔哩手机客户端扫码登录".to_string(),
            kind: LoginStatusKind::Waiting,
            busy: false,
        }
    }
}

#[derive(Clone)]
struct ToastState {
    title: String,
    detail: String,
    file: PathBuf,
    created: Instant,
}

pub struct BiliExtractApp {
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    next_task_id: u64,
    url_input: String,
    user: Option<UserInfo>,
    cookies: Vec<Cookie>,
    media: Option<ParsedMedia>,
    selected_page: usize,
    formats: Option<PlayFormats>,
    selected_quality: usize,
    cover_texture: Option<TextureHandle>,
    cover_task: Option<u64>,
    output_dir: String,
    history: Vec<HistoryItem>,
    parse_task: Option<u64>,
    parsing: bool,
    parse_error: Option<String>,
    qualities_task: Option<u64>,
    quality_error: Option<String>,
    pending_quality_refresh: bool,
    auth_epoch: u64,
    download_task: Option<u64>,
    downloading: bool,
    download_cancel: Option<Arc<AtomicBool>>,
    download_cancel_requested: bool,
    download_progress: DownloadProgress,
    download_detail: String,
    last_output: Option<PathBuf>,
    download_error: Option<String>,
    toast: Option<ToastState>,
    login: LoginUi,
    login_seq: u64,
    login_stop: Option<Arc<AtomicBool>>,
    alert: Option<String>,
    about_open: bool,
    about_tab: AboutTab,
    logo_texture: Option<TextureHandle>,
}

fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\Deng.ttf",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ];
    for path in candidates {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "cjk".to_string(),
            Arc::new(FontData::from_owned(bytes)),
        );
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("cjk".to_string());
        }
        ctx.set_fonts(fonts);
        return;
    }
}

fn install_style(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.extreme_bg_color = INPUT_BG;
    visuals.faint_bg_color = CARD_SOFT;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = AMBER;
    visuals.error_fg_color = RED;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, WHITE);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.weak_bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    visuals.widgets.inactive.bg_fill = CARD_SOFT;
    visuals.widgets.inactive.weak_bg_fill = CARD_SOFT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 45, 62);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(35, 45, 62);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(66, 84, 108));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = Color32::from_rgb(28, 38, 52);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(28, 38, 52);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.widgets.open.bg_fill = CARD_SOFT;
    visuals.widgets.open.weak_bg_fill = CARD_SOFT;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    style.spacing.window_margin = Margin::same(20);
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(11.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(20.0, FontFamily::Proportional),
    );
    ctx.set_style(style);
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn truncate_middle(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep / 2;
    let tail = keep - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

fn short_quality(label: &str) -> String {
    let parts: Vec<&str> = label.split(" · ").collect();
    if parts.len() >= 2 {
        format!("{} · {}", parts[0], parts[1])
    } else if let Some(first) = parts.first() {
        (*first).to_string()
    } else {
        String::new()
    }
}

fn same_path_text(a: &str, b: &str) -> bool {
    let clean = |s: &str| {
        s.trim()
            .trim_end_matches(|c: char| c == '\\' || c == '/')
            .to_ascii_lowercase()
    };
    clean(a) == clean(b)
}

fn bullet(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(RichText::new("•").size(13.0).color(ACCENT)).selectable(false),
        );
        ui.add(egui::Label::new(RichText::new(text).size(12.5).color(MUTED)).wrap());
    });
}

fn strip_md_inline(line: &str) -> String {
    line.replace("**", "")
        .replace('`', "")
        .replace('<', "")
        .replace('>', "")
}

/// Lightweight Markdown-ish renderer for the embedded third-party notice.
fn render_notice(ui: &mut egui::Ui, text: &str) {
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            ui.add_space(4.0);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("### ") {
            ui.add_space(3.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strip_md_inline(rest))
                        .size(12.5)
                        .strong()
                        .color(TEXT),
                )
                .selectable(false),
            );
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            ui.add_space(5.0);
            ui.add(
                egui::Label::new(
                    RichText::new(strip_md_inline(rest))
                        .size(13.5)
                        .strong()
                        .color(TEXT),
                )
                .selectable(false),
            );
            ui.add_space(2.0);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            ui.add(
                egui::Label::new(
                    RichText::new(strip_md_inline(rest))
                        .size(15.0)
                        .strong()
                        .color(TEXT),
                )
                .selectable(false),
            );
            ui.add_space(4.0);
            continue;
        }
        if trimmed.starts_with('|') {
            let cells: Vec<String> = trimmed
                .trim_matches('|')
                .split('|')
                .map(|c| strip_md_inline(c.trim()))
                .collect();
            if cells
                .iter()
                .all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch.is_whitespace()))
            {
                continue;
            }
            let is_header = cells.first().map(|c| c == "组件").unwrap_or(false);
            let line = cells.join("  ·  ");
            ui.add(
                egui::Label::new(
                    RichText::new(line)
                        .size(11.5)
                        .color(if is_header { MUTED } else { TEXT }),
                )
                .wrap(),
            );
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new("•").size(12.0).color(ACCENT))
                        .selectable(false),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(strip_md_inline(rest))
                            .size(11.5)
                            .color(MUTED),
                    )
                    .wrap(),
                );
            });
            continue;
        }
        ui.add(
            egui::Label::new(
                RichText::new(strip_md_inline(trimmed))
                    .size(11.5)
                    .color(MUTED),
            )
            .wrap(),
        );
    }
}

fn format_speed(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1024.0 * 1024.0 {
        format!("{:.2} MB/s", bytes_per_sec / (1024.0 * 1024.0))
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.0} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec.max(0.0))
    }
}

fn make_qr_texture(ctx: &egui::Context, url: &str, name: &str) -> Option<TextureHandle> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let modules = code.width();
    let colors = code.to_colors();
    let quiet = 3usize;
    let total_modules = modules + quiet * 2;
    let scale = 4usize;
    let pixels = total_modules * scale;
    let mut rgba = vec![255u8; pixels * pixels * 4];
    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] == qrcode::Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = (x + quiet) * scale + dx;
                        let py = (y + quiet) * scale + dy;
                        let i = (py * pixels + px) * 4;
                        rgba[i] = 17;
                        rgba[i + 1] = 24;
                        rgba[i + 2] = 39;
                    }
                }
            }
        }
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([pixels, pixels], &rgba);
    Some(ctx.load_texture(name, image, TextureOptions::NEAREST))
}

fn button_ex(
    ui: &mut egui::Ui,
    text: &str,
    enabled: bool,
    primary: bool,
    size: [f32; 2],
) -> egui::Response {
    let (mut bg, mut hover, mut active, mut stroke_col, mut hover_stroke) = if primary {
        (
            ACCENT,
            ACCENT_HOVER,
            ACCENT_ACTIVE,
            ACCENT,
            Color32::from_rgb(120, 220, 252),
        )
    } else {
        (
            CARD_SOFT,
            Color32::from_rgb(36, 46, 63),
            Color32::from_rgb(22, 29, 40),
            BORDER,
            Color32::from_rgb(66, 84, 108),
        )
    };
    let mut fg = WHITE;
    if !enabled {
        bg = Color32::from_rgb(28, 35, 46);
        hover = bg;
        active = bg;
        stroke_col = BORDER;
        hover_stroke = BORDER;
        fg = Color32::from_rgb(103, 115, 134);
    } else if !primary {
        fg = TEXT;
    }
    let font_size = if size[1] >= 40.0 {
        14.5
    } else if size[1] >= 32.0 {
        13.0
    } else {
        12.0
    };
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = bg;
        visuals.widgets.inactive.weak_bg_fill = bg;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, stroke_col);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, fg);
        visuals.widgets.hovered.bg_fill = hover;
        visuals.widgets.hovered.weak_bg_fill = hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, hover_stroke);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, fg);
        visuals.widgets.active.bg_fill = active;
        visuals.widgets.active.weak_bg_fill = active;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, stroke_col);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, fg);
        let button = egui::Button::new(RichText::new(text).size(font_size).color(fg))
            .min_size(egui::vec2(size[0], size[1]))
            .corner_radius(10);
        ui.add_enabled(enabled, button)
    })
    .inner
}

fn chip(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::default()
        .fill(CARD_SOFT)
        .corner_radius(8)
        .inner_margin(Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(RichText::new(text).size(12.0).color(color)).selectable(false),
            );
        });
}

fn section_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::default()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(16)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

impl BiliExtractApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        install_style(ctx);
        let logo_texture = image::load_from_memory(ICON_PNG)
            .ok()
            .map(|img| img.to_rgba8())
            .and_then(|rgba| {
                let (w, h) = rgba.dimensions();
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                Some(ctx.load_texture("app_icon", image, TextureOptions::LINEAR))
            });
        let (tx, rx) = mpsc::channel();
        let settings = storage::load_settings();
        let history = storage::load_history();
        let session = storage::load_session();
        let (cookies, user) = match session {
            Some(s) => (s.cookies, Some(s.user)),
            None => (Vec::new(), None),
        };
        let mut app = Self {
            tx,
            rx,
            next_task_id: 0,
            url_input: String::new(),
            user,
            cookies,
            media: None,
            selected_page: 0,
            formats: None,
            selected_quality: 0,
            cover_texture: None,
            cover_task: None,
            output_dir: settings.output_dir,
            history,
            parse_task: None,
            parsing: false,
            parse_error: None,
            qualities_task: None,
            quality_error: None,
            pending_quality_refresh: false,
            auth_epoch: 0,
            download_task: None,
            downloading: false,
            download_cancel: None,
            download_cancel_requested: false,
            download_progress: DownloadProgress::default(),
            download_detail: String::new(),
            last_output: None,
            download_error: None,
            toast: None,
            login: LoginUi::default(),
            login_seq: 0,
            login_stop: None,
            alert: None,
            about_open: false,
            about_tab: AboutTab::About,
            logo_texture,
        };
        // Optional demo hook for UI screenshots/tests: set BILIEXTRACT_DEMO_TOAST=1
        // to show the completion card immediately on startup.
        if std::env::var("BILIEXTRACT_DEMO_TOAST").as_deref() == Ok("1") {
            app.toast = Some(ToastState {
                title: "下载完成".to_string(),
                detail: "YOASOBI 勇者(The Brave) Official Music Video [BV1W94y1Y71j].mp4\n1080P · H.264 · 88.6 MB".to_string(),
                file: default_output_dir().join("demo-video.mp4"),
                created: Instant::now(),
            });
        }
        // Optional demo views for UI screenshots/tests:
        // BILIEXTRACT_DEMO_VIEW=about|licenses|login
        match std::env::var("BILIEXTRACT_DEMO_VIEW").as_deref() {
            Ok("about") => {
                app.about_open = true;
                app.about_tab = AboutTab::About;
            }
            Ok("licenses") => {
                app.about_open = true;
                app.about_tab = AboutTab::Licenses;
            }
            Ok("login") => {
                app.open_login(ctx);
            }
            _ => {}
        }
        app.spawn_startup_user_check(ctx);
        app
    }

    fn next_task(&mut self) -> u64 {
        self.next_task_id += 1;
        self.next_task_id
    }

    fn spawn_startup_user_check(&mut self, ctx: &egui::Context) {
        if self.cookies.is_empty() {
            return;
        }
        let cookies = self.cookies.clone();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let epoch = self.auth_epoch;
        std::thread::spawn(move || {
            let result = ApiClient::new(&cookies).and_then(|api| api.fetch_user());
            if let Err(err) = &result {
                storage::log_line(&format!("startup user check failed: {err}"));
            }
            let _ = tx.send(AppEvent::StartupUser { epoch, result });
            ctx2.request_repaint();
        });
    }

    fn spawn_cover_fetch(&mut self, ctx: &egui::Context) {
        let Some(url) = self.media.as_ref().and_then(|m| m.cover_url.clone()) else {
            self.cover_texture = None;
            self.cover_task = None;
            return;
        };
        let task_id = self.next_task();
        self.cover_task = Some(task_id);
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result =
                fetch_remote_bytes(&url, "https://www.bilibili.com/", 8 * 1024 * 1024);
            let _ = tx.send(AppEvent::Cover {
                task_id,
                url,
                result,
            });
            ctx2.request_repaint();
        });
    }

    fn request_parse(&mut self, ctx: &egui::Context) {
        if self.parsing || self.downloading {
            return;
        }
        let input = self.url_input.trim().to_string();
        if input.is_empty() {
            self.parse_error = Some("请先粘贴 B 站视频链接、BV 号或 b23.tv 短链。".to_string());
            return;
        }
        self.parse_error = None;
        self.quality_error = None;
        self.media = None;
        self.formats = None;
        self.cover_texture = None;
        self.cover_task = None;
        self.selected_page = 0;
        self.selected_quality = 0;
        self.last_output = None;
        self.download_error = None;
        self.download_progress = DownloadProgress::default();
        self.download_detail.clear();
        let task_id = self.next_task();
        self.parse_task = Some(task_id);
        self.parsing = true;
        let cookies = self.cookies.clone();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ParsedBundle, String> {
                let api = ApiClient::new(&cookies)?;
                let media = api.resolve(&input)?;
                let page = media
                    .pages
                    .first()
                    .ok_or_else(|| "该视频没有可用的分 P。".to_string())?;
                let formats = api.fetch_qualities(page)?;
                Ok(ParsedBundle { media, formats })
            })();
            if let Err(err) = &result {
                storage::log_line(&format!("parse failed: {err}"));
            }
            let _ = tx.send(AppEvent::Parsed { task_id, result });
            ctx2.request_repaint();
        });
    }

    fn apply_formats(&mut self, formats: PlayFormats) {
        if let Some(duration) = formats.duration_secs {
            if let Some(media) = &mut self.media {
                if media.pages.len() == 1 {
                    media.duration_secs = duration;
                }
                if let Some(page) = media.pages.get_mut(self.selected_page) {
                    page.duration_secs = duration;
                }
            }
        }
        self.formats = Some(formats);
        self.selected_quality = 0;
        self.quality_error = None;
    }

    fn refresh_qualities(&mut self, ctx: &egui::Context) {
        if self.media.is_none() || self.downloading || self.parsing {
            return;
        }
        let page_idx = self.selected_page;
        let Some(page) = self
            .media
            .as_ref()
            .and_then(|m| m.pages.get(page_idx))
            .cloned()
        else {
            return;
        };
        self.quality_error = None;
        self.formats = None;
        self.selected_quality = 0;
        let task_id = self.next_task();
        self.qualities_task = Some(task_id);
        let cookies = self.cookies.clone();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result = ApiClient::new(&cookies).and_then(|api| api.fetch_qualities(&page));
            if let Err(err) = &result {
                storage::log_line(&format!("fetch qualities failed: {err}"));
            }
            let _ = tx.send(AppEvent::Qualities {
                task_id,
                page_idx,
                result,
            });
            ctx2.request_repaint();
        });
    }

    fn stop_login_worker(&mut self) {
        if let Some(flag) = self.login_stop.take() {
            flag.store(true, Ordering::Relaxed);
        }
        self.login_seq += 1;
    }

    fn open_login(&mut self, ctx: &egui::Context) {
        self.login.open = true;
        self.login.qr_texture = None;
        self.login.busy = true;
        self.login.kind = LoginStatusKind::Waiting;
        self.login.status = "正在生成登录二维码…".to_string();
        self.start_login_worker(ctx);
    }

    fn start_login_worker(&mut self, ctx: &egui::Context) {
        self.stop_login_worker();
        let worker_id = self.login_seq;
        let flag = Arc::new(AtomicBool::new(false));
        self.login_stop = Some(flag.clone());
        self.login.busy = true;
        self.login.qr_texture = None;
        self.login.kind = LoginStatusKind::Waiting;
        self.login.status = "正在生成登录二维码…".to_string();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let mut session = match QrSession::new() {
                Ok(s) => s,
                Err(err) => {
                    let _ = tx.send(AppEvent::LoginFailed {
                        worker_id,
                        message: err,
                    });
                    ctx2.request_repaint();
                    return;
                }
            };
            let data = match session.refresh_qr() {
                Ok(d) => d,
                Err(err) => {
                    let _ = tx.send(AppEvent::LoginFailed {
                        worker_id,
                        message: err,
                    });
                    ctx2.request_repaint();
                    return;
                }
            };
            let _ = tx.send(AppEvent::LoginQr {
                worker_id,
                url: data.url,
            });
            ctx2.request_repaint();
            let mut last_state: Option<&'static str> = None;
            loop {
                for _ in 0..14 {
                    if flag.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                match session.poll(&data.key) {
                    QrPoll::Waiting => {
                        if last_state != Some("waiting") {
                            last_state = Some("waiting");
                            let _ = tx.send(AppEvent::LoginStatus {
                                worker_id,
                                kind: LoginStatusKind::Waiting,
                                message: "请使用哔哩哔哩手机客户端扫码登录".to_string(),
                            });
                            ctx2.request_repaint();
                        }
                    }
                    QrPoll::Scanned => {
                        if last_state != Some("scanned") {
                            last_state = Some("scanned");
                            let _ = tx.send(AppEvent::LoginStatus {
                                worker_id,
                                kind: LoginStatusKind::Scanned,
                                message: "已扫码，请在手机上确认登录".to_string(),
                            });
                            ctx2.request_repaint();
                        }
                    }
                    QrPoll::Expired => {
                        let _ = tx.send(AppEvent::LoginStatus {
                            worker_id,
                            kind: LoginStatusKind::Expired,
                            message: "二维码已过期，请点击刷新".to_string(),
                        });
                        ctx2.request_repaint();
                        return;
                    }
                    QrPoll::Success { cookies, user } => {
                        let _ = tx.send(AppEvent::LoginSuccess {
                            worker_id,
                            cookies,
                            user,
                        });
                        ctx2.request_repaint();
                        return;
                    }
                    QrPoll::Error(message) => {
                        let _ = tx.send(AppEvent::LoginFailed {
                            worker_id,
                            message,
                        });
                        ctx2.request_repaint();
                        return;
                    }
                }
            }
        });
    }

    fn import_cookies(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Cookie 文件", &["txt", "json"])
            .set_title("选择 B 站 cookies.txt")
            .pick_file()
        else {
            return;
        };
        self.stop_login_worker();
        let worker_id = self.login_seq;
        let flag = Arc::new(AtomicBool::new(false));
        self.login_stop = Some(flag.clone());
        self.login.open = true;
        self.login.qr_texture = None;
        self.login.busy = true;
        self.login.kind = LoginStatusKind::Waiting;
        self.login.status = "正在验证 Cookie…".to_string();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(Vec<Cookie>, UserInfo), String> {
                let cookies = parse_cookies_file(&path)?;
                let user = validate_cookies(&cookies)?;
                Ok((cookies, user))
            })();
            if flag.load(Ordering::Relaxed) {
                return;
            }
            match result {
                Ok((cookies, user)) => {
                    let _ = tx.send(AppEvent::LoginSuccess {
                        worker_id,
                        cookies,
                        user,
                    });
                }
                Err(message) => {
                    let _ = tx.send(AppEvent::LoginFailed {
                        worker_id,
                        message,
                    });
                }
            }
            ctx2.request_repaint();
        });
    }

    fn logout(&mut self, ctx: &egui::Context) {
        storage::clear_session();
        self.cookies.clear();
        self.user = None;
        self.auth_epoch += 1;
        storage::log_line("user logged out");
        if self.media.is_some() {
            if self.parsing || self.qualities_task.is_some() {
                self.pending_quality_refresh = true;
            } else if !self.downloading {
                self.refresh_qualities(ctx);
            }
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        if self.downloading {
            return;
        }
        let Some(media) = self.media.clone() else {
            self.download_error = Some("请先解析视频链接。".to_string());
            return;
        };
        let Some(formats) = self.formats.clone() else {
            self.download_error = Some("尚未获取到可用画质，请稍后重试。".to_string());
            return;
        };
        if self.selected_quality >= formats.options.len() {
            self.download_error = Some("请选择有效的画质。".to_string());
            return;
        }
        if self.selected_page >= media.pages.len() {
            self.download_error = Some("请选择有效的分 P。".to_string());
            return;
        }
        let out_dir = PathBuf::from(self.output_dir.trim());
        if out_dir.as_os_str().is_empty() {
            self.download_error = Some("保存目录不能为空。".to_string());
            return;
        }
        let page_idx = self.selected_page;
        let quality_idx = self.selected_quality;
        let task_id = self.next_task();
        let cancel = Arc::new(AtomicBool::new(false));
        self.download_task = Some(task_id);
        self.downloading = true;
        self.download_cancel = Some(cancel.clone());
        self.download_cancel_requested = false;
        self.download_error = None;
        self.last_output = None;
        self.download_progress = DownloadProgress {
            percent: 0.0,
            stage: "准备下载".to_string(),
            ..Default::default()
        };
        self.download_detail = "正在准备下载…".to_string();
        let tx = self.tx.clone();
        let ctx2 = ctx.clone();
        let cancel2 = cancel.clone();
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx3 = ctx2.clone();
            let result = run_download(
                &media,
                page_idx,
                &formats,
                quality_idx,
                &out_dir,
                cancel2,
                |progress| {
                    let _ = tx2.send(AppEvent::DownloadProgress {
                        task_id,
                        progress,
                    });
                    ctx3.request_repaint();
                },
            );
            match result {
                Ok(outcome) => {
                    // Fire the Windows notification from the worker at the moment of
                    // completion, independent of whether the UI is minimized or hidden
                    // behind other windows.
                    if !crate::notify::app_is_foreground() {
                        let file_name = outcome
                            .path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "视频".to_string());
                        let body = format!(
                            "{} · {} · {}",
                            truncate_chars(&file_name, 38),
                            short_quality(&outcome.quality),
                            human_size(outcome.size_bytes)
                        );
                        crate::notify::notify_download_complete(
                            "BiliExtract · 下载完成",
                            &body,
                        );
                    }
                    let _ = tx.send(AppEvent::DownloadDone { task_id, outcome });
                }
                Err(DownloadError::Cancelled) => {
                    let _ = tx.send(AppEvent::DownloadCancelled { task_id });
                }
                Err(DownloadError::Failed(message)) => {
                    let _ = tx.send(AppEvent::DownloadFailed { task_id, message });
                }
            }
            ctx2.request_repaint();
        });
    }

    fn cancel_download(&mut self) {
        if !self.downloading || self.download_cancel_requested {
            return;
        }
        if let Some(flag) = &self.download_cancel {
            flag.store(true, Ordering::Relaxed);
            self.download_cancel_requested = true;
            self.download_progress.stage = "正在取消…".to_string();
            self.download_detail = "正在取消下载并清理临时文件…".to_string();
        }
    }

    fn open_last_output(&mut self, reveal: bool) {
        let Some(path) = self.last_output.clone() else { return };
        if !path.exists() {
            self.alert = Some("文件不存在，可能已被移动或删除。".to_string());
            return;
        }
        if reveal {
            reveal_path(&path);
        } else {
            open_path(&path);
        }
    }

    fn open_output_dir(&mut self) {
        let dir = PathBuf::from(self.output_dir.trim());
        if dir.as_os_str().is_empty() {
            self.alert = Some("保存目录为空，请先设置保存目录。".to_string());
            return;
        }
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.alert = Some(format!("无法创建保存目录：{err}"));
            return;
        }
        open_path(&dir);
    }

    fn reset_output_dir(&mut self) {
        let default = default_output_dir();
        self.output_dir = default.to_string_lossy().to_string();
        let _ = storage::save_settings(&Settings {
            output_dir: self.output_dir.clone(),
        });
    }

    fn open_saved_file(&mut self, path: &Path) {
        if path.is_file() {
            open_path(path);
        } else {
            self.alert = Some("文件不存在，可能已被移动或删除。".to_string());
        }
    }

    fn reveal_saved_file(&mut self, path: &Path) {
        if path.exists() {
            reveal_path(path);
        } else {
            self.alert = Some("文件不存在，可能已被移动或删除。".to_string());
        }
    }

    fn handle_event(&mut self, ctx: &egui::Context, event: AppEvent) {
        match event {
            AppEvent::Parsed { task_id, result } => {
                if self.parse_task != Some(task_id) {
                    return;
                }
                self.parse_task = None;
                self.parsing = false;
                match result {
                    Ok(bundle) => {
                        let ParsedBundle { mut media, formats } = bundle;
                        if let Some(duration) = formats.duration_secs {
                            if media.pages.len() == 1 {
                                media.duration_secs = duration;
                            }
                            if let Some(page) = media.pages.get_mut(0) {
                                page.duration_secs = duration;
                            }
                        }
                        self.media = Some(media);
                        self.formats = Some(formats);
                        self.selected_page = 0;
                        self.selected_quality = 0;
                        self.parse_error = None;
                        self.quality_error = None;
                        self.cover_texture = None;
                        self.last_output = None;
                        self.download_error = None;
                        self.download_progress = DownloadProgress::default();
                        self.download_detail.clear();
                        self.spawn_cover_fetch(ctx);
                        if self.pending_quality_refresh {
                            self.pending_quality_refresh = false;
                            self.refresh_qualities(ctx);
                        }
                    }
                    Err(err) => {
                        self.media = None;
                        self.formats = None;
                        self.parse_error = Some(err);
                        self.cover_texture = None;
                    }
                }
            }
            AppEvent::Qualities {
                task_id,
                page_idx,
                result,
            } => {
                if self.qualities_task != Some(task_id) {
                    return;
                }
                self.qualities_task = None;
                if self.selected_page != page_idx {
                    return;
                }
                match result {
                    Ok(formats) => {
                        self.apply_formats(formats);
                    }
                    Err(err) => {
                        self.formats = None;
                        self.quality_error = Some(err);
                    }
                }
                if self.pending_quality_refresh {
                    self.pending_quality_refresh = false;
                    self.refresh_qualities(ctx);
                }
            }
            AppEvent::Cover {
                task_id,
                url,
                result,
            } => {
                if self.cover_task != Some(task_id) {
                    return;
                }
                self.cover_task = None;
                let current = self.media.as_ref().and_then(|m| m.cover_url.clone());
                if current.as_deref() != Some(url.as_str()) {
                    return;
                }
                let Ok(bytes) = result else { return };
                let Ok(img) = image::load_from_memory(&bytes) else {
                    return;
                };
                let resized = img.resize_to_fill(
                    584,
                    328,
                    image::imageops::FilterType::Lanczos3,
                );
                let rgba = resized.to_rgba8();
                let (w, h) = rgba.dimensions();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                self.cover_texture = Some(ctx.load_texture(
                    "cover",
                    color_image,
                    TextureOptions::LINEAR,
                ));
            }
            AppEvent::StartupUser { epoch, result } => {
                if epoch != self.auth_epoch {
                    return;
                }
                match result {
                    Ok(Some(user)) => {
                        self.user = Some(user.clone());
                        let _ = storage::save_session(&self.cookies, &user);
                    }
                    Ok(None) => {
                        storage::clear_session();
                        self.cookies.clear();
                        self.user = None;
                    }
                    Err(_) => {}
                }
            }
            AppEvent::LoginQr { worker_id, url } => {
                if worker_id != self.login_seq || !self.login.open {
                    return;
                }
                match make_qr_texture(ctx, &url, "login_qr") {
                    Some(texture) => {
                        self.login.qr_texture = Some(texture);
                        self.login.busy = false;
                        self.login.kind = LoginStatusKind::Waiting;
                        self.login.status =
                            "请使用哔哩哔哩手机客户端扫码登录".to_string();
                    }
                    None => {
                        self.login.busy = false;
                        self.login.kind = LoginStatusKind::Error;
                        self.login.status = "二维码生成失败，请点击刷新重试".to_string();
                    }
                }
            }
            AppEvent::LoginStatus {
                worker_id,
                kind,
                message,
            } => {
                if worker_id != self.login_seq || !self.login.open {
                    return;
                }
                self.login.kind = kind;
                self.login.status = message;
                self.login.busy = false;
            }
            AppEvent::LoginSuccess {
                worker_id,
                cookies,
                user,
            } => {
                if worker_id != self.login_seq || !self.login.open {
                    return;
                }
                let _ = storage::save_session(&cookies, &user);
                self.cookies = cookies;
                self.user = Some(user.clone());
                self.auth_epoch += 1;
                self.login.open = false;
                self.login.qr_texture = None;
                self.login.busy = false;
                self.login.status = "登录成功".to_string();
                self.login.kind = LoginStatusKind::Success;
                storage::log_line(&format!(
                    "login success: {} ({})",
                    user.uname, user.vip_label
                ));
                if let Some(flag) = self.login_stop.take() {
                    flag.store(true, Ordering::Relaxed);
                }
                if self.parsing || self.qualities_task.is_some() {
                    self.pending_quality_refresh = true;
                } else if self.media.is_some() && !self.downloading {
                    self.refresh_qualities(ctx);
                }
            }
            AppEvent::LoginFailed { worker_id, message } => {
                if worker_id != self.login_seq || !self.login.open {
                    return;
                }
                self.login.busy = false;
                self.login.kind = LoginStatusKind::Error;
                self.login.status = message.clone();
                storage::log_line(&format!("login failed: {message}"));
            }
            AppEvent::DownloadProgress { task_id, progress } => {
                if self.download_task != Some(task_id) {
                    return;
                }
                self.update_download_detail(&progress);
                self.download_progress = progress;
            }
            AppEvent::DownloadDone { task_id, outcome } => {
                if self.download_task != Some(task_id) {
                    return;
                }
                self.download_task = None;
                self.downloading = false;
                self.download_cancel = None;
                self.download_cancel_requested = false;
                self.download_error = None;
                self.last_output = Some(outcome.path.clone());
                self.download_progress.percent = 100.0;
                self.download_progress.stage = "下载完成".to_string();
                self.download_detail = format!(
                    "{} · {}",
                    short_quality(&outcome.quality),
                    human_size(outcome.size_bytes)
                );
                let item = HistoryItem {
                    title: outcome.title.clone(),
                    path: outcome.path.to_string_lossy().to_string(),
                    quality: outcome.quality.clone(),
                    size_bytes: outcome.size_bytes,
                    timestamp: now_unix(),
                };
                self.history = storage::record_history(item);
                storage::log_line(&format!(
                    "download done: {} | {} bytes | {}",
                    outcome.path.display(),
                    outcome.size_bytes,
                    outcome.quality
                ));
                let file_name = outcome
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "视频".to_string());
                let detail = format!(
                    "{}\n{} · {}",
                    truncate_chars(&file_name, 38),
                    short_quality(&outcome.quality),
                    human_size(outcome.size_bytes)
                );
                self.toast = Some(ToastState {
                    title: "下载完成".to_string(),
                    detail: detail.clone(),
                    file: outcome.path.clone(),
                    created: Instant::now(),
                });
            }
            AppEvent::DownloadFailed { task_id, message } => {
                if self.download_task != Some(task_id) {
                    return;
                }
                self.download_task = None;
                self.downloading = false;
                self.download_cancel = None;
                self.download_cancel_requested = false;
                self.download_error = Some(message.clone());
                self.download_progress.stage = "下载失败".to_string();
                self.download_detail = message.clone();
                storage::log_line(&format!("download failed: {message}"));
            }
            AppEvent::DownloadCancelled { task_id } => {
                if self.download_task != Some(task_id) {
                    return;
                }
                self.download_task = None;
                self.downloading = false;
                self.download_cancel = None;
                self.download_cancel_requested = false;
                self.download_error = None;
                self.download_progress = DownloadProgress::default();
                self.download_progress.stage = "已取消下载".to_string();
                self.download_detail = "临时文件已清理。".to_string();
                storage::log_line("download cancelled");
            }
        }
    }

    fn update_download_detail(&mut self, progress: &DownloadProgress) {
        let mut detail = String::new();
        let downloading_stage = progress.stage.starts_with("下载");
        detail.push_str(&progress.stage);
        if downloading_stage {
            if let Some(stream_percent) = progress.stream_percent {
                detail.push_str(&format!(" {:.0}%", stream_percent));
            }
            if let Some(total) = progress.total_bytes {
                if progress.downloaded_bytes > 0 {
                    detail.push_str(&format!(
                        " · {} / {}",
                        human_size(progress.downloaded_bytes),
                        human_size(total)
                    ));
                } else {
                    detail.push_str(&format!(" · {}", human_size(total)));
                }
            } else if progress.downloaded_bytes > 0 {
                detail.push_str(&format!(" · {}", human_size(progress.downloaded_bytes)));
            }
            if progress.speed_bps > 1.0 {
                detail.push_str(&format!(" · {}/s", format_speed(progress.speed_bps)));
            }
            if let Some(eta) = progress.eta_secs {
                if eta > 0.0 && progress.speed_bps > 1.0 {
                    detail.push_str(&format!(" · 剩余 {}", format_eta(eta)));
                }
            }
        }
        self.download_detail = detail;
    }

    fn show_header(&mut self, ctx: &egui::Context) {
        let mut open_about = false;
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::default()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 26,
                        right: 26,
                        top: 12,
                        bottom: 6,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(texture) = &self.logo_texture {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(
                            texture.id(),
                            Vec2::splat(40.0),
                        )));
                    }
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("BiliExtract").size(21.0).strong().color(TEXT),
                            )
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new("哔哩视频提取器 · 原生 Rust 桌面版")
                                    .size(11.5)
                                    .color(MUTED),
                            )
                            .selectable(false),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::default()
                            .fill(CARD_SOFT)
                            .corner_radius(16)
                            .inner_margin(Margin::symmetric(12, 6))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("本地处理 · 登录态加密保存")
                                            .size(11.5)
                                            .color(MUTED),
                                    )
                                    .selectable(false),
                                );
                            });
                        ui.add_space(8.0);
                        if button_ex(ui, "关于", true, false, [54.0, 30.0]).clicked() {
                            open_about = true;
                        }
                    });
                });
            });
        if open_about {
            self.about_open = true;
        }
    }

    fn show_footer(&mut self, ctx: &egui::Context) {
        let mut open_issue = false;
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::default()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 26,
                        right: 26,
                        top: 4,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("仅用于个人备份与有权保存的内容 · 非 B 站官方工具")
                                .size(11.0)
                                .color(FAINT),
                        )
                        .selectable(false),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("v{APP_VERSION} · MITNC-1.1"))
                                    .size(11.0)
                                    .color(FAINT),
                            )
                            .selectable(false),
                        );
                        ui.add_space(10.0);
                        let issue_link = ui.add(
                            egui::Label::new(
                                RichText::new("如遇 bug 请提交 Issue")
                                    .size(11.0)
                                    .color(ACCENT),
                            )
                            .sense(Sense::click()),
                        );
                        if issue_link.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if issue_link.clicked() {
                            open_issue = true;
                        }
                    });
                });
            });
        if open_issue {
            open_url(ISSUE_URL);
        }
    }

    fn show_account_card(&mut self, ui: &mut egui::Ui) {
        let user = self.user.clone();
        let mut action = 0u8;
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new("账号").size(15.0).strong().color(TEXT))
                        .selectable(false),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (text, color) = if user.is_some() {
                        ("已登录", GREEN)
                    } else {
                        ("未登录", MUTED)
                    };
                    ui.add(
                        egui::Label::new(RichText::new(text).size(12.0).color(color))
                            .selectable(false),
                    );
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                let avatar_color = if user.as_ref().map(|u| u.vip).unwrap_or(false) {
                    PINK
                } else if user.is_some() {
                    ACCENT
                } else {
                    Color32::from_rgb(44, 54, 70)
                };
                ui.painter()
                    .circle_filled(rect.center(), 24.0, avatar_color);
                let initial = user
                    .as_ref()
                    .and_then(|u| u.uname.chars().next())
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "?".to_string());
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::new(20.0, FontFamily::Proportional),
                    WHITE,
                );
                ui.add_space(2.0);
                ui.vertical(|ui| match &user {
                    Some(u) => {
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_chars(&u.uname, 20))
                                    .size(16.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .selectable(false),
                        );
                        ui.horizontal(|ui| {
                            let label = if u.vip_label.is_empty() {
                                if u.vip {
                                    "大会员"
                                } else {
                                    "普通用户"
                                }
                            } else {
                                u.vip_label.as_str()
                            };
                            if u.vip {
                                chip(ui, label, PINK);
                            } else {
                                chip(ui, label, MUTED);
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("UID {} · Lv.{}", u.mid, u.level))
                                        .size(11.5)
                                        .color(MUTED),
                                )
                                .selectable(false),
                            );
                        });
                    }
                    None => {
                        ui.add(
                            egui::Label::new(
                                RichText::new("尚未登录").size(16.0).strong().color(TEXT),
                            )
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new("未登录通常最高只有 480P")
                                    .size(12.0)
                                    .color(MUTED),
                            )
                            .selectable(false),
                        );
                    }
                });
            });
            ui.add_space(12.0);
            if user.is_some() {
                ui.add(
                    egui::Label::new(
                        RichText::new("可用画质以账号实际权限为准")
                            .size(11.5)
                            .color(MUTED),
                    )
                    .selectable(false),
                );
                ui.add_space(8.0);
                if button_ex(ui, "退出登录", true, false, [ui.available_width(), 36.0]).clicked() {
                    action = 2;
                }
            } else {
                if button_ex(ui, "扫码登录", true, true, [ui.available_width(), 40.0]).clicked() {
                    action = 1;
                }
                ui.add_space(4.0);
                if button_ex(
                    ui,
                    "导入 cookies.txt",
                    true,
                    false,
                    [ui.available_width(), 32.0],
                )
                .clicked()
                {
                    action = 3;
                }
            }
        });
        match action {
            1 => self.open_login(ui.ctx()),
            2 => self.logout(ui.ctx()),
            3 => self.import_cookies(ui.ctx()),
            _ => {}
        }
    }

    fn show_history_card(&mut self, ui: &mut egui::Ui) {
        let history = self.history.clone();
        let available = ui.available_height();
        let mut open_item: Option<PathBuf> = None;
        let mut reveal_item: Option<PathBuf> = None;
        let mut clear = false;
        let mut open_dir = false;
        section_card(ui, |ui| {
            ui.set_min_height((available - 24.0).max(180.0));
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("最近下载").size(15.0).strong().color(TEXT),
                    )
                    .selectable(false),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_ex(ui, "清空", !history.is_empty(), false, [52.0, 26.0]).clicked() {
                        clear = true;
                    }
                });
            });
            ui.add_space(8.0);
            if history.is_empty() {
                ui.add_space(26.0);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("还没有下载记录").size(13.0).color(MUTED),
                        )
                        .selectable(false),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("下载完成的视频会出现在这里")
                                .size(11.5)
                                .color(FAINT),
                        )
                        .selectable(false),
                    );
                    ui.add_space(12.0);
                    if button_ex(ui, "打开下载文件夹", true, false, [148.0, 32.0]).clicked() {
                        open_dir = true;
                    }
                });
                ui.add_space(26.0);
            } else {
                let scroll_height = (available - 142.0).max(160.0);
                ScrollArea::vertical()
                    .drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        for item in &history {
                            Frame::default()
                                .fill(CARD_SOFT)
                                .corner_radius(10)
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(truncate_chars(&item.title, 28))
                                                .size(13.0)
                                                .color(TEXT),
                                        )
                                        .selectable(false),
                                    );
                                    ui.add_space(2.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} · {}",
                                                short_quality(&item.quality),
                                                human_size(item.size_bytes)
                                            ))
                                            .size(11.0)
                                            .color(MUTED),
                                        )
                                        .selectable(false),
                                    );
                                    ui.add_space(2.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format_timestamp(item.timestamp))
                                                .size(11.0)
                                                .color(FAINT),
                                        )
                                        .selectable(false),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if button_ex(
                                            ui,
                                            "打开文件",
                                            true,
                                            false,
                                            [74.0, 26.0],
                                        )
                                        .clicked()
                                        {
                                            open_item = Some(PathBuf::from(&item.path));
                                        }
                                        if button_ex(
                                            ui,
                                            "所在位置",
                                            true,
                                            false,
                                            [74.0, 26.0],
                                        )
                                        .clicked()
                                        {
                                            reveal_item = Some(PathBuf::from(&item.path));
                                        }
                                    });
                                });
                            ui.add_space(8.0);
                        }
                    });
            }
        });
        if clear {
            self.history = storage::clear_history().unwrap_or_default();
        }
        if open_dir {
            self.open_output_dir();
        }
        if let Some(path) = open_item {
            self.open_saved_file(&path);
        }
        if let Some(path) = reveal_item {
            self.reveal_saved_file(&path);
        }
    }

    fn show_url_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let busy = self.parsing || self.downloading;
        let mut paste = false;
        let mut parse = false;
        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("视频链接").size(15.0).strong().color(TEXT),
                    )
                    .selectable(false),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("支持 BV / av / ep / ss / b23.tv")
                                .size(11.5)
                                .color(MUTED),
                        )
                        .selectable(false),
                    );
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let buttons_width = 70.0 + 92.0 + 20.0;
                let input_width = (ui.available_width() - buttons_width).max(200.0);
                let response = ui.add_sized(
                    [input_width, 44.0],
                    egui::TextEdit::singleline(&mut self.url_input)
                        .hint_text("粘贴 B 站视频链接、BV 号或 b23.tv 短链…")
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(12, 12))
                        .font(FontId::new(14.0, FontFamily::Proportional)),
                );
                if response.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !busy
                {
                    parse = true;
                }
                if button_ex(ui, "粘贴", !busy, false, [70.0, 44.0]).clicked() {
                    paste = true;
                }
                if button_ex(ui, "解析", !busy, true, [92.0, 44.0]).clicked() {
                    parse = true;
                }
            });
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new("提示：解析会读取视频信息与可用画质；下载前请确认内容与画质。")
                        .size(11.5)
                        .color(FAINT),
                )
                .selectable(false),
            );
        });
        if paste {
            if let Some(text) = read_clipboard_text() {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    self.url_input = trimmed.to_string();
                    self.parse_error = None;
                }
            }
        }
        if parse {
            self.request_parse(ctx);
        }
    }

    fn show_info_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let media = self.media.clone();
        let formats = self.formats.clone();
        let cover = self.cover_texture.clone();
        let parsing = self.parsing;
        let parse_error = self.parse_error.clone();
        let quality_error = self.quality_error.clone();
        let qualities_loading = self.qualities_task.is_some();
        let downloading = self.downloading;
        let progress = self.download_progress.clone();
        let detail = self.download_detail.clone();
        let download_error = self.download_error.clone();
        let last_output = self.last_output.clone();
        let output_dir = self.output_dir.clone();
        let dir_is_default =
            same_path_text(&output_dir, &default_output_dir().to_string_lossy());
        let cancel_requested = self.download_cancel_requested;
        let mut selected_page = self.selected_page;
        let mut selected_quality = self.selected_quality;
        let mut new_page: Option<usize> = None;
        let mut new_quality: Option<usize> = None;
        let mut action_retry = false;
        let mut action_download = false;
        let mut action_cancel = false;
        let mut action_open = false;
        let mut action_folder = false;
        let mut action_change_dir = false;
        let mut action_open_dir = false;
        let mut action_reset_dir = false;

        section_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("视频信息").size(15.0).strong().color(TEXT),
                    )
                    .selectable(false),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("视频流 + 音频流自动合并为 MP4")
                                .size(11.5)
                                .color(MUTED),
                        )
                        .selectable(false),
                    );
                });
            });
            ui.add_space(8.0);

            let Some(media) = &media else {
                if parsing {
                    ui.add_space(22.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("正在解析视频信息与可用画质…")
                                    .size(13.0)
                                    .color(MUTED),
                            )
                            .selectable(false),
                        );
                    });
                    ui.add_space(22.0);
                } else if let Some(err) = &parse_error {
                    Frame::default()
                        .fill(Color32::from_rgb(48, 26, 30))
                        .corner_radius(10)
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new("解析失败").size(14.0).strong().color(RED),
                                )
                                .selectable(false),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(err)
                                        .size(12.5)
                                        .color(Color32::from_rgb(252, 165, 165)),
                                )
                                .wrap(),
                            );
                        });
                } else {
                    ui.add_space(22.0);
                    ui.vertical_centered(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            32.0,
                            Color32::from_rgb(24, 32, 45),
                        );
                        let c = rect.center();
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![
                                c + egui::vec2(-8.0, -13.0),
                                c + egui::vec2(-8.0, 13.0),
                                c + egui::vec2(14.0, 0.0),
                            ],
                            ACCENT,
                            Stroke::NONE,
                        ));
                        ui.add_space(10.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("解析后在这里选择画质并下载")
                                    .size(15.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .selectable(false),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("视频标题、封面与可用画质会显示在这里")
                                    .size(12.0)
                                    .color(MUTED),
                            )
                            .selectable(false),
                        );
                    });
                    ui.add_space(22.0);
                }
                return;
            };

            let page = media.pages.get(selected_page);
            let page_title = page.map(|p| p.title.clone()).unwrap_or_default();
            let total_duration = page
                .map(|p| p.duration_secs)
                .unwrap_or(media.duration_secs);
            let id_label = page.map(|p| p.id_label()).unwrap_or_default();

            ui.horizontal(|ui| {
                let thumb_size = Vec2::new(280.0, 158.0);
                if let Some(texture) = &cover {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        texture.id(),
                        thumb_size,
                    )));
                } else {
                    let (rect, _) = ui.allocate_exact_size(thumb_size, Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(12),
                        Color32::from_rgb(24, 32, 45),
                    );
                    let c = rect.center();
                    ui.painter().add(egui::Shape::convex_polygon(
                        vec![
                            c + egui::vec2(-18.0, -25.0),
                            c + egui::vec2(-18.0, 25.0),
                            c + egui::vec2(26.0, 0.0),
                        ],
                        Color32::from_rgb(72, 86, 108),
                        Stroke::NONE,
                    ));
                }
                ui.add_space(4.0);
                let right_width = ui.available_width().max(220.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_width, 158.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&media.title)
                                    .size(20.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .wrap(),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            chip(
                                ui,
                                &format!("时长 {}", format_duration(total_duration)),
                                TEXT,
                            );
                            chip(
                                ui,
                                &format!("UP {}", truncate_chars(&media.uploader, 22)),
                                TEXT,
                            );
                            chip(ui, &id_label, TEXT);
                            if media.pages.len() > 1 {
                                chip(ui, &format!("共 {} P", media.pages.len()), ACCENT);
                            }
                        });
                        if media.pages.len() > 1 {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "当前：P{} · {}",
                                        page.map(|p| p.index).unwrap_or(1),
                                        truncate_chars(&page_title, 44)
                                    ))
                                    .size(12.5)
                                    .color(MUTED),
                                )
                                .wrap(),
                            );
                        }
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    "选择分 P 与画质后点击「开始下载」，将自动下载视频流与音频流并合并为 MP4。",
                                )
                                .size(12.0)
                                .color(Color32::from_rgb(118, 132, 151)),
                            )
                            .wrap(),
                        );
                    },
                );
            });
            ui.add_space(10.0);

            if media.pages.len() > 1 {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new("分 P / 剧集").size(13.0).color(MUTED))
                            .selectable(false),
                    );
                    let enabled = !downloading && !qualities_loading;
                    let selected_text = page
                        .map(|p| {
                            format!("P{} · {}", p.index, truncate_chars(&p.title, 52))
                        })
                        .unwrap_or_default();
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt("page_select")
                            .selected_text(selected_text)
                            .width(ui.available_width().clamp(240.0, 560.0))
                            .show_ui(ui, |ui| {
                                for (i, p) in media.pages.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut selected_page,
                                        i,
                                        format!(
                                            "P{} · {}",
                                            p.index,
                                            truncate_chars(&p.title, 60)
                                        ),
                                    );
                                }
                            });
                    });
                });
                ui.add_space(6.0);
            }

            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new("画质").size(13.0).color(MUTED))
                        .selectable(false),
                );
                if qualities_loading {
                    ui.spinner();
                    ui.add(
                        egui::Label::new(
                            RichText::new("正在获取可用画质…")
                                .size(12.5)
                                .color(MUTED),
                        )
                        .selectable(false),
                    );
                } else if let Some(err) = &quality_error {
                    ui.add(
                        egui::Label::new(
                            RichText::new(truncate_chars(err, 50))
                                .size(12.5)
                                .color(RED),
                        )
                        .selectable(false),
                    );
                    if button_ex(ui, "重试", true, false, [56.0, 28.0]).clicked() {
                        action_retry = true;
                    }
                } else if let Some(formats) = &formats {
                    let selected_label = formats
                        .options
                        .get(selected_quality)
                        .map(|o| o.label.clone())
                        .unwrap_or_default();
                    let enabled = !downloading && !formats.options.is_empty();
                    ui.add_enabled_ui(enabled, |ui| {
                        egui::ComboBox::from_id_salt("quality_select")
                            .selected_text(selected_label)
                            .width(ui.available_width().clamp(260.0, 580.0))
                            .show_ui(ui, |ui| {
                                for (i, option) in formats.options.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut selected_quality,
                                        i,
                                        &option.label,
                                    );
                                }
                            });
                    });
                } else {
                    ui.add(
                        egui::Label::new(
                            RichText::new("暂无可用画质").size(12.5).color(MUTED),
                        )
                        .selectable(false),
                    );
                }
            });
            if let Some(formats) = &formats {
                if let Some(warning) = &formats.warning {
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(warning).size(12.0).color(AMBER),
                        )
                        .wrap(),
                    );
                }
            }
            if let Some(err) = &quality_error {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("获取画质失败：{err}"))
                            .size(12.0)
                            .color(RED),
                    )
                    .wrap(),
                );
            }
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new("保存到").size(13.0).color(MUTED))
                        .selectable(false),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(truncate_middle(&output_dir, 32))
                            .size(12.5)
                            .color(TEXT),
                    )
                    .selectable(false),
                );
                if button_ex(ui, "打开目录", !downloading, false, [70.0, 30.0]).clicked() {
                    action_open_dir = true;
                }
                if button_ex(ui, "更改…", !downloading, false, [62.0, 30.0]).clicked() {
                    action_change_dir = true;
                }
                if button_ex(
                    ui,
                    "恢复默认",
                    !downloading && !dir_is_default,
                    false,
                    [78.0, 30.0],
                )
                .clicked()
                {
                    action_reset_dir = true;
                }
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let can_download = !downloading
                    && !qualities_loading
                    && formats
                        .as_ref()
                        .map(|f| !f.options.is_empty())
                        .unwrap_or(false);
                if button_ex(ui, "开始下载", can_download, true, [136.0, 44.0]).clicked() {
                    action_download = true;
                }
                if downloading {
                    let label = if cancel_requested {
                        "正在取消…"
                    } else {
                        "取消下载"
                    };
                    if button_ex(ui, label, !cancel_requested, false, [100.0, 44.0]).clicked() {
                        action_cancel = true;
                    }
                } else if last_output.is_some() {
                    if button_ex(ui, "打开文件", true, false, [92.0, 44.0]).clicked() {
                        action_open = true;
                    }
                    if button_ex(ui, "打开文件夹", true, false, [102.0, 44.0]).clicked() {
                        action_folder = true;
                    }
                }
            });

            let show_progress = downloading
                || !progress.stage.is_empty()
                || download_error.is_some()
                || last_output.is_some();
            if show_progress {
                ui.add_space(10.0);
                let done = last_output.is_some() && !downloading && download_error.is_none();
                let (bar_color, fraction) = if download_error.is_some() {
                    (RED, (progress.percent / 100.0).clamp(0.0, 1.0))
                } else if done {
                    (GREEN, 1.0)
                } else {
                    (ACCENT, (progress.percent / 100.0).clamp(0.0, 1.0))
                };
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .desired_width(f32::INFINITY)
                        .desired_height(8.0)
                        .fill(bar_color)
                        .corner_radius(4),
                );
                ui.add_space(5.0);
                let detail_color = if download_error.is_some() {
                    RED
                } else if done {
                    GREEN
                } else {
                    MUTED
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(&detail).size(12.5).color(detail_color),
                    )
                    .wrap(),
                );
                if let Some(path) = &last_output {
                    if !downloading {
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("已保存：{}", path.display()))
                                    .size(12.0)
                                    .color(Color32::from_rgb(118, 132, 151)),
                            )
                            .wrap(),
                        );
                    }
                }
            }
        });

        if selected_page != self.selected_page {
            new_page = Some(selected_page);
        }
        if selected_quality != self.selected_quality {
            new_quality = Some(selected_quality);
        }

        if let Some(index) = new_page {
            if index != self.selected_page {
                self.selected_page = index;
                self.selected_quality = 0;
                self.last_output = None;
                self.download_error = None;
                self.download_progress = DownloadProgress::default();
                self.download_detail.clear();
                self.refresh_qualities(ctx);
            }
        }
        if let Some(index) = new_quality {
            if index < self
                .formats
                .as_ref()
                .map(|f| f.options.len())
                .unwrap_or(0)
            {
                self.selected_quality = index;
            }
        }
        if action_retry {
            self.refresh_qualities(ctx);
        }
        if action_change_dir {
            if let Some(dir) = rfd::FileDialog::new()
                .set_directory(&self.output_dir)
                .pick_folder()
            {
                self.output_dir = dir.to_string_lossy().to_string();
                let settings = Settings {
                    output_dir: self.output_dir.clone(),
                };
                let _ = storage::save_settings(&settings);
            }
        }
        if action_open_dir {
            self.open_output_dir();
        }
        if action_reset_dir {
            self.reset_output_dir();
        }
        if action_download {
            self.start_download(ctx);
        }
        if action_cancel {
            self.cancel_download();
        }
        if action_open {
            self.open_last_output(false);
        }
        if action_folder {
            self.open_last_output(true);
        }
    }

    fn show_login_window(&mut self, ctx: &egui::Context) {
        if !self.login.open {
            return;
        }
        let mut open = self.login.open;
        let mut refresh = false;
        let mut import = false;
        egui::Window::new("登录 B 站")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(
                Frame::default()
                    .fill(CARD)
                    .corner_radius(18)
                    .inner_margin(Margin::same(22))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("使用哔哩哔哩 App 扫码登录")
                                .size(18.0)
                                .strong()
                                .color(TEXT),
                        )
                        .selectable(false),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("登录态仅保存在本机，并使用 Windows 加密。")
                                .size(11.5)
                                .color(MUTED),
                        )
                        .selectable(false),
                    );
                    ui.add_space(14.0);
                    Frame::default()
                        .fill(WHITE)
                        .corner_radius(14)
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            if let Some(texture) = &self.login.qr_texture {
                                ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                    texture.id(),
                                    Vec2::splat(224.0),
                                )));
                            } else {
                                ui.allocate_ui_with_layout(
                                    Vec2::splat(224.0),
                                    Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {
                                        ui.spinner();
                                    },
                                );
                            }
                        });
                    ui.add_space(12.0);
                    let status_color = match self.login.kind {
                        LoginStatusKind::Waiting => MUTED,
                        LoginStatusKind::Scanned => ACCENT,
                        LoginStatusKind::Success => GREEN,
                        LoginStatusKind::Expired => AMBER,
                        LoginStatusKind::Error => RED,
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.login.status)
                                .size(13.0)
                                .color(status_color),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    let refresh_enabled = !self.login.busy;
                    if button_ex(ui, "刷新二维码", refresh_enabled, false, [170.0, 36.0])
                        .clicked()
                    {
                        refresh = true;
                    }
                    ui.add_space(4.0);
                    if button_ex(ui, "导入 cookies.txt", true, false, [170.0, 32.0]).clicked()
                    {
                        import = true;
                    }
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new("也可从浏览器导出 Netscape 格式 cookies.txt 导入")
                                .size(10.5)
                                .color(FAINT),
                        )
                        .wrap(),
                    );
                });
            });
        if !open {
            self.login.open = false;
            self.stop_login_worker();
            self.login.qr_texture = None;
            self.login.busy = false;
        }
        if refresh {
            self.start_login_worker(ctx);
        }
        if import {
            self.import_cookies(ctx);
        }
    }

    fn show_about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let mut open = true;
        let mut tab = self.about_tab;
        let mut close_clicked = false;
        let logo = self.logo_texture.clone();
        egui::Window::new("关于 BiliExtract")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            .frame(
                Frame::default()
                    .fill(CARD)
                    .corner_radius(18)
                    .inner_margin(Margin::same(22))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ctx, |ui| {
                ui.set_width(580.0);
                ui.horizontal(|ui| {
                    if let Some(texture) = &logo {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(
                            texture.id(),
                            Vec2::splat(54.0),
                        )));
                    }
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new("BiliExtract")
                                    .size(22.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "版本 v{APP_VERSION} · 哔哩视频提取器 · 原生 Rust 桌面应用"
                                ))
                                .size(12.0)
                                .color(MUTED),
                            )
                            .selectable(false),
                        );
                    });
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button_ex(ui, "关于", true, tab == AboutTab::About, [88.0, 32.0])
                        .clicked()
                    {
                        tab = AboutTab::About;
                    }
                    if button_ex(
                        ui,
                        "开源许可",
                        true,
                        tab == AboutTab::Licenses,
                        [100.0, 32.0],
                    )
                    .clicked()
                    {
                        tab = AboutTab::Licenses;
                    }
                });
                ui.add_space(12.0);
                match tab {
                    AboutTab::About => {
                        ScrollArea::vertical()
                            .drag_to_scroll(false)
                            .auto_shrink([false, false])
                            .max_height(356.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("把 B 站视频，干净地存成 MP4。")
                                            .size(16.0)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "BiliExtract 是一个专注、轻量的 Windows 桌面工具：粘贴视频或番剧链接，选择分 P 与画质；软件直接请求 B 站 Web 接口，分别下载视频流与音频流，再调用内置 FFmpeg 无损合并为 MP4。",
                                        )
                                        .size(12.5)
                                        .color(TEXT),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(10.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("主要特性")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                bullet(
                                    ui,
                                    "支持 BV / av / ep / ss 链接、b23.tv 短链以及多 P / 番剧剧集",
                                );
                                bullet(
                                    ui,
                                    "哔哩哔哩手机客户端扫码登录，或导入 Netscape 格式 cookies.txt",
                                );
                                bullet(
                                    ui,
                                    "登录态使用 Windows DPAPI 加密保存在本机，不收集、不上传任何数据",
                                );
                                bullet(
                                    ui,
                                    "按账号权限列出画质：分辨率、编码、码率与预估大小一目了然",
                                );
                                bullet(
                                    ui,
                                    "4 MB 分块 Range 下载、备用 CDN 线路、实时进度与取消",
                                );
                                bullet(
                                    ui,
                                    "自动合并 MP4、下载历史、默认下载文件夹与一键打开",
                                );
                                bullet(
                                    ui,
                                    "下载完成右下角卡片提醒；应用在后台时发送 Windows 系统通知",
                                );
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("技术栈")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                ui.horizontal_wrapped(|ui| {
                                    chip(ui, "Rust 2021", ACCENT);
                                    chip(ui, "egui / eframe 0.32", TEXT);
                                    chip(ui, "reqwest", TEXT);
                                    chip(ui, "FFmpeg 9.0.2", PINK);
                                });
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("隐私与安全")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "登录 Cookie 仅通过 Windows DPAPI 加密保存在本机（安装版位于 %LOCALAPPDATA%\\BiliExtract，便携版位于程序旁的 BiliExtractData 目录），用于访问 bilibili.com 的账号接口；临时 Cookie 文件与下载缓存会在任务结束后删除。本软件不包含遥测、统计或后台上传功能。",
                                        )
                                        .size(12.5)
                                        .color(MUTED),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("免责声明")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "本软件是非官方的个人工具，与哔哩哔哩无关联。仅用于下载你有权访问和保存的内容，请遵守平台服务协议与著作权相关规定。本软件不提供付费内容破解或 DRM 绕过。",
                                        )
                                        .size(12.5)
                                        .color(MUTED),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("问题反馈")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "如遇 bug，请到 GitHub Issues 提交反馈，并尽量附上版本号、复现步骤与日志（请勿包含 Cookie、令牌或其他敏感信息）。",
                                        )
                                        .size(12.5)
                                        .color(MUTED),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(4.0);
                                if button_ex(ui, "提交 Issue", true, false, [104.0, 30.0])
                                    .clicked()
                                {
                                    open_url(ISSUE_URL);
                                }
                                ui.add_space(10.0);
                                if button_ex(
                                    ui,
                                    "查看开源许可",
                                    true,
                                    false,
                                    [124.0, 32.0],
                                )
                                .clicked()
                                {
                                    tab = AboutTab::Licenses;
                                }
                            });
                    }
                    AboutTab::Licenses => {
                        ScrollArea::vertical()
                            .drag_to_scroll(false)
                            .auto_shrink([false, false])
                            .max_height(356.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("开源许可证")
                                            .size(15.0)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            "BiliExtract 原创代码采用 MIT + No Capture License (MITNC-1.1)，属于源码公开许可（非 OSI 开源）。以下是第三方声明与 MITNC-1.1 许可全文；内置 FFmpeg 仍单独采用 GPLv3，请特别留意。",
                                        )
                                        .size(12.0)
                                        .color(MUTED),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if button_ex(
                                        ui,
                                        "FFmpeg 许可页",
                                        true,
                                        false,
                                        [112.0, 28.0],
                                    )
                                    .clicked()
                                    {
                                        open_url("https://ffmpeg.org/legal.html");
                                    }
                                    if button_ex(
                                        ui,
                                        "FFmpeg 构建来源",
                                        true,
                                        false,
                                        [128.0, 28.0],
                                    )
                                    .clicked()
                                    {
                                        open_url("https://www.gyan.dev/ffmpeg/builds/");
                                    }
                                    if button_ex(
                                        ui,
                                        "FFmpeg 官网",
                                        true,
                                        false,
                                        [96.0, 28.0],
                                    )
                                    .clicked()
                                    {
                                        open_url("https://ffmpeg.org/");
                                    }
                                });
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(6.0);
                                render_notice(ui, THIRD_PARTY_TEXT);
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("BiliExtract · MITNC-1.1 许可全文")
                                            .size(13.5)
                                            .strong()
                                            .color(TEXT),
                                    )
                                    .selectable(false),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(LICENSE_TEXT).size(11.5).color(MUTED),
                                    )
                                    .wrap(),
                                );
                            });
                    }
                }
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_ex(ui, "关闭", true, true, [92.0, 34.0]).clicked() {
                        close_clicked = true;
                    }
                });
            });
        self.about_tab = tab;
        if !open || close_clicked {
            self.about_open = false;
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        if toast.created.elapsed() > Duration::from_secs(8) {
            self.toast = None;
            return;
        }
        let mut close = false;
        let mut open_file = false;
        let mut open_folder = false;
        let mut hovered = false;
        egui::Area::new(egui::Id::new("download_complete_toast"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::RIGHT_BOTTOM, [-20.0, -44.0])
            .interactable(true)
            .show(ctx, |ui| {
                let inner = Frame::default()
                    .fill(Color32::from_rgb(21, 32, 42))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(45, 154, 126)))
                    .corner_radius(14)
                    .inner_margin(Margin::symmetric(20, 12))
                    .show(ui, |ui| {
                        ui.set_width(320.0);
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                            let center = rect.center();
                            ui.painter().circle_filled(center, 17.0, GREEN);
                            ui.painter().line_segment(
                                [
                                    center + egui::vec2(-8.0, 0.0),
                                    center + egui::vec2(-2.0, 6.0),
                                ],
                                Stroke::new(2.4, Color32::from_rgb(7, 38, 29)),
                            );
                            ui.painter().line_segment(
                                [
                                    center + egui::vec2(-2.0, 6.0),
                                    center + egui::vec2(9.0, -7.0),
                                ],
                                Stroke::new(2.4, Color32::from_rgb(7, 38, 29)),
                            );
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&toast.title)
                                                .size(14.0)
                                                .strong()
                                                .color(TEXT),
                                        )
                                        .selectable(false),
                                    );
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            let (close_rect, close_resp) = ui
                                                .allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            let center = close_rect.center();
                                            let color = if close_resp.hovered() {
                                                TEXT
                                            } else {
                                                FAINT
                                            };
                                            ui.painter().line_segment(
                                                [
                                                    center + egui::vec2(-4.0, -4.0),
                                                    center + egui::vec2(4.0, 4.0),
                                                ],
                                                Stroke::new(1.6, color),
                                            );
                                            ui.painter().line_segment(
                                                [
                                                    center + egui::vec2(-4.0, 4.0),
                                                    center + egui::vec2(4.0, -4.0),
                                                ],
                                                Stroke::new(1.6, color),
                                            );
                                            if close_resp.hovered() {
                                                ui.ctx()
                                                    .set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                            if close_resp.clicked() {
                                                close = true;
                                            }
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&toast.detail)
                                            .size(12.0)
                                            .color(MUTED),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if button_ex(ui, "打开文件", true, true, [88.0, 30.0]).clicked() {
                                open_file = true;
                            }
                            if button_ex(ui, "打开文件夹", true, false, [96.0, 30.0]).clicked() {
                                open_folder = true;
                            }
                        });
                    });
                hovered = inner.response.contains_pointer();
            });
        if hovered {
            if let Some(state) = &mut self.toast {
                state.created = Instant::now();
            }
        }
        if open_file || open_folder {
            let path = toast.file.clone();
            if path.exists() {
                if open_folder {
                    reveal_path(&path);
                } else {
                    open_path(&path);
                }
            } else {
                self.alert = Some("文件不存在，可能已被移动或删除。".to_string());
            }
            close = true;
        }
        if close {
            self.toast = None;
        }
    }

    fn show_alert(&mut self, ctx: &egui::Context) {
        let Some(message) = self.alert.clone() else {
            return;
        };
        let mut close = false;
        let mut open_issue = false;
        egui::Window::new("提示")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Tooltip)
            .frame(
                Frame::default()
                    .fill(CARD)
                    .corner_radius(16)
                    .inner_margin(Margin::same(20))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.add(
                    egui::Label::new(RichText::new(&message).size(13.5).color(TEXT)).wrap(),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if button_ex(ui, "提交 Issue", true, false, [108.0, 36.0]).clicked() {
                        open_issue = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button_ex(ui, "知道了", true, true, [104.0, 36.0]).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if open_issue {
            open_url(ISSUE_URL);
        }
        if close {
            self.alert = None;
        }
    }
}

impl eframe::App for BiliExtractApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(event) = self.rx.try_recv() {
            self.handle_event(ctx, event);
        }
        self.show_header(ctx);
        self.show_footer(ctx);
        egui::SidePanel::right("sidebar")
            .resizable(false)
            .exact_width(338.0)
            .frame(
                Frame::default()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 10,
                        right: 24,
                        top: 4,
                        bottom: 14,
                    }),
            )
            .show(ctx, |ui| {
                self.show_account_card(ui);
                ui.add_space(10.0);
                self.show_history_card(ui);
            });
        egui::CentralPanel::default()
            .frame(
                Frame::default()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 24,
                        right: 10,
                        top: 4,
                        bottom: 14,
                    }),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.show_url_card(ui, ctx);
                        ui.add_space(10.0);
                        self.show_info_card(ui, ctx);
                    });
            });
        self.show_login_window(ctx);
        self.show_about_window(ctx);
        self.show_alert(ctx);
        self.show_toast(ctx);
        if self.parsing
            || self.downloading
            || self.qualities_task.is_some()
            || self.cover_task.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(140));
        }
        if self.login.open {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

impl Drop for BiliExtractApp {
    fn drop(&mut self) {
        if let Some(flag) = &self.download_cancel {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(flag) = &self.login_stop {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

pub fn app_title() -> &'static str {
    APP_TITLE
}
