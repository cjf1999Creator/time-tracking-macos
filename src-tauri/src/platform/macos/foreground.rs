use core_foundation::base::TCFType;
use objc::{class, msg_send, sel, sel_impl};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct WindowInfo {
    pub hwnd: String,
    pub root_owner_hwnd: String,
    pub process_id: u32,
    pub window_class: String,
    pub title: String,
    pub exe_name: String,
    pub process_path: String,
    pub is_afk: bool,
    pub idle_time_ms: u32,
}

static AFK_THRESHOLD_SECS: AtomicU64 = AtomicU64::new(180);

pub fn has_meaningful_change(previous: Option<&WindowInfo>, next: &WindowInfo) -> bool {
    let Some(previous) = previous else {
        return true;
    };

    previous.title != next.title
        || previous.exe_name != next.exe_name
        || previous.process_path != next.process_path
        || previous.hwnd != next.hwnd
        || previous.root_owner_hwnd != next.root_owner_hwnd
        || previous.process_id != next.process_id
        || previous.window_class != next.window_class
        || previous.is_afk != next.is_afk
}

pub fn cmd_set_afk_threshold(threshold_secs: u64) {
    AFK_THRESHOLD_SECS.store(threshold_secs, Ordering::Relaxed);
}

pub fn get_active_window() -> WindowInfo {
    let idle_time_ms = get_idle_time_ms();
    let afk_threshold_ms = (AFK_THRESHOLD_SECS.load(Ordering::Relaxed) as u32) * 1000;
    let is_afk = idle_time_ms > afk_threshold_ms;

    let frontmost = unsafe { get_frontmost_app_info() };
    let Some((pid, bundle_id, exe_name, process_path)) = frontmost else {
        return build_inactive_window(idle_time_ms, is_afk);
    };

    if pid == 0 || exe_name.trim().is_empty() {
        return build_inactive_window(idle_time_ms, is_afk);
    }

    let (window_id, title) = get_window_for_pid(pid);

    WindowInfo {
        hwnd: window_id.clone(),
        root_owner_hwnd: window_id,
        process_id: pid,
        window_class: bundle_id,
        title,
        exe_name,
        process_path,
        is_afk,
        idle_time_ms,
    }
}

pub fn get_current_active_window() -> WindowInfo {
    get_active_window()
}

pub fn get_process_path(process_id: u32) -> String {
    get_process_details(process_id).1
}

pub fn get_process_exe_name(process_id: u32) -> String {
    get_process_details(process_id).0
}

fn build_inactive_window(idle_time_ms: u32, is_afk: bool) -> WindowInfo {
    WindowInfo {
        hwnd: String::new(),
        root_owner_hwnd: String::new(),
        process_id: 0,
        window_class: String::new(),
        title: String::new(),
        exe_name: String::new(),
        process_path: String::new(),
        is_afk,
        idle_time_ms,
    }
}

fn get_idle_time_ms() -> u32 {
    unsafe {
        let elapsed = CGEventSourceSecondsSinceLastEventType(
            kCGEventSourceStateHIDSystemState,
            kCGAnyInputEventType,
        );
        (elapsed * 1000.0) as u32
    }
}

unsafe fn get_frontmost_app_info() -> Option<(u32, String, String, String)> {
    let workspace: *mut objc::runtime::Object = msg_send![class!(NSWorkspace), sharedWorkspace];
    let app: *mut objc::runtime::Object = msg_send![workspace, frontmostApplication];
    if app.is_null() {
        return None;
    }

    let pid: i32 = msg_send![app, processIdentifier];
    let bundle_id: *mut objc::runtime::Object = msg_send![app, bundleIdentifier];
    let bundle_id_str = nsstring_to_string(bundle_id).unwrap_or_default();

    let exec_url: *mut objc::runtime::Object = msg_send![app, executableURL];
    let exec_path: *mut objc::runtime::Object = msg_send![exec_url, path];
    let process_path = nsstring_to_string(exec_path).unwrap_or_default();

    let exe_name = Path::new(&process_path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    Some((pid as u32, bundle_id_str, exe_name, process_path))
}

fn get_window_for_pid(target_pid: u32) -> (String, String) {
    unsafe {
        let window_list = CGWindowListCopyWindowInfo(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
            0,
        );

        if window_list.is_null() {
            return (String::new(), String::new());
        }

        let count = core_foundation::array::CFArrayGetCount(window_list as *const _);
        let mut best_window_id = String::new();
        let mut best_title = String::new();
        let mut best_layer = i32::MAX;

        for i in 0..count {
            let dict = core_foundation::array::CFArrayGetValueAtIndex(window_list as *const _, i);
            let dict = dict as *const core_foundation::dictionary::__CFDictionary;

            let pid = get_dict_i32(dict, kCGWindowOwnerPID as *const _);
            if pid as u32 != target_pid {
                continue;
            }

            let layer = get_dict_i32(dict, kCGWindowLayer as *const _);
            if layer >= best_layer {
                continue;
            }

            let window_id = get_dict_i64(dict, kCGWindowNumber as *const _);
            let title = get_dict_string(dict, kCGWindowName as *const _);

            if window_id > 0 {
                best_window_id = format!("0x{:X}", window_id);
                best_title = title;
                best_layer = layer;
            }
        }

        core_foundation::base::CFRelease(window_list as *const std::ffi::c_void);
        (best_window_id, best_title)
    }
}

fn get_process_details(process_id: u32) -> (String, String) {
    let mut buffer = vec![0u8; libc::PATH_MAX as usize];
    let len = unsafe {
        libc::proc_pidpath(
            process_id as i32,
            buffer.as_mut_ptr() as *mut _,
            buffer.len() as u32,
        )
    };

    if len <= 0 {
        return (String::new(), String::new());
    }

    buffer.truncate(len as usize);
    let path = String::from_utf8_lossy(&buffer).into_owned();
    let exe_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    (exe_name, path)
}

unsafe fn nsstring_to_string(nsstring: *mut objc::runtime::Object) -> Option<String> {
    if nsstring.is_null() {
        return None;
    }
    let utf8: *const i8 = msg_send![nsstring, UTF8String];
    if utf8.is_null() {
        return None;
    }
    std::ffi::CStr::from_ptr(utf8)
        .to_str()
        .ok()
        .map(|s| s.to_string())
}

unsafe fn get_dict_i32(
    dict: *const core_foundation::dictionary::__CFDictionary,
    key: *const std::ffi::c_void,
) -> i32 {
    let mut value: core_foundation::number::CFNumberRef = std::ptr::null();
    let found = core_foundation::dictionary::CFDictionaryGetValueIfPresent(
        dict,
        key,
        &mut value as *mut _ as *mut *const std::ffi::c_void,
    );
    if found == 0 || value.is_null() {
        return 0;
    }
    let mut result: i32 = 0;
    core_foundation::number::CFNumberGetValue(
        value,
        core_foundation::number::kCFNumberSInt32Type,
        &mut result as *mut _ as *mut _,
    );
    result
}

unsafe fn get_dict_i64(
    dict: *const core_foundation::dictionary::__CFDictionary,
    key: *const std::ffi::c_void,
) -> i64 {
    let mut value: core_foundation::number::CFNumberRef = std::ptr::null();
    let found = core_foundation::dictionary::CFDictionaryGetValueIfPresent(
        dict,
        key,
        &mut value as *mut _ as *mut *const std::ffi::c_void,
    );
    if found == 0 || value.is_null() {
        return 0;
    }
    let mut result: i64 = 0;
    core_foundation::number::CFNumberGetValue(
        value,
        core_foundation::number::kCFNumberSInt64Type,
        &mut result as *mut _ as *mut _,
    );
    result
}

unsafe fn get_dict_string(
    dict: *const core_foundation::dictionary::__CFDictionary,
    key: *const std::ffi::c_void,
) -> String {
    let mut value: *const core_foundation::string::__CFString = std::ptr::null();
    let found = core_foundation::dictionary::CFDictionaryGetValueIfPresent(
        dict,
        key,
        &mut value as *mut _ as *mut *const std::ffi::c_void,
    );
    if found == 0 || value.is_null() {
        return String::new();
    }
    let cf_str = core_foundation::string::CFString::wrap_under_get_rule(value);
    cf_str.to_string()
}

// CGWindowListCopyWindowInfo option constants
const kCGWindowListOptionOnScreenOnly: u32 = 1 << 0;
const kCGWindowListExcludeDesktopElements: u32 = 1 << 1;

// CGWindowInfo dictionary keys (these are CFString pointers from CoreGraphics)
extern "C" {
    static kCGWindowOwnerPID: *const std::ffi::c_void;
    static kCGWindowLayer: *const std::ffi::c_void;
    static kCGWindowNumber: *const std::ffi::c_void;
    static kCGWindowName: *const std::ffi::c_void;

    fn CGWindowListCopyWindowInfo(
        option: u32,
        relativeToWindow: u32,
    ) -> *const std::ffi::c_void;

    fn CGEventSourceSecondsSinceLastEventType(state: u32, eventType: u32) -> f64;
}

const kCGEventSourceStateHIDSystemState: u32 = 1;
const kCGAnyInputEventType: u32 = 4294967295; // kCGEventMaskBit(kCGAnyInputEventType) ≈ all bits
