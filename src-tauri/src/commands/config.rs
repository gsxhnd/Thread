//! App-level configuration commands (`config.toml` lives outside the workspace).

use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};
use thread_core::AppCore;
use thread_core::config::{AppPaths, AppSettings, RecentWorkspace, SessionData};
use thread_core::error::AppResult;
use thread_core::services::proxy::CaptureSettings;

type Core<'a> = State<'a, Arc<AppCore>>;

#[tauri::command]
pub fn app_paths(core: Core<'_>) -> AppPaths {
    core.paths()
}

#[tauri::command]
pub fn app_settings_get(core: Core<'_>) -> AppSettings {
    core.config.app_settings()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPayload {
    pub settings: AppSettings,
}

#[tauri::command]
pub fn app_settings_set(
    app: AppHandle,
    core: Core<'_>,
    payload: AppSettingsPayload,
) -> AppResult<AppSettings> {
    core.config
        .set_app_settings(&payload.settings)
        .map_err(thread_core::AppError::Validation)?;
    let _ = app.emit("thread:config-changed", "app_settings");
    Ok(core.config.app_settings())
}

#[tauri::command]
pub fn session_get(core: Core<'_>) -> SessionData {
    core.config.session()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetWorkspacePayload {
    pub path: String,
}

#[tauri::command]
pub fn session_forget_workspace(
    core: Core<'_>,
    payload: ForgetWorkspacePayload,
) -> AppResult<SessionData> {
    core.config
        .forget_recent_workspace(&payload.path)
        .map_err(thread_core::AppError::Validation)?;
    Ok(core.config.session())
}

/// Returns the recent workspaces. Kept separately for list UIs that only need them.
#[tauri::command]
pub fn recent_workspaces(core: Core<'_>) -> Vec<RecentWorkspace> {
    core.config.session().recent_workspaces
}

#[tauri::command]
pub fn get_config_load_warnings(core: Core<'_>) -> Vec<String> {
    core.config.take_load_warnings()
}

#[tauri::command]
pub fn load_config_sections(core: Core<'_>) -> HashMap<String, String> {
    core.config.load_ui_sections()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSectionPayload {
    pub section: String,
    pub value: String,
}

#[tauri::command]
pub fn set_config_section(
    app: AppHandle,
    core: Core<'_>,
    payload: ConfigSectionPayload,
) -> AppResult<()> {
    core.config
        .set_section(&payload.section, &payload.value)
        .map_err(thread_core::AppError::Validation)?;
    let _ = app.emit("thread:config-changed", payload.section);
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSectionQuery {
    pub section: String,
}

#[tauri::command]
pub fn get_config_section(core: Core<'_>, payload: ConfigSectionQuery) -> Option<String> {
    core.config.get_section(&payload.section)
}

#[tauri::command]
pub fn proxy_settings_get(core: Core<'_>) -> CaptureSettings {
    core.config.proxy_capture_settings()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxySettingsPayload {
    pub settings: CaptureSettings,
}

#[tauri::command]
pub fn proxy_settings_set(
    app: AppHandle,
    core: Core<'_>,
    payload: ProxySettingsPayload,
) -> AppResult<CaptureSettings> {
    let settings = payload.settings.normalized();
    core.config
        .set_proxy_capture_settings(&settings)
        .map_err(thread_core::AppError::Validation)?;
    let _ = app.emit("thread:config-changed", "proxy_settings");
    Ok(core.config.proxy_capture_settings())
}
