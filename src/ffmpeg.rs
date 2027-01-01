use std::path::PathBuf;

#[cfg(all(windows, not(debug_assertions)))]
static EMBEDDED_FFMPEG: &[u8] = include_bytes!("../assets/bin/ffmpeg.exe");

/// Returns a usable ffmpeg path.
///
/// Windows debug builds use `assets/bin/ffmpeg.exe`; Windows release builds
/// extract the embedded ffmpeg.exe under `%LOCALAPPDATA%\BiliExtract\bin`.
/// On Linux/fnOS the bundled or system `ffmpeg` is located via FFMPEG_PATH or
/// common executable directories.
pub fn ffmpeg_path() -> Result<PathBuf, String> {
    #[cfg(windows)]
    {
        ffmpeg_path_windows()
    }
    #[cfg(not(windows))]
    {
        ffmpeg_path_unix()
    }
}

#[cfg(windows)]
fn ffmpeg_path_windows() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("bin")
            .join("ffmpeg.exe");
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!("找不到开发用 FFmpeg：{}", path.display()))
        }
    }
    #[cfg(not(debug_assertions))]
    {
        let dir = crate::util::ensure_app_dir()?;
        let bin_dir = dir.join("bin");
        std::fs::create_dir_all(&bin_dir).map_err(|e| format!("创建组件目录失败：{e}"))?;
        let target = bin_dir.join("ffmpeg.exe");
        let expected_len = EMBEDDED_FFMPEG.len() as u64;
        if let Ok(meta) = std::fs::metadata(&target) {
            if meta.len() == expected_len {
                return Ok(target);
            }
        }
        let tmp = bin_dir.join("ffmpeg.exe.tmp");
        std::fs::write(&tmp, EMBEDDED_FFMPEG)
            .map_err(|e| format!("释放 FFmpeg 组件失败：{e}"))?;
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp, &target).map_err(|e| format!("释放 FFmpeg 组件失败：{e}"))?;
        Ok(target)
    }
}

#[cfg(not(windows))]
fn ffmpeg_path_unix() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("FFMPEG_PATH") {
        let value = value.trim();
        if !value.is_empty() {
            let path = PathBuf::from(value);
            if path.is_file() {
                return Ok(path);
            }
            return Err(format!("FFMPEG_PATH 指向的文件不存在：{}", path.display()));
        }
    }

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ffmpeg"));
            candidates.push(dir.join("bin").join("ffmpeg"));
        }
    }
    for path in [
        "/usr/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/opt/ffmpeg/bin/ffmpeg",
    ] {
        candidates.push(PathBuf::from(path));
    }
    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("未找到 ffmpeg，请安装 ffmpeg 或设置 FFMPEG_PATH。".to_string())
}
