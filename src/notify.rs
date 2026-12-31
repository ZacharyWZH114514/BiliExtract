#![allow(non_snake_case)]

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

type HWND = *mut c_void;
type HICON = *mut c_void;
type HINSTANCE = *mut c_void;
type HANDLE = *mut c_void;

const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;

const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const NIF_INFO: u32 = 0x0000_0010;

const NIIF_INFO: u32 = 0x0000_0001;
const NIIF_RESPECT_QUIET_TIME: u32 = 0x0000_0080;

const WM_APP: u32 = 0x8000;
const PM_REMOVE: u32 = 0x0001;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// Mirrors Win32 NOTIFYICONDATAW (Vista+ layout, size 976 on x64).
#[repr(C)]
struct NotifyIconDataW {
    cb_size: u32,
    hwnd: HWND,
    u_id: u32,
    u_flags: u32,
    u_callback_message: u32,
    h_icon: HICON,
    sz_tip: [u16; 128],
    dw_state: u32,
    dw_state_mask: u32,
    sz_info: [u16; 256],
    u_timeout_or_version: u32,
    sz_info_title: [u16; 64],
    dw_info_flags: u32,
    guid_item: Guid,
    h_balloon_icon: HICON,
}

type WndProc = unsafe extern "system" fn(HWND, u32, usize, isize) -> isize;

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: Option<WndProc>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HANDLE,
    hbr_background: HANDLE,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: HICON,
}

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: HWND,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(dw_message: u32, lp_data: *const NotifyIconDataW) -> i32;
    fn ExtractIconW(hinst: HINSTANCE, lpsz_exe_file_name: *const u16, n_icon_index: u32) -> HICON;
    fn DestroyIcon(h_icon: HICON) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lp_wcx: *const WndClassExW) -> u16;
    fn UnregisterClassW(lp_class_name: *const u16, h_instance: HINSTANCE) -> i32;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        hwnd_parent: HWND,
        h_menu: HANDLE,
        h_instance: HINSTANCE,
        lp_param: *mut c_void,
    ) -> HWND;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn DefWindowProcW(hwnd: HWND, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn PeekMessageW(
        lp_msg: *mut Msg,
        hwnd: HWND,
        w_msg_filter_min: u32,
        w_msg_filter_max: u32,
        w_remove_msg: u32,
    ) -> i32;
    fn TranslateMessage(lp_msg: *const Msg) -> i32;
    fn DispatchMessageW(lp_msg: *const Msg) -> isize;
    fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> HICON;
    fn GetForegroundWindow() -> HWND;
    fn GetWindowThreadProcessId(hwnd: HWND, lpdw_process_id: *mut u32) -> u32;
    fn IsIconic(hwnd: HWND) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
}

static NOTIFY_SEQ: AtomicU32 = AtomicU32::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide(dst: &mut [u16], text: &str) {
    for slot in dst.iter_mut() {
        *slot = 0;
    }
    if dst.is_empty() {
        return;
    }
    let max_len = dst.len().saturating_sub(1);
    for (slot, code) in dst.iter_mut().take(max_len).zip(text.encode_utf16()) {
        *slot = code;
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    DefWindowProcW(hwnd, msg, w_param, l_param)
}

/// Show a Windows tray-balloon notification in the bottom-right corner.
/// Runs on a short-lived background thread so the UI never blocks.
pub fn notify_download_complete(title: &str, body: &str) {
    let title = title.to_string();
    let body = body.to_string();
    std::thread::spawn(move || {
        // SAFETY: all handles/pointers are created and released within this
        // thread; the Win32 structures mirror their documented layouts.
        unsafe {
            show_balloon(&title, &body);
        }
    });
}

/// True when this process owns the current foreground window and it is not minimized.
pub fn app_is_foreground() -> bool {
    // SAFETY: all calls are simple queries on Win32 window handles.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() || IsIconic(foreground) != 0 {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(foreground, &mut pid);
        pid == std::process::id()
    }
}

unsafe fn show_balloon(title: &str, body: &str) {
    let h_instance = GetModuleHandleW(null());
    let seq = NOTIFY_SEQ.fetch_add(1, Ordering::Relaxed);
    let class_name = format!("BiliExtractNotify{}_{}", std::process::id(), seq);
    let class_w = wide(&class_name);
    let window_name = wide("BiliExtract Notification");

    let mut wc: WndClassExW = zeroed();
    wc.cb_size = size_of::<WndClassExW>() as u32;
    wc.lpfn_wnd_proc = Some(wnd_proc);
    wc.h_instance = h_instance;
    wc.lpsz_class_name = class_w.as_ptr();
    if RegisterClassExW(&wc) == 0 {
        crate::storage::log_line("tray notification: RegisterClassExW failed");
        return;
    }

    let hwnd = CreateWindowExW(
        0,
        class_w.as_ptr(),
        window_name.as_ptr(),
        0x00CF_0000, // WS_OVERLAPPEDWINDOW; the window is never shown
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        h_instance,
        null_mut(),
    );
    if hwnd.is_null() {
        UnregisterClassW(class_w.as_ptr(), h_instance);
        crate::storage::log_line("tray notification: CreateWindowExW failed");
        return;
    }

    let mut h_icon: HICON = null_mut();
    let mut owns_icon = false;
    if let Ok(exe) = std::env::current_exe() {
        let exe_w = wide(&exe.to_string_lossy());
        let extracted = ExtractIconW(null_mut(), exe_w.as_ptr(), 0);
        // ExtractIconW returns (HICON)1 when the file has no icon, or NULL on failure.
        if !extracted.is_null() && extracted as usize != 1 {
            h_icon = extracted;
            owns_icon = true;
        }
    }
    if h_icon.is_null() {
        // IDI_APPLICATION = 32512
        h_icon = LoadIconW(null_mut(), 32512 as *const u16);
    }

    let mut nid: NotifyIconDataW = zeroed();
    nid.cb_size = size_of::<NotifyIconDataW>() as u32;
    nid.hwnd = hwnd;
    nid.u_id = 1;
    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.u_callback_message = WM_APP + 1;
    nid.h_icon = h_icon;
    copy_wide(&mut nid.sz_tip, "BiliExtract");

    let mut added = false;
    for _ in 0..3 {
        if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
            added = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !added {
        crate::storage::log_line("tray notification: NIM_ADD failed");
        DestroyWindow(hwnd);
        UnregisterClassW(class_w.as_ptr(), h_instance);
        if owns_icon {
            DestroyIcon(h_icon);
        }
        return;
    }

    nid.u_flags = NIF_INFO;
    copy_wide(&mut nid.sz_info_title, title);
    copy_wide(&mut nid.sz_info, body);
    nid.u_timeout_or_version = 8_000;
    nid.dw_info_flags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);

    // Keep the temporary tray icon alive while the balloon is displayed and
    // pump its message queue so the shell can communicate with the icon.
    let deadline = Instant::now() + Duration::from_secs(9);
    while Instant::now() < deadline {
        let mut msg: Msg = zeroed();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        std::thread::sleep(Duration::from_millis(60));
    }

    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    DestroyWindow(hwnd);
    UnregisterClassW(class_w.as_ptr(), h_instance);
    if owns_icon {
        DestroyIcon(h_icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_layout_sizes() {
        if size_of::<usize>() == 8 {
            assert_eq!(size_of::<NotifyIconDataW>(), 976);
            assert_eq!(size_of::<WndClassExW>(), 80);
        }
    }
}
