//! Window management commands: bring secondary windows to the front.
//!
//! The settings window is declared (hidden) in `tauri.conf.json` so it shares
//! the main window's Overlay titlebar / transparency configuration. This module
//! only handles showing, focusing and hiding it — no duplicate setup logic.

use tauri::{AppHandle, Manager};

use crate::apply_macos_window_effects;
use thread_core::error::{AppError, AppResult};

pub const SETTINGS_WINDOW_LABEL: &str = "settings";

/// Bring the pre-declared, initially hidden settings window to the front.
#[tauri::command]
pub fn settings_window_open(app: AppHandle) -> AppResult<()> {
    let window = app
        .get_webview_window(SETTINGS_WINDOW_LABEL)
        .ok_or_else(|| AppError::Internal("设置窗口初始化失败".to_string()))?;
    window
        .show()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    window
        .set_focus()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(())
}

/// Called from `setup`: keep the settings window alive (hide on close) and
/// apply the macOS vibrancy material so it matches the main window.
pub fn configure_settings_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(SETTINGS_WINDOW_LABEL) else {
        return;
    };

    apply_macos_window_effects(&window);

    let to_hide = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = to_hide.hide();
        }
    });
}
