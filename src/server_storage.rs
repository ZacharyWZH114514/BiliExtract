//! Storage helpers for the fnOS/Linux Web build.
//!
//! The desktop build uses Windows DPAPI (`storage.rs`). The Web build runs on
//! Linux/NAS, so login cookies are stored in a private (0600) JSON file inside
//! the application's private data directory (`TRIM_PKGVAR` / BILIEXTRACT_DATA_DIR).

use crate::models::{Cookie, HistoryItem, UserInfo};
use crate::util::{app_data_dir, ensure_app_dir, now_unix};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
#[cfg(unix)]
use std::io::Write;

/// Serialize writes from request threads. History updates additionally hold
/// `AppState::history`, while this lock also protects session file writes.
static WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SessionData {
    #[serde(default)]
    pub cookies: Vec<Cookie>,
    #[serde(default)]
    pub user: Option<UserInfo>,
    #[serde(default)]
    pub saved_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ServerSettings {
    #[serde(default)]
    pub download_dir: Option<String>,
}

fn session_file() -> PathBuf {
    app_data_dir().join("server_session.json")
}

fn history_file() -> PathBuf {
    app_data_dir().join("server_history.json")
}

fn settings_file() -> PathBuf {
    app_data_dir().join("server_settings.json")
}

fn write_private(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("创建数据目录失败：{e}"))?;
    let tmp = path.with_extension("tmp");
    let _ = fs::remove_file(&tmp);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("写入数据文件失败：{e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("写入数据文件失败：{e}"))?;
        let _ = file.sync_all();
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp, bytes).map_err(|e| format!("写入数据文件失败：{e}"))?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }

    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存数据文件失败：{err}"));
    }
    Ok(())
}

pub fn load_session() -> SessionData {
    fs::read(session_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_session(cookies: &[Cookie], user: Option<&UserInfo>) -> Result<(), String> {
    let _ = ensure_app_dir()?;
    let data = SessionData {
        cookies: cookies.to_vec(),
        user: user.cloned(),
        saved_at: now_unix(),
    };
    let bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    write_private(&session_file(), &bytes)
}

pub fn clear_session() {
    let _ = fs::remove_file(session_file());
}

pub fn load_history() -> Vec<HistoryItem> {
    let mut items: Vec<HistoryItem> = fs::read(history_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    items.truncate(30);
    items
}

pub fn save_history(items: &[HistoryItem]) -> Result<(), String> {
    let _ = ensure_app_dir()?;
    let bytes = serde_json::to_vec(items).map_err(|e| e.to_string())?;
    write_private(&history_file(), &bytes)
}

pub fn load_settings() -> ServerSettings {
    fs::read(settings_file())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &ServerSettings) -> Result<(), String> {
    let _ = ensure_app_dir()?;
    let bytes = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    write_private(&settings_file(), &bytes)
}
