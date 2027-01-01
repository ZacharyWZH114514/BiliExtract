use regex::Regex;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn app_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("BILIEXTRACT_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    // Portable mode: if a `portable.flag` file sits next to the executable,
    // keep settings, history, encrypted session and FFmpeg beside the app
    // instead of under %LOCALAPPDATA%.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.flag").is_file() {
                return dir.join("BiliExtractData");
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("BiliExtract");
        }
    }
    dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BiliExtract")
}

pub fn ensure_app_dir() -> Result<PathBuf, String> {
    let dir = app_data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建应用数据目录：{e}"))?;
    Ok(dir)
}

pub fn default_output_dir() -> PathBuf {
    dirs::video_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BiliExtract")
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_duration(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "00:00".to_string();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_eta(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "--:--".to_string();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_timestamp(unix_ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(unix_ts, 0)
        .single()
        .map(|dt| dt.format("%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "--".to_string())
}

/// Normalize user input into an https Bilibili URL.
/// Accepts full URLs, share text containing a URL, bare BV ids,
/// av/ep/ss ids, and URLs without the scheme.
pub fn normalize_input(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("请先输入 B 站视频链接、BV 号或 b23.tv 短链。".to_string());
    }

    static URL_RE: OnceLock<Regex> = OnceLock::new();
    // Bilibili URLs are ASCII. Stop at whitespace/non-ASCII text so that
    // Chinese share text appended directly after a URL is not swallowed.
    let url_re = URL_RE.get_or_init(|| Regex::new(r#"https?://[\x21-\x7e]+"#).unwrap());

    let candidate = if let Some(m) = url_re.find(raw) {
        m.as_str().to_string()
    } else if let Some(token) = raw.split_whitespace().find(|t| {
        let lower = t.to_ascii_lowercase();
        lower.contains("bilibili.com/") || lower.contains("b23.tv/")
    }) {
        format!("https://{token}")
    } else {
        static BV_RE: OnceLock<Regex> = OnceLock::new();
        let bv_re = BV_RE.get_or_init(|| Regex::new(r"BV[0-9A-Za-z]{10}").unwrap());
        if let Some(m) = bv_re.find(raw) {
            format!("https://www.bilibili.com/video/{}", m.as_str())
        } else {
            static AV_RE: OnceLock<Regex> = OnceLock::new();
            let av_re = AV_RE
                .get_or_init(|| Regex::new(r"(?i)(?:^|[^0-9A-Za-z])(av|ep|ss)(\d+)").unwrap());
            if let Some(caps) = av_re.captures(raw) {
                let kind = caps.get(1).map(|m| m.as_str().to_ascii_lowercase()).unwrap_or_default();
                let id = caps.get(2).map(|m| m.as_str()).unwrap_or_default();
                match kind.as_str() {
                    "av" => format!("https://www.bilibili.com/video/av{id}"),
                    "ep" | "ss" => format!("https://www.bilibili.com/bangumi/play/{kind}{id}"),
                    _ => String::new(),
                }
            } else {
                return Err(
                    "无法识别链接。请粘贴 B 站视频链接、BV 号、ep/ss 链接或 b23.tv 短链。"
                        .to_string(),
                );
            }
        }
    };

    let mut candidate = candidate;
    while candidate.ends_with(|c: char| {
        matches!(
            c,
            ',' | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | ')'
                | ']'
                | '}'
                | '>'
                | '\''
                | '"'
                | '，'
                | '。'
                | '；'
                | '！'
                | '？'
                | '）'
                | '】'
                | '》'
                | '、'
        )
    }) {
        candidate.pop();
    }
    let candidate = candidate.trim_start_matches(['<', '>', '"', '\'']);
    let parsed = url::Url::parse(candidate).map_err(|_| "链接格式不正确。".to_string())?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = ["bilibili.com", "b23.tv"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));
    if !allowed {
        return Err("目前仅支持 B 站链接（bilibili.com / b23.tv）。".to_string());
    }
    Ok(parsed.to_string())
}

pub fn sanitize_filename(name: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut last_space = false;
    for ch in name.chars() {
        let is_bad = ch.is_control()
            || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
        let ch = if is_bad { ' ' } else { ch };
        if ch.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    let mut cleaned = out
        .trim()
        .trim_end_matches(|c: char| c == '.' || c == ' ')
        .to_string();
    if cleaned.is_empty() {
        cleaned = "video".to_string();
    }
    let stem = cleaned
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        cleaned = format!("_{cleaned}");
    }
    if cleaned.chars().count() > max_chars {
        cleaned = cleaned
            .chars()
            .take(max_chars)
            .collect::<String>()
            .trim_end_matches(|c: char| c == '.' || c == ' ')
            .to_string();
    }
    if cleaned.is_empty() {
        "video".to_string()
    } else {
        cleaned
    }
}

pub fn media_file_base(media: &crate::models::ParsedMedia, page: &crate::models::PageItem) -> String {
    let title = if media.pages.len() > 1 {
        let part = page.title.trim();
        if part.is_empty() {
            format!("{} P{}", media.title, page.index)
        } else {
            format!("{} P{} {}", media.title, page.index, part)
        }
    } else {
        media.title.clone()
    };
    let raw = format!("{} [{}]", title.trim(), page.id_label());
    sanitize_filename(&raw, 96)
}

#[cfg(windows)]
fn explorer_exe() -> PathBuf {
    std::env::var("WINDIR")
        .map(|windir| PathBuf::from(windir).join("explorer.exe"))
        .unwrap_or_else(|_| PathBuf::from("explorer.exe"))
}

#[cfg(windows)]
pub fn open_path(path: &Path) {
    let _ = Command::new(explorer_exe()).arg(path).spawn();
}

#[cfg(not(windows))]
pub fn open_path(_path: &Path) {}

/// Build the raw Explorer command line argument used to reveal and select a file.
/// Explorer expects `/select,"<path>"`; letting Rust quote the whole argument
/// produces `"/select,<path>"`, which Explorer fails to recognize when the path
/// contains spaces, and then opens the last-used folder instead.
pub fn reveal_raw_arg(path: &Path) -> String {
    format!("/select,\"{}\"", path.display())
}

pub fn reveal_path(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new(explorer_exe())
            .raw_arg(reveal_raw_arg(path))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

#[cfg(windows)]
pub fn open_url(url: &str) {
    let _ = Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
}

#[cfg(not(windows))]
pub fn open_url(_url: &str) {}

/// Read Unicode text from the Windows clipboard. Returns None if unavailable.
#[cfg(windows)]
pub fn read_clipboard_text() -> Option<String> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    }
    const CF_UNICODETEXT: u32 = 13;
    // SAFETY: the clipboard is opened and closed within this block, and the
    // returned pointer is only read while the clipboard is still open.
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return None;
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            CloseClipboard();
            return None;
        }
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            CloseClipboard();
            return None;
        }
        let mut len = 0usize;
        while len < 1_000_000 && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let text = String::from_utf16_lossy(slice);
        GlobalUnlock(handle);
        CloseClipboard();
        Some(text)
    }
}

#[cfg(not(windows))]
pub fn read_clipboard_text() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_common_inputs() {
        assert_eq!(
            normalize_input("BV1W94y1Y71j").unwrap(),
            "https://www.bilibili.com/video/BV1W94y1Y71j"
        );
        assert_eq!(
            normalize_input("分享视频 https://www.bilibili.com/video/BV1W94y1Y71j，快来看").unwrap(),
            "https://www.bilibili.com/video/BV1W94y1Y71j"
        );
        assert_eq!(
            normalize_input("https://b23.tv/abcDEF?share_source=copy").unwrap(),
            "https://b23.tv/abcDEF?share_source=copy"
        );
        assert_eq!(
            normalize_input("av170001").unwrap(),
            "https://www.bilibili.com/video/av170001"
        );
        assert_eq!(
            normalize_input("ep780514").unwrap(),
            "https://www.bilibili.com/bangumi/play/ep780514"
        );
        assert_eq!(
            normalize_input("www.bilibili.com/video/BV1W94y1Y71j").unwrap(),
            "https://www.bilibili.com/video/BV1W94y1Y71j"
        );
    }

    #[test]
    fn normalize_rejects_other_sites() {
        assert!(normalize_input("https://example.com/watch?v=1").is_err());
        assert!(normalize_input("   ").is_err());
    }

    #[test]
    fn sanitize_removes_invalid_characters() {
        assert_eq!(sanitize_filename("a/b:c*?\"<>|", 100), "a b c");
        assert_eq!(sanitize_filename("CON", 100), "_CON");
        assert_eq!(sanitize_filename("  ", 100), "video");
        assert_eq!(sanitize_filename("勇者 (The Brave) [BV1]", 100), "勇者 (The Brave) [BV1]");
        assert!(sanitize_filename(&"字".repeat(200), 20).chars().count() <= 20);
    }

    #[test]
    fn formats_sizes_and_durations() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_duration(204.07), "03:24");
        assert_eq!(format_duration(3661.0), "1:01:01");
    }

    #[test]
    fn reveal_argument_keeps_select_switch_outside_quotes() {
        assert_eq!(
            reveal_raw_arg(Path::new(r"C:\Videos\人生30,000天 视频.mp4")),
            "/select,\"C:\\Videos\\人生30,000天 视频.mp4\""
        );
    }
}
