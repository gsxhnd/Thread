//! Request CRUD commands.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use tauri::State;
use thread_core::AppCore;
use thread_core::error::AppResult;
use thread_core::workspace::{RequestDetail, ops};

use super::TrashResult;

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestPathPayload {
    pub path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRequestPayload {
    pub collection_path: String,
    pub name: String,
    pub protocol: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameRequestPayload {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRequestConfigPayload {
    pub path: String,
    /// Full protocol document (protocol + name + protocol fields).
    pub document: Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateRequestPayload {
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveRequestPayload {
    pub path: String,
    /// Destination collection path; empty means the workspace root.
    pub collection_path: String,
}

#[tauri::command]
pub async fn request_create(
    core: Core<'_>,
    payload: CreateRequestPayload,
) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    let (rel, _) = ops::create_request(
        &root,
        &payload.collection_path,
        &payload.name,
        &payload.protocol,
    )?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &rel)
}

#[tauri::command]
pub async fn request_get(core: Core<'_>, payload: RequestPathPayload) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &payload.path)
}

#[tauri::command]
pub async fn request_update(
    core: Core<'_>,
    payload: RenameRequestPayload,
) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    ops::rename_request(&root, &payload.path, &payload.name)?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &payload.path)
}

/// Writes the protocol document back to the workspace file (atomic write).
#[tauri::command]
pub async fn request_update_config(
    core: Core<'_>,
    payload: UpdateRequestConfigPayload,
) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    ops::update_request_document(&root, &payload.path, payload.document)?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &payload.path)
}

#[tauri::command]
pub async fn request_delete(core: Core<'_>, payload: RequestPathPayload) -> AppResult<TrashResult> {
    let root = core.workspace.root()?;
    let trashed = ops::delete_request(&root, &payload.path, &thread_core::db::trash_dir())?;
    core.workspace.refresh()?;
    Ok(TrashResult {
        trashed_path: trashed,
    })
}

#[tauri::command]
pub async fn request_duplicate(
    core: Core<'_>,
    payload: DuplicateRequestPayload,
) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    let (rel, _) = ops::duplicate_request(&root, &payload.path, payload.name)?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &rel)
}

#[tauri::command]
pub async fn request_move(core: Core<'_>, payload: MoveRequestPayload) -> AppResult<RequestDetail> {
    let root = core.workspace.root()?;
    let rel = ops::move_request_file(&root, &payload.path, &payload.collection_path)?;
    let _ = thread_core::services::history::retarget_request(
        &core.db,
        &root.to_string_lossy(),
        &payload.path,
        &rel,
    );
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &rel)
}
