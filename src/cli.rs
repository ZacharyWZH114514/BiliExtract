use crate::api::ApiClient;
use crate::download::{run_download, DownloadError};
use crate::storage;
use crate::util::human_size;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Optional headless modes used for automated smoke tests and scripting:
///   BiliExtract.exe --cli-info <url> <result.json>
///   BiliExtract.exe --cli-download <url> <out_dir> <result.json> [quality_index]
///   BiliExtract.exe --cli-notify <title> <body>   (shows a test tray notification)
pub fn run_cli(args: &[String]) -> i32 {
    let mode = args.first().map(String::as_str).unwrap_or("");
    if mode == "--cli-notify" {
        let title = args
            .get(1)
            .map(String::as_str)
            .unwrap_or("BiliExtract · 下载完成");
        let body = args
            .get(2)
            .map(String::as_str)
            .unwrap_or("测试通知");
        crate::notify::notify_download_complete(title, body);
        std::thread::sleep(std::time::Duration::from_secs(10));
        return 0;
    }
    let mut out_path: Option<PathBuf> = None;
    let payload: Value = match mode {
        "--cli-info" => {
            let url = args.get(1).cloned().unwrap_or_default();
            out_path = args.get(2).map(PathBuf::from);
            cli_info(&url)
        }
        "--cli-download" => {
            let url = args.get(1).cloned().unwrap_or_default();
            let out_dir = PathBuf::from(args.get(2).cloned().unwrap_or_default());
            out_path = args.get(3).map(PathBuf::from);
            let quality = args
                .get(4)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            cli_download(&url, &out_dir, quality)
        }
        _ => json!({"ok": false, "error": "未知的 CLI 模式".to_string()}),
    };
    if let Some(path) = out_path {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(
            &path,
            serde_json::to_vec_pretty(&payload).unwrap_or_default(),
        );
    }
    if payload.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        0
    } else {
        1
    }
}

fn cli_info(url: &str) -> Value {
    let result = (|| -> Result<Value, String> {
        let cookies = storage::load_session()
            .map(|s| s.cookies)
            .unwrap_or_default();
        let api = ApiClient::new(&cookies)?;
        let media = api.resolve(url)?;
        let page = media
            .pages
            .first()
            .ok_or_else(|| "该视频没有可用的分 P。".to_string())?;
        let formats = api.fetch_qualities(page)?;
        Ok(json!({
            "ok": true,
            "url": url,
            "title": media.title,
            "uploader": media.uploader,
            "duration_secs": media.duration_secs,
            "pages": media.pages.len(),
            "page_titles": media.pages.iter().map(|p| p.title.clone()).collect::<Vec<_>>(),
            "logged_in": !cookies.is_empty(),
            "qualities": formats.options.iter().map(|o| o.label.clone()).collect::<Vec<_>>(),
            "warning": formats.warning,
        }))
    })();
    result.unwrap_or_else(|err| json!({"ok": false, "error": err}))
}

fn cli_download(url: &str, out_dir: &PathBuf, quality_idx: usize) -> Value {
    let result = (|| -> Result<Value, String> {
        std::fs::create_dir_all(out_dir)
            .map_err(|e| format!("创建输出目录失败：{e}"))?;
        let cookies = storage::load_session()
            .map(|s| s.cookies)
            .unwrap_or_default();
        let api = ApiClient::new(&cookies)?;
        let media = api.resolve(url)?;
        let page = media
            .pages
            .first()
            .ok_or_else(|| "该视频没有可用的分 P。".to_string())?;
        let formats = api.fetch_qualities(page)?;
        if formats.options.is_empty() {
            return Err("没有可用的画质选项。".to_string());
        }
        if quality_idx >= formats.options.len() {
            return Err(format!(
                "画质序号 {quality_idx} 超出范围（共 {} 项）。",
                formats.options.len()
            ));
        }
        // Extract/verify the bundled muxer before starting a potentially large download.
        let _ = crate::ffmpeg::ffmpeg_path()?;
        let quality_label = formats.options[quality_idx].label.clone();
        let log_path = out_dir.join("cli-progress.txt");
        let cancel = Arc::new(AtomicBool::new(false));
        let outcome = run_download(
            &media,
            0,
            &formats,
            quality_idx,
            out_dir,
            cancel,
            |progress| {
                let line = format!(
                    "{:.1}\t{}\t{}\t{}\n",
                    progress.percent,
                    progress.stage,
                    progress.downloaded_bytes,
                    progress
                        .total_bytes
                        .map(human_size)
                        .unwrap_or_else(|| "-".to_string())
                );
                let _ = std::fs::write(&log_path, line);
            },
        )
        .map_err(|err| match err {
            DownloadError::Cancelled => "下载已取消。".to_string(),
            DownloadError::Failed(message) => message,
        })?;
        Ok(json!({
            "ok": true,
            "url": url,
            "title": outcome.title,
            "uploader": media.uploader,
            "pages": media.pages.len(),
            "quality_index": quality_idx,
            "quality": quality_label,
            "path": outcome.path.to_string_lossy(),
            "size_bytes": outcome.size_bytes,
        }))
    })();
    result.unwrap_or_else(|err| json!({"ok": false, "error": err}))
}
