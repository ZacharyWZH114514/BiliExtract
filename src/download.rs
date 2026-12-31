use crate::api::{DEFAULT_REFERER, UA};
use crate::models::{ParsedMedia, PlayFormats};
use crate::util::{ensure_app_dir, human_size, media_file_base};
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, ACCEPT_ENCODING, CONTENT_RANGE, RANGE, REFERER};
use reqwest::StatusCode;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CHUNK_SIZE: u64 = 4 * 1024 * 1024;
const READ_BUFFER_SIZE: usize = 256 * 1024;

#[derive(Clone, Debug, Default)]
pub struct DownloadProgress {
    /// Overall progress, 0..=100.
    pub percent: f32,
    pub stage: String,
    /// Progress of the current stream, if known.
    pub stream_percent: Option<f32>,
    pub speed_bps: f64,
    pub eta_secs: Option<f64>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct DownloadOutcome {
    pub path: PathBuf,
    pub title: String,
    pub quality: String,
    pub size_bytes: u64,
    pub url: String,
}

#[derive(Debug)]
pub enum DownloadError {
    Cancelled,
    Failed(String),
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(base: &Path) -> Result<Self, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = base.join(format!(
            ".biliextract-tmp-{}-{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).map_err(|e| format!("创建临时目录失败：{e}"))?;
        Ok(Self { path })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn unique_output_path(out_dir: &Path, base: &str, ext: &str) -> PathBuf {
    for n in 1..10_000u32 {
        let name = if n == 1 {
            format!("{base}.{ext}")
        } else {
            format!("{base} ({n}).{ext}")
        };
        let path = out_dir.join(name);
        if !path.exists() {
            return path;
        }
    }
    out_dir.join(format!("{base} (new).{ext}"))
}

fn cleanup_stale_temp_dirs(out_dir: &Path) {
    let Ok(entries) = fs::read_dir(out_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(".biliextract-tmp-") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_dir() {
            continue;
        }
        let is_stale = meta
            .modified()
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .map(|age| age > Duration::from_secs(60 * 60))
            .unwrap_or(false);
        if is_stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn parse_total_from_content_range(value: &str) -> Option<u64> {
    value.rsplit('/').next()?.trim().parse::<u64>().ok()
}

fn parse_content_range_start(value: &str) -> Option<u64> {
    let rest = value.trim().strip_prefix("bytes ")?;
    let start = rest.split('-').next()?;
    start.trim().parse::<u64>().ok()
}

fn make_download_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .user_agent(UA)
        .build()
        .map_err(|e| format!("初始化下载客户端失败：{e}"))
}

fn emit_progress<F: Fn(DownloadProgress)>(
    on_progress: &F,
    stage: &str,
    weight_start: f32,
    weight_span: f32,
    downloaded: u64,
    total: Option<u64>,
    started: Instant,
    force: bool,
    last_emit: &mut Instant,
) {
    if !force && last_emit.elapsed() < Duration::from_millis(140) {
        return;
    }
    *last_emit = Instant::now();
    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let speed = downloaded as f64 / elapsed;
    let stream_frac = total
        .filter(|t| *t > 0)
        .map(|t| (downloaded.min(t) as f64 / t as f64).clamp(0.0, 1.0) as f32);
    let percent = (weight_start + weight_span * stream_frac.unwrap_or(0.0)).clamp(0.0, 100.0);
    let eta = total.and_then(|t| {
        if speed > 1.0 && t > downloaded {
            Some((t - downloaded) as f64 / speed)
        } else {
            None
        }
    });
    on_progress(DownloadProgress {
        percent,
        stage: stage.to_string(),
        stream_percent: stream_frac.map(|f| f * 100.0),
        speed_bps: speed,
        eta_secs: eta,
        downloaded_bytes: downloaded,
        total_bytes: total,
    });
}

#[allow(clippy::too_many_arguments)]
fn download_single<F: Fn(DownloadProgress)>(
    client: &Client,
    url: &str,
    dest: &Path,
    stage: &str,
    weight_start: f32,
    weight_span: f32,
    cancel: &Arc<AtomicBool>,
    on_progress: &F,
) -> Result<u64, DownloadError> {
    let started = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut file = File::create(dest)
        .map_err(|e| DownloadError::Failed(format!("创建临时文件失败：{e}")))?;
    let mut buffer = vec![0u8; READ_BUFFER_SIZE];
    let mut downloaded: u64 = 0;
    let mut total: Option<u64> = None;
    emit_progress(
        on_progress,
        stage,
        weight_start,
        weight_span,
        0,
        None,
        started,
        true,
        &mut last_emit,
    );

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        let range_end = downloaded.saturating_add(CHUNK_SIZE).saturating_sub(1);
        let response = client
            .get(url)
            .header(REFERER, DEFAULT_REFERER)
            .header(ACCEPT, "*/*")
            .header(ACCEPT_ENCODING, "identity")
            .header(RANGE, format!("bytes={downloaded}-{range_end}"))
            .send()
            .map_err(|e| DownloadError::Failed(format!("网络请求失败：{e}")))?;
        let status = response.status();

        if status == StatusCode::PARTIAL_CONTENT {
            if total.is_none() {
                if let Some(content_range) = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                {
                    total = parse_total_from_content_range(content_range);
                }
            }
            let mut response = response;
            let mut chunk_read: u64 = 0;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(DownloadError::Cancelled);
                }
                let n = response
                    .read(&mut buffer)
                    .map_err(|e| DownloadError::Failed(format!("读取下载数据失败：{e}")))?;
                if n == 0 {
                    break;
                }
                file.write_all(&buffer[..n])
                    .map_err(|e| DownloadError::Failed(format!("写入临时文件失败：{e}")))?;
                downloaded += n as u64;
                chunk_read += n as u64;
                emit_progress(
                    on_progress,
                    stage,
                    weight_start,
                    weight_span,
                    downloaded,
                    total,
                    started,
                    false,
                    &mut last_emit,
                );
            }
            if chunk_read == 0 {
                break;
            }
            if let Some(t) = total {
                if downloaded >= t {
                    break;
                }
            }
        } else if status == StatusCode::OK {
            // The CDN ignored Range and is sending the complete file.
            if downloaded > 0 {
                file = File::create(dest)
                    .map_err(|e| DownloadError::Failed(format!("重建临时文件失败：{e}")))?;
                downloaded = 0;
            }
            total = response.content_length().or(total);
            let mut response = response;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(DownloadError::Cancelled);
                }
                let n = response
                    .read(&mut buffer)
                    .map_err(|e| DownloadError::Failed(format!("读取下载数据失败：{e}")))?;
                if n == 0 {
                    break;
                }
                file.write_all(&buffer[..n])
                    .map_err(|e| DownloadError::Failed(format!("写入临时文件失败：{e}")))?;
                downloaded += n as u64;
                emit_progress(
                    on_progress,
                    stage,
                    weight_start,
                    weight_span,
                    downloaded,
                    total,
                    started,
                    false,
                    &mut last_emit,
                );
            }
            break;
        } else if status == StatusCode::RANGE_NOT_SATISFIABLE {
            // Some CDNs return 416 once the last byte was already received.
            if downloaded > 0 {
                break;
            }
            return Err(DownloadError::Failed(format!("CDN 返回 HTTP {}", status.as_u16())));
        } else {
            return Err(DownloadError::Failed(format!(
                "CDN 返回 HTTP {}。",
                status.as_u16()
            )));
        }
    }

    file.flush()
        .map_err(|e| DownloadError::Failed(format!("写入临时文件失败：{e}")))?;
    drop(file);
    if downloaded == 0 {
        return Err(DownloadError::Failed("下载结果为空。".to_string()));
    }
    // If we know the expected size, make sure the result is complete.
    if let Some(t) = total {
        if downloaded < t {
            return Err(DownloadError::Failed(format!(
                "下载不完整（{} / {}）。",
                human_size(downloaded),
                human_size(t)
            )));
        }
    }
    let mut final_emit = Instant::now() - Duration::from_secs(1);
    emit_progress(
        on_progress,
        stage,
        weight_start,
        weight_span,
        downloaded,
        total.or(Some(downloaded)),
        started,
        true,
        &mut final_emit,
    );
    Ok(downloaded)
}

#[allow(clippy::too_many_arguments)]
fn download_stream<F: Fn(DownloadProgress)>(
    client: &Client,
    urls: &[String],
    dest: &Path,
    stage: &str,
    weight_start: f32,
    weight_span: f32,
    cancel: &Arc<AtomicBool>,
    on_progress: &F,
) -> Result<u64, DownloadError> {
    let mut last_error = String::new();
    for (idx, url) in urls.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        match download_single(
            client,
            url,
            dest,
            stage,
            weight_start,
            weight_span,
            cancel,
            on_progress,
        ) {
            Ok(size) => return Ok(size),
            Err(DownloadError::Cancelled) => return Err(DownloadError::Cancelled),
            Err(DownloadError::Failed(message)) => {
                let _ = fs::remove_file(dest);
                last_error = if idx == 0 {
                    message
                } else {
                    format!("{last_error}；备用线路：{message}")
                };
            }
        }
    }
    Err(DownloadError::Failed(if last_error.is_empty() {
        "下载失败，没有可用线路。".to_string()
    } else {
        format!("下载失败：{last_error}")
    }))
}

fn run_ffmpeg_merge(video: &Path, audio: Option<&Path>, output: &Path) -> Result<(), String> {
    let ffmpeg = crate::ffmpeg::ffmpeg_path()?;
    let mut cmd = Command::new(ffmpeg);
    cmd.arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(video);
    if let Some(audio) = audio {
        cmd.arg("-i").arg(audio);
        cmd.arg("-map").arg("0:v:0").arg("-map").arg("1:a:0");
    } else {
        cmd.arg("-map").arg("0:v:0");
    }
    cmd.arg("-c")
        .arg("copy")
        .arg("-movflags")
        .arg("+faststart")
        .arg("-f")
        .arg("mp4")
        .arg(output);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output_result = cmd
        .output()
        .map_err(|e| format!("启动 FFmpeg 失败：{e}"))?;
    if !output_result.status.success() {
        let stderr = String::from_utf8_lossy(&output_result.stderr);
        let snippet: String = stderr.trim().chars().take(500).collect();
        return Err(format!("FFmpeg 合并音视频失败：{snippet}"));
    }
    match fs::metadata(output) {
        Ok(meta) if meta.len() > 0 => Ok(()),
        _ => Err("FFmpeg 没有生成有效的输出文件。".to_string()),
    }
}

/// Download the selected quality and merge it into an MP4 file.
/// Blocking: intended to run on a worker thread.
#[allow(clippy::too_many_arguments)]
pub fn run_download<F: Fn(DownloadProgress)>(
    media: &ParsedMedia,
    page_idx: usize,
    formats: &PlayFormats,
    quality_idx: usize,
    out_dir: &Path,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<DownloadOutcome, DownloadError> {
    let page = media
        .pages
        .get(page_idx)
        .ok_or_else(|| DownloadError::Failed("分 P 不存在。".to_string()))?;
    let option = formats
        .options
        .get(quality_idx)
        .ok_or_else(|| DownloadError::Failed("画质选项不存在。".to_string()))?;
    let video = formats
        .videos
        .get(option.video_idx)
        .ok_or_else(|| DownloadError::Failed("视频流不存在。".to_string()))?;
    let audio = option
        .audio_idx
        .and_then(|idx| formats.audios.get(idx));

    fs::create_dir_all(out_dir).map_err(|e| DownloadError::Failed(format!("创建保存目录失败：{e}")))?;
    let _ = ensure_app_dir();
    cleanup_stale_temp_dirs(out_dir);
    let base = media_file_base(media, page);
    let final_path = unique_output_path(out_dir, &base, "mp4");
    let temp_dir = TempDir::new(out_dir).map_err(DownloadError::Failed)?;
    let video_path = temp_dir.path.join("video.m4s");
    let audio_path = temp_dir.path.join("audio.m4s");
    let merge_path = temp_dir.path.join("merged.mp4");

    let client = make_download_client().map_err(DownloadError::Failed)?;
    let has_audio = audio.is_some();
    let video_span = if has_audio { 88.0 } else { 97.0 };

    on_progress(DownloadProgress {
        percent: 0.0,
        stage: "准备下载".to_string(),
        stream_percent: Some(0.0),
        speed_bps: 0.0,
        eta_secs: None,
        downloaded_bytes: 0,
        total_bytes: None,
    });
    download_stream(
        &client,
        &video.urls,
        &video_path,
        "下载视频流",
        0.0,
        video_span,
        &cancel,
        &on_progress,
    )?;

    if let Some(audio) = audio {
        download_stream(
            &client,
            &audio.urls,
            &audio_path,
            "下载音频流",
            video_span,
            10.0,
            &cancel,
            &on_progress,
        )?;
    }

    if cancel.load(Ordering::Relaxed) {
        return Err(DownloadError::Cancelled);
    }

    on_progress(DownloadProgress {
        percent: 98.6,
        stage: "正在合并为 MP4".to_string(),
        stream_percent: None,
        speed_bps: 0.0,
        eta_secs: None,
        downloaded_bytes: 0,
        total_bytes: None,
    });

    run_ffmpeg_merge(
        &video_path,
        if has_audio { Some(audio_path.as_path()) } else { None },
        &merge_path,
    )
    .map_err(DownloadError::Failed)?;

    if cancel.load(Ordering::Relaxed) {
        return Err(DownloadError::Cancelled);
    }

    let mut dest = final_path;
    if dest.exists() {
        dest = unique_output_path(out_dir, &base, "mp4");
    }
    fs::rename(&merge_path, &dest)
        .map_err(|e| DownloadError::Failed(format!("保存最终 MP4 失败：{e}")))?;
    let size = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    on_progress(DownloadProgress {
        percent: 100.0,
        stage: "下载完成".to_string(),
        stream_percent: Some(100.0),
        speed_bps: 0.0,
        eta_secs: Some(0.0),
        downloaded_bytes: size,
        total_bytes: Some(size),
    });
    Ok(DownloadOutcome {
        path: dest,
        title: if media.pages.len() > 1 {
            format!("{} P{}", media.title, page.index)
        } else {
            media.title.clone()
        },
        quality: option.label.clone(),
        size_bytes: size,
        url: media.source_url.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range_parsing() {
        assert_eq!(parse_total_from_content_range("bytes 0-8388607/92919854"), Some(92919854));
        assert_eq!(parse_content_range_start("bytes 8388608-16777215/92919854"), Some(8388608));
        assert_eq!(parse_total_from_content_range("bytes 0-10/*"), None);
    }
}
