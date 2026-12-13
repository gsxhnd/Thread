//! Workspace lifecycle commands: create / open / refresh / close, backup/restore.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use thread_core::AppCore;
use thread_core::error::{AppError, AppResult};
use thread_core::workspace::formats::{ProxyConfig, RequestSettings};
use thread_core::workspace::{SearchHit, WorkspaceSnapshot, backup, init_workspace, ops};

type Core<'a> = State<'a, Arc<AppCore>>;

pub const WORKSPACE_OPENED_EVENT: &str = "workspace://opened";
pub const WORKSPACE_CLOSED_EVENT: &str = "workspace://closed";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkspacePayload {
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWorkspacePayload {
    pub path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWorkspaceSettingsPayload {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub settings: Option<RequestSettings>,
    #[serde(default)]
    pub proxy: Option<ProxyConfig>,
    #[serde(default)]
    pub active_environment: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPayload {
    pub query: String,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveEnvironmentPayload {
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPayload {
    pub destination_parent: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePayload {
    pub backup_path: String,
    pub destination_parent: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
    pub file_count: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub workspace_path: String,
    pub file_count: u64,
    pub total_bytes: u64,
}

fn default_workspace_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Workspace".to_string())
}

fn emit_opened(app: &AppHandle, snapshot: &WorkspaceSnapshot) {
    let _ = app.emit(
        WORKSPACE_OPENED_EVENT,
        serde_json::json!({
            "path": snapshot.index.root,
            "name": snapshot.index.name,
        }),
    );
}

#[tauri::command]
pub async fn workspace_create(
    app: AppHandle,
    core: Core<'_>,
    payload: CreateWorkspacePayload,
) -> AppResult<WorkspaceSnapshot> {
    let path = PathBuf::from(payload.path.trim());
    if path.as_os_str().is_empty() {
        return Err(AppError::Validation("workspace path is required".into()));
    }
    let name = payload
        .name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| default_workspace_name(&path));

    let snapshot = core.create_workspace(&path, &name)?;
    emit_opened(&app, &snapshot);
    Ok(snapshot)
}

/// Adopts an existing folder as a workspace by adding the missing metadata files.
#[tauri::command]
pub async fn workspace_init(
    app: AppHandle,
    core: Core<'_>,
    payload: CreateWorkspacePayload,
) -> AppResult<WorkspaceSnapshot> {
    let path = PathBuf::from(payload.path.trim());
    if !path.is_dir() {
        return Err(AppError::NotFound(format!(
            "folder does not exist: {}",
            path.display()
        )));
    }
    let name = payload
        .name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| default_workspace_name(&path));

    init_workspace(&path, &name)?;
    let snapshot = core.open_workspace(&path)?;
    emit_opened(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn workspace_open(
    app: AppHandle,
    core: Core<'_>,
    payload: OpenWorkspacePayload,
) -> AppResult<WorkspaceSnapshot> {
    let path = PathBuf::from(payload.path.trim());
    let snapshot = core.open_workspace(&path)?;
    emit_opened(&app, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
pub async fn workspace_current(core: Core<'_>) -> AppResult<Option<WorkspaceSnapshot>> {
    if !core.workspace.is_open() {
        return Ok(None);
    }
    core.workspace.snapshot().map(Some)
}

#[tauri::command]
pub async fn workspace_close(app: AppHandle, core: Core<'_>) -> AppResult<()> {
    core.workspace.close();
    let _ = app.emit(WORKSPACE_CLOSED_EVENT, serde_json::json!({}));
    Ok(())
}

/// Re-scans the workspace (external edits, `git pull`, branch switch).
#[tauri::command]
pub async fn workspace_refresh(core: Core<'_>) -> AppResult<WorkspaceSnapshot> {
    core.workspace.refresh()?;
    core.workspace.snapshot()
}

#[tauri::command]
pub async fn workspace_update_settings(
    core: Core<'_>,
    payload: UpdateWorkspaceSettingsPayload,
) -> AppResult<WorkspaceSnapshot> {
    if let Some(name) = payload.name.as_deref() {
        thread_core::db::require_non_empty("workspace name", name)?;
    }
    core.workspace.update_config(|config| {
        if let Some(name) = payload.name.clone() {
            config.name = name;
        }
        if let Some(settings) = payload.settings.clone() {
            config.settings = settings;
        }
        if let Some(proxy) = payload.proxy.clone() {
            config.proxy = proxy;
        }
        if let Some(active) = payload.active_environment.clone() {
            config.active_environment = if active.trim().is_empty() {
                None
            } else {
                Some(active)
            };
        }
    })
}

#[tauri::command]
pub async fn workspace_search(core: Core<'_>, payload: SearchPayload) -> AppResult<Vec<SearchHit>> {
    let index = core.workspace.index()?;
    let limit = payload.limit.unwrap_or(50).clamp(1, 200);
    Ok(index.search(&payload.query, limit))
}

/// Records (or clears) the active environment in `thread.workspace.json`.
#[tauri::command]
pub async fn workspace_set_active_environment(
    core: Core<'_>,
    payload: ActiveEnvironmentPayload,
) -> AppResult<WorkspaceSnapshot> {
    let identifier = payload.path.as_deref();
    if let Some(value) = identifier.filter(|value| !value.trim().is_empty()) {
        let root = core.workspace.root()?;
        let path = ops::resolve_environment_rel(&root, value)
            .ok_or_else(|| AppError::NotFound(format!("environment not found: {value}")))?;
        ops::read_environment(&root, &path)?;
        return core.set_active_environment(Some(&path));
    }
    core.set_active_environment(None)
}

/// Creates a workspace-only backup under the chosen destination folder.
#[tauri::command]
pub async fn workspace_backup(core: Core<'_>, payload: BackupPayload) -> AppResult<BackupResult> {
    let root = core.workspace.root()?;
    let destination = PathBuf::from(payload.destination_parent.trim());
    if destination.as_os_str().is_empty() {
        return Err(AppError::Validation(
            "backup destination is required".into(),
        ));
    }
    let report = backup::backup_workspace(&root, &destination)?;
    Ok(BackupResult {
        path: report.path.to_string_lossy().into_owned(),
        file_count: report.file_count,
        total_bytes: report.total_bytes,
    })
}

/// Restores a valid backup as a new sibling workspace (never overwrites).
#[tauri::command]
pub async fn workspace_restore(
    app: AppHandle,
    core: Core<'_>,
    payload: RestorePayload,
) -> AppResult<RestoreResult> {
    let backup_path = PathBuf::from(payload.backup_path.trim());
    let destination = PathBuf::from(payload.destination_parent.trim());
    let report = backup::restore_workspace(&backup_path, &destination)?;
    let snapshot = core.open_workspace(&report.workspace_path)?;
    emit_opened(&app, &snapshot);
    Ok(RestoreResult {
        workspace_path: report.workspace_path.to_string_lossy().into_owned(),
        file_count: report.file_count,
        total_bytes: report.total_bytes,
    })
}
