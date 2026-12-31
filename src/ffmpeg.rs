use std::path::{Path, PathBuf};

#[cfg(not(debug_assertions))]
static EMBEDDED_FFMPEG: &[u8] = include_bytes!("../assets/bin/ffmpeg.exe");

/// Returns a usable ffmpeg.exe path.
/// In debug builds the copy under assets/bin is used directly (keeps rebuilds fast).
/// In release builds the FFmpeg binary is embedded in the executable and extracted
/// once to %LOCALAPPDATA%\BiliExtract\bin\ffmpeg.exe.
pub fn ffmpeg_path() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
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
        std::fs::write(&tmp, EMBEDDED_FFMPEG).map_err(|e| format!("释放 FFmpeg 组件失败：{e}"))?;
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp, &target).map_err(|e| format!("释放 FFmpeg 组件失败：{e}"))?;
        Ok(target)
    }
}
