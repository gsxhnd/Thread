//! Capture proxy and local CA commands.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use tauri::State;
use thread_core::AppCore;
use thread_core::error::{AppError, AppResult};
use thread_core::services::proxy::ca::CaInfo;
use thread_core::services::proxy::{
    CaptureSettings, ProxyEntryDetail, ProxyEntrySummary, ProxySessionSummary, ProxyStatus,
};

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStartPayload {
    /// `0` or omitted binds a free port.
    #[serde(default)]
    pub port: Option<u16>,
    /// Omitted settings come from `config.toml`.
    #[serde(default)]
    pub settings: Option<CaptureSettings>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyPausePayload {
    pub paused: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyEntriesPayload {
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyEntryPayload {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxySessionPayload {
    #[serde(default)]
    pub session_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CertificateExportPayload {
    pub path: String,
}

#[tauri::command]
pub async fn proxy_status(core: Core<'_>) -> AppResult<ProxyStatus> {
    Ok(core.proxy.status().await)
}

#[tauri::command]
pub async fn proxy_start(core: Core<'_>, payload: ProxyStartPayload) -> AppResult<ProxyStatus> {
    let port = payload.port.unwrap_or_else(|| {
        core.workspace
            .config()
            .map(|config| config.proxy.port)
            .unwrap_or(9090)
    });
    let settings = payload
        .settings
        .unwrap_or_else(|| core.config.proxy_capture_settings());
    let workspace_path = core
        .workspace
        .root_if_open()
        .map(|path| path.to_string_lossy().into_owned());
    core.proxy.start(port, workspace_path, settings).await
}

#[tauri::command]
pub async fn proxy_stop(core: Core<'_>) -> AppResult<ProxyStatus> {
    Ok(core.proxy.stop().await)
}

#[tauri::command]
pub async fn proxy_pause(core: Core<'_>, payload: ProxyPausePayload) -> AppResult<ProxyStatus> {
    core.proxy.set_paused(payload.paused).await
}

#[tauri::command]
pub async fn proxy_entries(
    core: Core<'_>,
    payload: ProxyEntriesPayload,
) -> AppResult<Vec<ProxyEntrySummary>> {
    core.proxy.entries(payload.session_id.as_deref())
}

#[tauri::command]
pub async fn proxy_entry(
    core: Core<'_>,
    payload: ProxyEntryPayload,
) -> AppResult<Option<ProxyEntryDetail>> {
    core.proxy.entry(&payload.id)
}

#[tauri::command]
pub async fn proxy_clear(core: Core<'_>, payload: ProxySessionPayload) -> AppResult<()> {
    let session = match payload.session_id {
        Some(session) => session,
        None => core.proxy.status().await.session_id.ok_or_else(|| {
            AppError::Validation("a session id is required to clear captured traffic".into())
        })?,
    };
    core.proxy.clear(&session)
}

#[tauri::command]
pub async fn proxy_sessions(core: Core<'_>) -> AppResult<Vec<ProxySessionSummary>> {
    core.proxy.sessions()
}

#[tauri::command]
pub async fn proxy_delete_session(core: Core<'_>, payload: ProxySessionPayload) -> AppResult<()> {
    let session = payload.session_id.ok_or_else(|| {
        AppError::Validation("a session id is required to delete a session".into())
    })?;
    core.proxy.delete_session(&session).await
}

#[tauri::command]
pub async fn certificate_info(core: Core<'_>) -> AppResult<CaInfo> {
    core.proxy.ca().info()
}

#[tauri::command]
pub async fn certificate_export(
    core: Core<'_>,
    payload: CertificateExportPayload,
) -> AppResult<String> {
    let target = PathBuf::from(payload.path.trim());
    if target.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "certificate export path is required".into(),
        ));
    }
    Ok(core
        .proxy
        .ca()
        .export_to(&target)?
        .to_string_lossy()
        .into_owned())
}

#[tauri::command]
pub async fn certificate_regenerate(core: Core<'_>) -> AppResult<CaInfo> {
    core.proxy.ca().regenerate()
}
