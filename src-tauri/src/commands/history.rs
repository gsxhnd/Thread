//! Request history commands (local data, never committed to Git).

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use tauri::State;
use thread_core::AppCore;
use thread_core::error::AppResult;
use thread_core::services::history::{self, HistoryDetail, HistoryPage, HistorySummary};
use thread_core::workspace::{RequestDetail, har, ops};

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListHistoryPayload {
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryIdPayload {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearHistoryPayload {
    #[serde(default)]
    pub before_timestamp: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveHistoryPayload {
    pub id: String,
    pub collection_path: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestHistoryPayload {
    pub request_path: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportHarPayload {
    pub ids: Vec<String>,
    /// Optional absolute output path chosen with the save dialog.
    #[serde(default)]
    pub destination: Option<String>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearHistoryResult {
    pub deleted_count: i64,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportHarResult {
    pub path: Option<String>,
    pub text: String,
}

#[tauri::command]
pub async fn history_list(core: Core<'_>, payload: ListHistoryPayload) -> AppResult<HistoryPage> {
    let root = core.workspace.root()?;
    history::list(
        &core.db,
        &root.to_string_lossy(),
        payload.protocol.as_deref(),
        payload.limit.unwrap_or(50),
        payload.offset.unwrap_or(0),
    )
}

#[tauri::command]
pub async fn history_get(core: Core<'_>, payload: HistoryIdPayload) -> AppResult<HistoryDetail> {
    history::get(&core.db, &payload.id)
}

#[tauri::command]
pub async fn history_delete(core: Core<'_>, payload: HistoryIdPayload) -> AppResult<()> {
    history::delete(&core.db, &payload.id)?;
    Ok(())
}

#[tauri::command]
pub async fn history_clear(
    core: Core<'_>,
    payload: ClearHistoryPayload,
) -> AppResult<ClearHistoryResult> {
    let root = core.workspace.root()?;
    let deleted_count =
        history::clear(&core.db, &root.to_string_lossy(), payload.before_timestamp)?;
    Ok(ClearHistoryResult { deleted_count })
}

#[tauri::command]
pub async fn history_for_request(
    core: Core<'_>,
    payload: RequestHistoryPayload,
) -> AppResult<Vec<HistorySummary>> {
    let root = core.workspace.root()?;
    history::list_for_request(
        &core.db,
        &root.to_string_lossy(),
        &payload.request_path,
        payload.limit.unwrap_or(100),
    )
}

#[tauri::command]
pub async fn history_latest_for_request(
    core: Core<'_>,
    payload: RequestHistoryPayload,
) -> AppResult<Option<HistoryDetail>> {
    let root = core.workspace.root()?;
    history::latest_for_request(&core.db, &root.to_string_lossy(), &payload.request_path)
}

#[tauri::command]
pub async fn history_clear_for_request(
    core: Core<'_>,
    payload: RequestHistoryPayload,
) -> AppResult<ClearHistoryResult> {
    let root = core.workspace.root()?;
    let deleted_count =
        history::clear_for_request(&core.db, &root.to_string_lossy(), &payload.request_path)?;
    Ok(ClearHistoryResult { deleted_count })
}

/// Re-creates a workspace request file from a history snapshot.
#[tauri::command]
pub async fn history_save_to_collection(
    core: Core<'_>,
    payload: SaveHistoryPayload,
) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    let detail = history::get(&core.db, &payload.id)?;

    let snapshot = detail.request_snapshot;
    let protocol = snapshot
        .get("protocol")
        .and_then(|value| value.as_str())
        .unwrap_or("http")
        .to_string();
    let name = payload
        .name
        .or_else(|| {
            snapshot
                .get("name")
                .and_then(|value| value.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Restored request".to_string());

    let (rel, _) = ops::create_request(&root, &payload.collection_path, &name, &protocol)?;

    if let Some(document) = snapshot.get("document") {
        let mut document = document.clone();
        if let Some(object) = document.as_object_mut() {
            object.insert("name".into(), serde_json::Value::from(name.clone()));
        }
        ops::update_request_document(&root, &rel, document)?;
    }

    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &rel)
}

/// Exports selected local history entries as a HAR 1.2 archive.
#[tauri::command]
pub async fn history_export_har(
    core: Core<'_>,
    payload: ExportHarPayload,
) -> AppResult<ExportHarResult> {
    let mut details = Vec::with_capacity(payload.ids.len());
    for id in &payload.ids {
        details.push(history::get(&core.db, id)?);
    }
    let text = har::export_history(&details)?;

    if let Some(destination) = payload.destination.filter(|path| !path.trim().is_empty()) {
        let path = Path::new(destination.trim());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &text)?;
        return Ok(ExportHarResult {
            path: Some(path.to_string_lossy().into_owned()),
            text,
        });
    }
    Ok(ExportHarResult { path: None, text })
}
