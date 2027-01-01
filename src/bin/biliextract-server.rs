#[allow(dead_code)]
#[path = "../api.rs"]
mod api;
#[allow(dead_code)]
#[path = "../download.rs"]
mod download;
#[allow(dead_code)]
#[path = "../ffmpeg.rs"]
mod ffmpeg;
#[allow(dead_code)]
#[path = "../models.rs"]
mod models;
#[path = "../server_storage.rs"]
mod server_storage;
#[allow(dead_code)]
#[path = "../util.rs"]
mod util;

use api::{validate_cookies, ApiClient, QrPoll, QrSession};
use download::{run_download, DownloadError, DownloadProgress};
use models::{Cookie, HistoryItem, UserInfo};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use util::{ensure_app_dir, now_unix};

const INDEX_HTML: &str = include_str!("../../web/index.html");
const ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

#[derive(Clone)]
struct QrLoginState {
    session: QrSession,
    key: String,
}

#[derive(Clone)]
struct TaskView {
    id: String,
    title: String,
    quality: String,
    stage: String,
    percent: f32,
    speed_bps: f64,
    eta_secs: Option<f64>,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    status: String,
    error: Option<String>,
    path: Option<String>,
    created_at: i64,
}

impl TaskView {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "quality": self.quality,
            "stage": self.stage,
            "percent": self.percent,
            "speed_bps": self.speed_bps,
            "eta_secs": self.eta_secs,
            "downloaded_bytes": self.downloaded_bytes,
            "total_bytes": self.total_bytes,
            "status": self.status,
            "error": self.error,
            "path": self.path,
            "created_at": self.created_at,
        })
    }
}

struct TaskEntry {
    view: TaskView,
    cancel: Option<Arc<AtomicBool>>,
}

struct AppState {
    download_dir: Mutex<PathBuf>,
    default_download_dir: PathBuf,
    cookies: Mutex<Vec<Cookie>>,
    user: Mutex<Option<UserInfo>>,
    history: Mutex<Vec<HistoryItem>>,
    tasks: Mutex<HashMap<String, TaskEntry>>,
    next_task: AtomicU64,
    qr: Mutex<Option<QrLoginState>>,
}

impl AppState {
    fn cookie_snapshot(&self) -> Vec<Cookie> {
        self.cookies.lock().unwrap().clone()
    }

    fn prune_tasks(&self) {
        let mut tasks = self.tasks.lock().unwrap();
        let cutoff = now_unix() - 24 * 3600;
        tasks.retain(|_, entry| {
            entry.view.created_at >= cutoff
                || matches!(entry.view.status.as_str(), "running" | "parsing" | "queued")
        });
        if tasks.len() > 60 {
            let mut finished: Vec<(String, i64)> = tasks
                .iter()
                .filter(|(_, e)| {
                    !matches!(e.view.status.as_str(), "running" | "parsing" | "queued")
                })
                .map(|(id, e)| (id.clone(), e.view.created_at))
                .collect();
            finished.sort_by_key(|(_, created)| *created);
            for (id, _) in finished.into_iter().take(tasks.len().saturating_sub(60)) {
                tasks.remove(&id);
            }
        }
    }
}

fn respond_json(request: Request, status: u16, value: Value) {
    let body = value.to_string();
    let response = Response::from_string(body)
        .with_status_code(StatusCode(status))
        .with_header(
            Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..])
                .unwrap(),
        )
        .with_header(Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap());
    let _ = request.respond(response);
}

fn respond_html(request: Request, html: &'static str) {
    let response = Response::from_string(html)
        .with_header(
            Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
        )
        .with_header(Header::from_bytes(&b"Cache-Control"[..], &b"no-cache"[..]).unwrap());
    let _ = request.respond(response);
}

fn error_json(message: impl Into<String>) -> Value {
    json!({"ok": false, "error": message.into()})
}

fn parse_json_body(body: &[u8]) -> Result<Value, String> {
    if body.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_slice(body).map_err(|_| "请求内容不是有效的 JSON。".to_string())
}

fn app_version() -> String {
    std::env::var("BILIEXTRACT_VERSION")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

fn prepare_download_dir(raw: &str, create_missing: bool) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("请输入下载目录路径。".to_string());
    }
    if trimmed.len() > 4096 {
        return Err("下载目录路径过长。".to_string());
    }
    if trimmed.contains('\0') {
        return Err("下载目录路径包含非法字符。".to_string());
    }
    let path = PathBuf::from(trimmed);
    match std::fs::metadata(&path) {
        Ok(meta) => {
            if !meta.is_dir() {
                return Err("该路径不是文件夹。".to_string());
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && create_missing => {
            std::fs::create_dir_all(&path).map_err(|e| format!("无法创建下载目录：{e}"))?;
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err("下载目录不存在。".to_string());
        }
        Err(err) => return Err(format!("下载目录无法访问：{err}")),
    }

    // Verify real write permission before saving. fnOS uses Windows ACLs, so a
    // permission check based on mode bits alone would be misleading.
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let probe = path.join(format!(
        ".biliextract-write-test-{}-{stamp}",
        std::process::id()
    ));
    let probe_result = (|| -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .map_err(|e| format!("无法写入该目录：{e}"))?;
        file.write_all(b"ok")
            .map_err(|e| format!("无法写入该目录：{e}"))?;
        let _ = file.sync_all();
        Ok(())
    })();
    let _ = std::fs::remove_file(&probe);
    probe_result?;
    Ok(path)
}

fn add_suggestion(
    entries: &mut Vec<(String, PathBuf)>,
    seen: &mut HashSet<String>,
    label: &str,
    path: PathBuf,
) {
    if !path.is_dir() {
        return;
    }
    let key = path.to_string_lossy().to_string();
    if key.is_empty() || !seen.insert(key) {
        return;
    }
    entries.push((label.to_string(), path));
}

fn collect_download_dir_suggestions(default_dir: &Path, current_dir: &Path) -> Vec<Value> {
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    add_suggestion(&mut entries, &mut seen, "默认目录", default_dir.to_path_buf());
    if current_dir != default_dir {
        add_suggestion(&mut entries, &mut seen, "当前目录", current_dir.to_path_buf());
    }
    for (var, label) in [
        ("TRIM_DATA_ACCESSIBLE_PATHS", "已授权目录"),
        ("TRIM_DATA_SHARE_PATHS", "共享目录"),
    ] {
        if let Ok(value) = std::env::var(var) {
            for path in std::env::split_paths(&value) {
                add_suggestion(&mut entries, &mut seen, label, path);
            }
        }
    }
    entries
        .into_iter()
        .map(|(label, path)| json!({"label": label, "path": path.to_string_lossy()}))
        .collect()
}

fn parse_url_parts(url: &str) -> (String, HashMap<String, String>) {
    let mut query = HashMap::new();
    if let Ok(parsed) = url::Url::parse(&format!("http://localhost{url}")) {
        for (k, v) in parsed.query_pairs() {
            query.insert(k.to_string(), v.to_string());
        }
        (parsed.path().to_string(), query)
    } else {
        (url.to_string(), query)
    }
}

fn qr_svg(url: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(|e| format!("二维码生成失败：{e}"))?;
    let width = code.width();
    let colors = code.to_colors();
    let quiet = 4usize;
    let size = width + quiet * 2;
    let mut rects = String::new();
    for y in 0..width {
        for x in 0..width {
            if colors[y * width + x] == qrcode::Color::Dark {
                rects.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>",
                    x + quiet,
                    y + quiet
                ));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><g fill=\"#111827\">{rects}</g></svg>"
    ))
}

fn media_json(media: &models::ParsedMedia, page_index: usize, formats: &models::PlayFormats) -> Value {
    let options: Vec<Value> = formats
        .options
        .iter()
        .map(|o| {
            json!({
                "label": o.label,
                "height": o.height,
                "codec": o.codec,
                "bandwidth_kbps": o.bandwidth_kbps,
            })
        })
        .collect();
    let pages: Vec<Value> = media
        .pages
        .iter()
        .map(|p| {
            json!({
                "index": p.index,
                "title": p.title,
                "duration_secs": p.duration_secs,
            })
        })
        .collect();
    let page = media.pages.get(page_index);
    json!({
        "ok": true,
        "media": {
            "title": media.title,
            "uploader": media.uploader,
            "cover_url": media.cover_url,
            "duration_secs": media.duration_secs,
            "source_url": media.source_url,
            "pages": pages,
        },
        "page_index": page_index,
        "page_title": page.map(|p| p.title.clone()).unwrap_or_default(),
        "page_duration_secs": page.map(|p| p.duration_secs).unwrap_or(media.duration_secs),
        "qualities": options,
        "duration_secs": formats.duration_secs,
        "warning": formats.warning,
    })
}

fn handle_parse(state: &Arc<AppState>, payload: &Value) -> Result<Value, String> {
    let raw_url = payload
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "请先输入 B 站视频链接。".to_string())?;
    let cookies = state.cookie_snapshot();
    let api = ApiClient::new(&cookies)?;
    let media = api.resolve(raw_url)?;
    let requested = payload
        .get("page")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let page_index = requested.min(media.pages.len().saturating_sub(1));
    let page = media
        .pages
        .get(page_index)
        .ok_or_else(|| "该视频没有可用的分 P。".to_string())?;
    let formats = api.fetch_qualities(page)?;
    Ok(media_json(&media, page_index, &formats))
}

fn start_download(state: &Arc<AppState>, payload: &Value) -> Result<Value, String> {
    let raw_url = payload
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "请先输入 B 站视频链接。".to_string())?
        .to_string();
    let page_index = payload.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
    let quality_index = payload
        .get("quality_index")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    state.prune_tasks();
    let seq = state.next_task.fetch_add(1, Ordering::Relaxed) + 1;
    let task_id = format!("t{}-{}", now_unix(), seq);
    // Capture the destination when the task is created. Changing the download
    // directory later affects new tasks only.
    let download_dir = state.download_dir.lock().unwrap().clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let view = TaskView {
        id: task_id.clone(),
        title: "解析中…".to_string(),
        quality: "—".to_string(),
        stage: "正在解析视频信息".to_string(),
        percent: 0.0,
        speed_bps: 0.0,
        eta_secs: None,
        downloaded_bytes: 0,
        total_bytes: None,
        status: "parsing".to_string(),
        error: None,
        path: None,
        created_at: now_unix(),
    };
    state.tasks.lock().unwrap().insert(
        task_id.clone(),
        TaskEntry {
            view,
            cancel: Some(cancel.clone()),
        },
    );

    let state2 = state.clone();
    let id2 = task_id.clone();
    std::thread::spawn(move || {
        let update = |state: &Arc<AppState>, f: &dyn Fn(&mut TaskView)| {
            if let Some(entry) = state.tasks.lock().unwrap().get_mut(&id2) {
                f(&mut entry.view);
            }
        };
        let result = (|| -> Result<(), String> {
            let cookies = state2.cookie_snapshot();
            let api = ApiClient::new(&cookies)?;
            let media = api.resolve(&raw_url)?;
            let page_index = page_index.min(media.pages.len().saturating_sub(1));
            let page = media
                .pages
                .get(page_index)
                .ok_or_else(|| "该视频没有可用的分 P。".to_string())?;
            let formats = api.fetch_qualities(page)?;
            let option = formats
                .options
                .get(quality_index)
                .ok_or_else(|| "所选画质不存在，请重新解析后选择。".to_string())?;
            let quality_label = option.label.clone();
            let title = if media.pages.len() > 1 {
                format!("{} P{}", media.title, page.index)
            } else {
                media.title.clone()
            };
            update(&state2, &|v| {
                v.title = title.clone();
                v.quality = quality_label.clone();
                v.stage = "准备下载".to_string();
                v.status = "running".to_string();
            });
            let outcome = run_download(
                &media,
                page_index,
                &formats,
                quality_index,
                &download_dir,
                cancel.clone(),
                |progress: DownloadProgress| {
                    update(&state2, &|v| {
                        v.stage = progress.stage.clone();
                        v.percent = progress.percent;
                        v.speed_bps = progress.speed_bps;
                        v.eta_secs = progress.eta_secs;
                        v.downloaded_bytes = progress.downloaded_bytes;
                        v.total_bytes = progress.total_bytes;
                    });
                },
            )
            .map_err(|err| match err {
                DownloadError::Cancelled => "__CANCELLED__".to_string(),
                DownloadError::Failed(message) => message,
            })?;
            let item = HistoryItem {
                title: outcome.title.clone(),
                path: outcome.path.to_string_lossy().to_string(),
                quality: outcome.quality.clone(),
                size_bytes: outcome.size_bytes,
                timestamp: now_unix(),
            };
            {
                let mut history = state2.history.lock().unwrap();
                history.retain(|entry| entry.path != item.path);
                history.insert(0, item);
                history.truncate(30);
                let _ = server_storage::save_history(&history);
            }
            update(&state2, &|v| {
                v.title = outcome.title.clone();
                v.quality = outcome.quality.clone();
                v.stage = "下载完成".to_string();
                v.percent = 100.0;
                v.status = "done".to_string();
                v.error = None;
                v.path = Some(outcome.path.to_string_lossy().to_string());
            });
            Ok(())
        })();
        if let Err(message) = result {
            if message == "__CANCELLED__" {
                update(&state2, &|v| {
                    v.status = "cancelled".to_string();
                    v.stage = "已取消下载".to_string();
                    v.error = None;
                });
            } else {
                update(&state2, &|v| {
                    v.status = "failed".to_string();
                    v.stage = "下载失败".to_string();
                    v.error = Some(message.clone());
                });
            }
        }
    });
    Ok(json!({"ok": true, "task_id": task_id}))
}

fn handle_api(state: &Arc<AppState>, method: &Method, path: &str, query: &HashMap<String, String>, body: &[u8]) -> (u16, Value) {
    match (method, path) {
        (Method::Get, "/api/health") => (
            200,
            json!({"ok": true, "service": "biliextract-fnos", "version": app_version()}),
        ),
        (Method::Get, "/api/me") => {
            let user = state.user.lock().unwrap().clone();
            let current_dir = state.download_dir.lock().unwrap().clone();
            let default_dir = state.default_download_dir.clone();
            let suggestions = collect_download_dir_suggestions(&default_dir, &current_dir);
            (
                200,
                json!({
                    "ok": true,
                    "user": user,
                    "version": app_version(),
                    "download_dir": current_dir.to_string_lossy(),
                    "default_download_dir": default_dir.to_string_lossy(),
                    "custom_download_dir": current_dir != default_dir,
                    "suggested_dirs": suggestions,
                    "logged_in": !state.cookie_snapshot().is_empty(),
                }),
            )
        }
        (Method::Get, "/api/history") => {
            let items = state.history.lock().unwrap().clone();
            (200, json!({"ok": true, "items": items}))
        }
        (Method::Post, "/api/history/clear") => {
            let mut history = state.history.lock().unwrap();
            history.clear();
            let _ = server_storage::save_history(&history);
            (200, json!({"ok": true}))
        }
        (Method::Post, "/api/settings/download-dir") => {
            let payload = match parse_json_body(body) {
                Ok(v) => v,
                Err(err) => return (400, error_json(err)),
            };
            let default_dir = state.default_download_dir.clone();
            let mut current_guard = state.download_dir.lock().unwrap();
            let reset = payload.get("reset").and_then(Value::as_bool).unwrap_or(false);
            let candidate: Result<PathBuf, (u16, String)> = if reset {
                server_storage::save_settings(&server_storage::ServerSettings::default())
                    .map(|_| default_dir.clone())
                    .map_err(|err| (500u16, format!("保存设置失败：{err}")))
            } else {
                let raw = payload
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if raw.is_empty() {
                    Err((400u16, "请输入下载目录路径。".to_string()))
                } else {
                    let candidate = PathBuf::from(raw);
                    if !candidate.is_absolute() {
                        Err((
                            400u16,
                            "请输入 NAS 上的绝对路径，例如 /vol1/1000/BiliExtract。".to_string(),
                        ))
                    } else {
                        match prepare_download_dir(raw, true) {
                            Ok(path) => {
                                let settings = server_storage::ServerSettings {
                                    download_dir: Some(path.to_string_lossy().to_string()),
                                };
                                match server_storage::save_settings(&settings) {
                                    Ok(()) => Ok(path),
                                    Err(err) => Err((500u16, format!("保存设置失败：{err}"))),
                                }
                            }
                            Err(err) => Err((400u16, err)),
                        }
                    }
                }
            };

            match candidate {
                Ok(new_dir) => {
                    *current_guard = new_dir.clone();
                    let custom = new_dir != default_dir;
                    let suggestions = collect_download_dir_suggestions(&default_dir, &new_dir);
                    (
                        200,
                        json!({
                            "ok": true,
                            "download_dir": new_dir.to_string_lossy(),
                            "default_download_dir": default_dir.to_string_lossy(),
                            "custom_download_dir": custom,
                            "suggested_dirs": suggestions,
                            "message": "下载目录已更新；仅对之后创建的任务生效。"
                        }),
                    )
                }
                Err((status, message)) => (status, error_json(message)),
            }
        }
        (Method::Post, "/api/auth/qr/start") => {
            let mut session = match QrSession::new() {
                Ok(s) => s,
                Err(err) => return (500, error_json(err)),
            };
            let data = match session.refresh_qr() {
                Ok(d) => d,
                Err(err) => return (500, error_json(err)),
            };
            let svg = match qr_svg(&data.url) {
                Ok(s) => s,
                Err(err) => return (500, error_json(err)),
            };
            *state.qr.lock().unwrap() = Some(QrLoginState {
                session,
                key: data.key,
            });
            (200, json!({"ok": true, "qr_svg": svg}))
        }
        (Method::Post, "/api/auth/qr/poll") => {
            let mut guard = state.qr.lock().unwrap();
            let Some(qr) = guard.as_mut() else {
                return (400, error_json("请先获取登录二维码。"));
            };
            match qr.session.poll(&qr.key) {
                QrPoll::Waiting => (200, json!({"ok": true, "state": "waiting", "message": "请使用哔哩哔哩手机 App 扫码登录"})),
                QrPoll::Scanned => (200, json!({"ok": true, "state": "scanned", "message": "已扫码，请在手机上确认登录"})),
                QrPoll::Expired => (200, json!({"ok": true, "state": "expired", "message": "二维码已过期，请刷新"})),
                QrPoll::Error(message) => (200, json!({"ok": true, "state": "error", "message": message})),
                QrPoll::Success { cookies, user } => {
                    if let Err(err) = server_storage::save_session(&cookies, Some(&user)) {
                        eprintln!("无法保存登录态：{err}");
                    }
                    *state.cookies.lock().unwrap() = cookies;
                    *state.user.lock().unwrap() = Some(user.clone());
                    *guard = None;
                    (200, json!({"ok": true, "state": "success", "message": "登录成功", "user": user}))
                }
            }
        }
        (Method::Post, "/api/auth/logout") => {
            server_storage::clear_session();
            state.cookies.lock().unwrap().clear();
            *state.user.lock().unwrap() = None;
            *state.qr.lock().unwrap() = None;
            (200, json!({"ok": true}))
        }
        (Method::Post, "/api/auth/import") => {
            let payload = match parse_json_body(body) {
                Ok(v) => v,
                Err(err) => return (400, error_json(err)),
            };
            let text = match payload.get("cookies_text").and_then(Value::as_str) {
                Some(t) if !t.trim().is_empty() => t.to_string(),
                _ => return (400, error_json("请先选择 cookies.txt 文件。")),
            };
            if text.len() > 2 * 1024 * 1024 {
                return (413, error_json("Cookie 文件过大。"));
            }
            let tmp = std::env::temp_dir().join(format!(
                "biliextract-cookies-{}-{}.txt",
                std::process::id(),
                now_unix()
            ));
            if let Err(err) = std::fs::write(&tmp, text.as_bytes()) {
                return (500, error_json(format!("写入临时文件失败：{err}")));
            }
            let parsed = api::parse_cookies_file(&tmp);
            let _ = std::fs::remove_file(&tmp);
            let cookies = match parsed {
                Ok(c) => c,
                Err(err) => return (400, error_json(err)),
            };
            let user = match validate_cookies(&cookies) {
                Ok(u) => u,
                Err(err) => return (400, error_json(err)),
            };
            if let Err(err) = server_storage::save_session(&cookies, Some(&user)) {
                return (500, error_json(err));
            }
            *state.cookies.lock().unwrap() = cookies;
            *state.user.lock().unwrap() = Some(user.clone());
            (200, json!({"ok": true, "user": user}))
        }
        (Method::Post, "/api/parse") => {
            let payload = match parse_json_body(body) {
                Ok(v) => v,
                Err(err) => return (400, error_json(err)),
            };
            match handle_parse(state, &payload) {
                Ok(value) => (200, value),
                Err(err) => (400, error_json(err)),
            }
        }
        (Method::Post, "/api/download") => {
            let payload = match parse_json_body(body) {
                Ok(v) => v,
                Err(err) => return (400, error_json(err)),
            };
            match start_download(state, &payload) {
                Ok(value) => (200, value),
                Err(err) => (400, error_json(err)),
            }
        }
        (Method::Post, "/api/cancel") => {
            let payload = match parse_json_body(body) {
                Ok(v) => v,
                Err(err) => return (400, error_json(err)),
            };
            let Some(id) = payload.get("id").and_then(Value::as_str) else {
                return (400, error_json("缺少任务 ID。"));
            };
            let mut tasks = state.tasks.lock().unwrap();
            if let Some(entry) = tasks.get_mut(id) {
                if let Some(flag) = &entry.cancel {
                    flag.store(true, Ordering::Relaxed);
                    entry.view.stage = "正在取消…".to_string();
                }
                (200, json!({"ok": true}))
            } else {
                (404, error_json("任务不存在。"))
            }
        }
        (Method::Get, "/api/progress") => {
            let Some(id) = query.get("id") else {
                return (400, error_json("缺少任务 ID。"));
            };
            let tasks = state.tasks.lock().unwrap();
            match tasks.get(id) {
                Some(entry) => (200, json!({"ok": true, "task": entry.view.to_json()})),
                None => (404, error_json("任务不存在或已过期。")),
            }
        }
        _ => (404, error_json("接口不存在。")),
    }
}

fn handle_request(state: Arc<AppState>, mut request: Request) {
    let method = request.method().clone();
    let raw_url = request.url().to_string();
    let (path, query) = parse_url_parts(&raw_url);

    if method == Method::Get && (path == "/" || path == "/index.html") {
        respond_html(request, INDEX_HTML);
        return;
    }
    if method == Method::Get && path == "/icon.png" {
        let response = Response::from_data(ICON_PNG.to_vec())
            .with_header(Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]).unwrap())
            .with_header(Header::from_bytes(&b"Cache-Control"[..], &b"public, max-age=3600"[..]).unwrap());
        let _ = request.respond(response);
        return;
    }
    if method == Method::Get && path == "/favicon.ico" {
        let _ = request.respond(Response::empty(StatusCode(204)));
        return;
    }

    let mut body = Vec::new();
    if method == Method::Post {
        let mut limited = request.as_reader().take(2 * 1024 * 1024 + 1);
        if limited.read_to_end(&mut body).is_err() {
            respond_json(request, 400, error_json("读取请求内容失败。"));
            return;
        }
        if body.len() > 2 * 1024 * 1024 {
            respond_json(request, 413, error_json("请求内容过大。"));
            return;
        }
    }
    if path.starts_with("/api/") {
        let (status, value) = handle_api(&state, &method, &path, &query, &body);
        respond_json(request, status, value);
    } else {
        respond_json(request, 404, error_json("页面不存在。"));
    }
}

fn main() {
    let data_dir = match ensure_app_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    let configured_default = std::env::var("BILIEXTRACT_DOWNLOAD_DIR")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| data_dir.join("downloads").to_string_lossy().to_string());
    let default_download_dir = match prepare_download_dir(&configured_default, true) {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("无法准备下载目录 {configured_default}：{err}");
            std::process::exit(1);
        }
    };
    let settings = server_storage::load_settings();
    let mut download_dir = default_download_dir.clone();
    if let Some(saved) = settings
        .download_dir
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        match prepare_download_dir(saved, false) {
            Ok(dir) => download_dir = dir,
            Err(err) => eprintln!("已保存的下载目录不可用，回退到默认目录：{saved}（{err}）"),
        }
    }
    let host = std::env::var("BILIEXTRACT_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("BILIEXTRACT_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(8080);
    let address = format!("{host}:{port}");
    let server = match Server::http(&address) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("无法监听 {address}：{err}");
            std::process::exit(1);
        }
    };
    let session = server_storage::load_session();
    let state = Arc::new(AppState {
        download_dir: Mutex::new(download_dir.clone()),
        default_download_dir: default_download_dir.clone(),
        cookies: Mutex::new(session.cookies),
        user: Mutex::new(session.user),
        history: Mutex::new(server_storage::load_history()),
        tasks: Mutex::new(HashMap::new()),
        next_task: AtomicU64::new(0),
        qr: Mutex::new(None),
    });
    println!(
        "BiliExtract fnOS server v{} listening on http://{address} (data: {}, downloads: {})",
        app_version(),
        data_dir.display(),
        download_dir.display()
    );
    for request in server.incoming_requests() {
        let state = state.clone();
        std::thread::spawn(move || {
            handle_request(state, request);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::prepare_download_dir;

    #[test]
    fn prepare_download_dir_creates_checks_and_cleans_probe() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!(
            "biliextract-download-dir-test-{}-{stamp}",
            std::process::id()
        ));
        let target = base.join("nested");
        let target_str = target.to_string_lossy().to_string();
        let prepared = prepare_download_dir(&target_str, true).expect("create missing directory");
        assert!(prepared.is_dir());
        let leftovers = std::fs::read_dir(&prepared)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".biliextract-write-test-")
            })
            .count();
        assert_eq!(leftovers, 0);

        let file = base.join("not-a-folder.txt");
        std::fs::write(&file, b"x").unwrap();
        let file_str = file.to_string_lossy().to_string();
        let err = prepare_download_dir(&file_str, true).unwrap_err();
        assert!(err.contains("不是文件夹"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
