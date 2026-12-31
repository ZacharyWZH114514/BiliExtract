use crate::models::{Cookie, HistoryItem, Settings, UserInfo};
use crate::util::{app_data_dir, default_output_dir, ensure_app_dir, now_unix};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    pub cookies: Vec<Cookie>,
    #[serde(default)]
    pub user: UserInfo,
    #[serde(default)]
    pub saved_at: i64,
}

fn settings_file() -> PathBuf {
    app_data_dir().join("settings.json")
}

fn history_file() -> PathBuf {
    app_data_dir().join("history.json")
}

fn session_file() -> PathBuf {
    app_data_dir().join("session.dat")
}

pub fn log_file() -> PathBuf {
    app_data_dir().join("app.log")
}

pub fn load_settings() -> Settings {
    let mut settings: Settings = fs::read(settings_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if settings.output_dir.trim().is_empty() {
        settings.output_dir = default_output_dir().to_string_lossy().to_string();
    }
    settings
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let dir = ensure_app_dir()?;
    let tmp = dir.join("settings.json.tmp");
    let bytes = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("保存设置失败：{e}"))?;
    fs::rename(&tmp, dir.join("settings.json")).map_err(|e| format!("保存设置失败：{e}"))
}

pub fn load_history() -> Vec<HistoryItem> {
    let mut items: Vec<HistoryItem> = fs::read(history_file())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    items.truncate(30);
    items
}

pub fn save_history(items: &[HistoryItem]) -> Result<(), String> {
    let dir = ensure_app_dir()?;
    let tmp = dir.join("history.json.tmp");
    let bytes = serde_json::to_vec_pretty(items).map_err(|e| e.to_string())?;
    fs::write(&tmp, bytes).map_err(|e| format!("保存历史记录失败：{e}"))?;
    fs::rename(&tmp, dir.join("history.json")).map_err(|e| format!("保存历史记录失败：{e}"))
}

pub fn record_history(item: HistoryItem) -> Vec<HistoryItem> {
    let mut items = load_history();
    items.retain(|it| it.path != item.path);
    items.insert(0, item);
    items.truncate(30);
    let _ = save_history(&items);
    items
}

pub fn clear_history() -> Result<Vec<HistoryItem>, String> {
    save_history(&[])?;
    Ok(Vec::new())
}

pub fn load_session() -> Option<Session> {
    let bytes = fs::read(session_file()).ok()?;
    let plain = dpapi_unprotect(&bytes).ok()?;
    let session: Session = serde_json::from_slice(&plain).ok()?;
    if session.cookies.iter().any(|c| c.name == "SESSDATA" && !c.value.is_empty()) {
        Some(session)
    } else {
        None
    }
}

pub fn save_session(cookies: &[Cookie], user: &UserInfo) -> Result<(), String> {
    let dir = ensure_app_dir()?;
    let session = Session {
        cookies: cookies.to_vec(),
        user: user.clone(),
        saved_at: now_unix(),
    };
    let plain = serde_json::to_vec(&session).map_err(|e| format!("保存登录态失败：{e}"))?;
    let encrypted = dpapi_protect(&plain).map_err(|e| format!("加密登录态失败：{e}"))?;
    let tmp = dir.join("session.dat.tmp");
    fs::write(&tmp, encrypted).map_err(|e| format!("保存登录态失败：{e}"))?;
    fs::rename(&tmp, dir.join("session.dat")).map_err(|e| format!("保存登录态失败：{e}"))
}

pub fn clear_session() {
    let _ = fs::remove_file(session_file());
}

pub fn log_line(message: &str) {
    use chrono::Local;
    if let Ok(dir) = ensure_app_dir() {
        let line = format!(
            "[{}] {}\n",
            Local::now().format("%Y-%m-%d %H:%M:%S"),
            message.replace(['\r', '\n'], " ")
        );
        use std::io::Write;
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("app.log"))
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(
        p_data_in: *const DataBlob,
        sz_data_descr: *const u16,
        p_optional_entropy: *const DataBlob,
        pv_reserved: *mut c_void,
        p_prompt_struct: *const c_void,
        dw_flags: u32,
        p_data_out: *mut DataBlob,
    ) -> i32;
    fn CryptUnprotectData(
        p_data_in: *const DataBlob,
        ppsz_data_descr: *mut *mut u16,
        p_optional_entropy: *const DataBlob,
        pv_reserved: *mut c_void,
        p_prompt_struct: *const c_void,
        dw_flags: u32,
        p_data_out: *mut DataBlob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
}

fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    if plain.is_empty() {
        return Err("没有可加密的数据。".to_string());
    }
    let input = DataBlob {
        cb_data: plain.len() as u32,
        pb_data: plain.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    // SAFETY: input/output blobs are valid for the duration of the call; Windows
    // allocates the output buffer and we copy + free it immediately afterwards.
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let result = if output.pb_data.is_null() || output.cb_data == 0 {
        Vec::new()
    } else {
        // SAFETY: Windows returned a buffer of output.cb_data bytes.
        let slice = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) };
        slice.to_vec()
    };
    // SAFETY: the buffer was allocated by CryptProtectData and must be freed with LocalFree.
    unsafe {
        LocalFree(output.pb_data as *mut c_void);
    }
    Ok(result)
}

fn dpapi_unprotect(encrypted: &[u8]) -> Result<Vec<u8>, String> {
    if encrypted.is_empty() {
        return Err("没有可解密的数据。".to_string());
    }
    let input = DataBlob {
        cb_data: encrypted.len() as u32,
        pb_data: encrypted.as_ptr() as *mut u8,
    };
    let mut output = DataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    // SAFETY: see dpapi_protect above.
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let result = if output.pb_data.is_null() || output.cb_data == 0 {
        Vec::new()
    } else {
        // SAFETY: Windows returned a buffer of output.cb_data bytes.
        let slice = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) };
        slice.to_vec()
    };
    // SAFETY: the buffer must be released with LocalFree.
    unsafe {
        LocalFree(output.pb_data as *mut c_void);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip() {
        let data = b"hello bilibili secret cookie";
        let enc = dpapi_protect(data).expect("protect");
        assert_ne!(enc, data);
        let dec = dpapi_unprotect(&enc).expect("unprotect");
        assert_eq!(dec, data);
    }
}
