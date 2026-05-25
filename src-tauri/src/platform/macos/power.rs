use crate::engine::tracking::runtime as tracking_runtime;
use objc::{class, msg_send, runtime::BOOL, sel, sel_impl};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

static APP_HANDLE: OnceLock<AppHandle> = OnceLock::new();

const POWER_EVENT_SOURCE: &str = "power_lifecycle_v1";

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct PowerLifecycleEvent {
    pub state: String,
    pub timestamp_ms: u64,
    pub source: String,
}

pub fn start(app_handle: AppHandle) {
    if APP_HANDLE.set(app_handle.clone()).is_err() {
        return;
    }

    let handle_for_thread = app_handle.clone();
    std::thread::spawn(move || unsafe {
        let workspace: *mut objc::runtime::Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let center: *mut objc::runtime::Object = msg_send![workspace, notificationCenter];

        let _ = handle_for_thread.emit(
            "power-watcher-ready",
            PowerLifecycleEvent {
                state: "ready".into(),
                timestamp_ms: now_ms(),
                source: POWER_EVENT_SOURCE.into(),
            },
        );

        register_notification(center, "NSWorkspaceWillSleepNotification", "suspend");
        register_notification(center, "NSWorkspaceDidWakeNotification", "resume");
        register_notification(
            center,
            "NSWorkspaceScreensDidLockNotification",
            "lock",
        );
        register_notification(
            center,
            "NSWorkspaceScreensDidUnlockNotification",
            "unlock",
        );

        let run_loop: *mut objc::runtime::Object = msg_send![class!(NSRunLoop), currentRunLoop];
        let date: *mut objc::runtime::Object = msg_send![class!(NSDate), distantFuture];
        let _: BOOL = msg_send![run_loop, runUntilDate: date];
    });
}

unsafe fn register_notification(
    center: *mut objc::runtime::Object,
    name: &str,
    state: &'static str,
) {
    let ns_name: *mut objc::runtime::Object =
        msg_send![class!(NSString), stringWithUTF8String: name.as_ptr() as *const i8];

    let block = block::ConcreteBlock::new(move |_notification: *mut objc::runtime::Object| {
        emit_power_event(state);
    })
    .copy();

    let _: *mut objc::runtime::Object = msg_send![center, addObserverForName: ns_name object: std::ptr::null_mut::<objc::runtime::Object>() queue: std::ptr::null_mut::<objc::runtime::Object>() usingBlock: &*block];
}

fn emit_power_event(state: &str) {
    if let Some(app_handle) = APP_HANDLE.get() {
        let event = PowerLifecycleEvent {
            state: state.to_string(),
            timestamp_ms: now_ms(),
            source: POWER_EVENT_SOURCE.to_string(),
        };
        let _ = app_handle.emit("power-lifecycle-changed", &event);
        let app_handle = app_handle.clone();
        let event_state = event.state.clone();
        let timestamp_ms = event.timestamp_ms as i64;
        tauri::async_runtime::spawn(async move {
            if let Err(error) = tracking_runtime::handle_power_lifecycle_event(
                app_handle,
                &event_state,
                timestamp_ms,
            )
            .await
            {
                eprintln!("[tracker] power lifecycle handling failed: {error}");
            }
        });
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}
