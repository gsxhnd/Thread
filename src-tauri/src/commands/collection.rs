//! Collection (folder) commands, including import/export formats.

use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::State;
use thread_core::AppCore;
use thread_core::error::{AppError, AppResult};
use thread_core::workspace::formats::{AuthSpec, KeyValue, RequestFile};
use thread_core::workspace::{CollectionDetail, ops};
use thread_core::workspace::{har, openapi, postman};

use super::TrashResult;

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCollectionPayload {
    #[serde(default)]
    pub parent_path: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCollectionPayload {
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub auth: Option<AuthSpec>,
    #[serde(default)]
    pub headers: Option<Vec<KeyValue>>,
    #[serde(default)]
    pub pre_script: Option<String>,
    #[serde(default)]
    pub post_script: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionPathPayload {
    pub path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderPayload {
    pub collection_path: String,
    pub order: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTextPayload {
    #[serde(default)]
    pub parent_path: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    /// Absolute file path chosen with the open dialog; read on the Rust side.
    #[serde(default)]
    pub file_path: Option<String>,
}

fn import_source(payload: &ImportTextPayload, max_bytes: usize) -> AppResult<String> {
    if let Some(source) = payload.source.as_deref() {
        return Ok(source.to_string());
    }
    let path = payload
        .file_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| AppError::Validation("an import file or source text is required".into()))?;
    let metadata = std::fs::metadata(path)?;
    if metadata.len() > max_bytes as u64 {
        return Err(AppError::Validation(format!(
            "import file exceeds the {} MiB limit",
            max_bytes / (1024 * 1024)
        )));
    }
    std::fs::read_to_string(path).map_err(|error| AppError::Io(format!("{path}: {error}")))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCurlPayload {
    #[serde(default)]
    pub parent_path: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub command: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportCollectionPayload {
    pub path: String,
    /// Optional absolute output path chosen with the save dialog.
    #[serde(default)]
    pub destination: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub collection_path: String,
    pub request_count: usize,
    pub redacted_values: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: Option<String>,
    pub text: String,
}

impl From<postman::ImportReport> for ImportResult {
    fn from(report: postman::ImportReport) -> Self {
        Self {
            collection_path: report.collection_path,
            request_count: report.request_count,
            redacted_values: report.redacted_values,
        }
    }
}

fn write_export(text: String, destination: Option<String>) -> AppResult<ExportResult> {
    if let Some(destination) = destination.filter(|path| !path.trim().is_empty()) {
        let path = Path::new(destination.trim());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, &text)?;
        Ok(ExportResult {
            path: Some(path.to_string_lossy().into_owned()),
            text,
        })
    } else {
        Ok(ExportResult { path: None, text })
    }
}

#[tauri::command]
pub async fn collection_create(
    core: Core<'_>,
    payload: CreateCollectionPayload,
) -> AppResult<CollectionDetail> {
    let root = core.workspace.root()?;
    let (rel, _) = ops::create_collection(
        &root,
        payload.parent_path.as_deref(),
        &payload.name,
        payload.description,
    )?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::collection_detail(&root, &rel, Some(&index))
}

#[tauri::command]
pub async fn collection_get(
    core: Core<'_>,
    payload: CollectionPathPayload,
) -> AppResult<CollectionDetail> {
    let root = core.workspace.root()?;
    let index = core.workspace.index()?;
    ops::collection_detail(&root, &payload.path, Some(&index))
}

#[tauri::command]
pub async fn collection_update(
    core: Core<'_>,
    payload: UpdateCollectionPayload,
) -> AppResult<CollectionDetail> {
    let root = core.workspace.root()?;
    let meta = ops::update_collection(
        &root,
        &payload.path,
        payload.name.clone(),
        payload.description.clone(),
    )?;
    if payload.auth.is_some()
        || payload.headers.is_some()
        || payload.pre_script.is_some()
        || payload.post_script.is_some()
    {
        let mut updated = meta;
        if let Some(auth) = payload.auth {
            updated.auth = auth;
        }
        if let Some(headers) = payload.headers {
            updated.headers = headers;
        }
        if let Some(script) = payload.pre_script {
            updated.pre_script = script;
        }
        if let Some(script) = payload.post_script {
            updated.post_script = script;
        }
        let path = thread_core::workspace::layout::resolve_inside(&root, &payload.path)?
            .join(thread_core::workspace::layout::COLLECTION_FILE);
        thread_core::workspace::files::write_json(&path, &updated)?;
    }
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::collection_detail(&root, &payload.path, Some(&index))
}

#[tauri::command]
pub async fn collection_delete(
    core: Core<'_>,
    payload: CollectionPathPayload,
) -> AppResult<TrashResult> {
    let root = core.workspace.root()?;
    let trashed = ops::delete_collection(&root, &payload.path, &thread_core::db::trash_dir())?;
    core.workspace.refresh()?;
    Ok(TrashResult {
        trashed_path: trashed,
    })
}

#[tauri::command]
pub async fn collection_reorder_requests(core: Core<'_>, payload: ReorderPayload) -> AppResult<()> {
    let root = core.workspace.root()?;
    ops::set_request_order(&root, &payload.collection_path, &payload.order)?;
    core.workspace.refresh()?;
    Ok(())
}

#[tauri::command]
pub async fn collection_import_postman(
    core: Core<'_>,
    payload: ImportTextPayload,
) -> AppResult<ImportResult> {
    let root = core.workspace.root()?;
    let source = import_source(&payload, postman::MAX_COLLECTION_BYTES)?;
    let report = postman::import_collection(&root, payload.parent_path.as_deref(), &source)?;
    core.workspace.refresh()?;
    Ok(report.into())
}

#[tauri::command]
pub async fn collection_import_openapi(
    core: Core<'_>,
    payload: ImportTextPayload,
) -> AppResult<ImportResult> {
    let root = core.workspace.root()?;
    let source = import_source(&payload, openapi::MAX_OPENAPI_BYTES)?;
    let report = openapi::import_collection(&root, payload.parent_path.as_deref(), &source)?;
    core.workspace.refresh()?;
    Ok(report.into())
}

#[tauri::command]
pub async fn collection_import_har(
    core: Core<'_>,
    payload: ImportTextPayload,
) -> AppResult<ImportResult> {
    let root = core.workspace.root()?;
    let source = import_source(&payload, har::MAX_HAR_BYTES)?;
    let report = har::import_har(&root, payload.parent_path.as_deref(), &source)?;
    core.workspace.refresh()?;
    Ok(report.into())
}

#[tauri::command]
pub async fn collection_import_curl(
    core: Core<'_>,
    payload: ImportCurlPayload,
) -> AppResult<ImportResult> {
    let root = core.workspace.root()?;
    let document = crate::curl::parse_command(&payload.command)?;
    let name = payload
        .name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Imported cURL".to_string());
    let (collection_rel, _) =
        ops::create_collection(&root, payload.parent_path.as_deref(), &name, None)?;

    let (request_rel, _) = ops::create_request(&root, &collection_rel, &name, "http")?;
    let mut value = serde_json::to_value(RequestFile::Http(document))?;
    if let Some(object) = value.as_object_mut() {
        object.insert("name".into(), serde_json::Value::from(name));
    }
    ops::update_request_document(&root, &request_rel, value)?;
    core.workspace.refresh()?;
    let index = core.workspace.index()?;
    ops::request_detail(&root, Some(&index), &request_rel)?;
    Ok(ImportResult {
        collection_path: collection_rel,
        request_count: 1,
        redacted_values: 0,
    })
}

#[tauri::command]
pub async fn collection_export_postman(
    core: Core<'_>,
    payload: ExportCollectionPayload,
) -> AppResult<ExportResult> {
    let root = core.workspace.root()?;
    let text = postman::export_collection(&root, &payload.path)?;
    write_export(text, payload.destination)
}

#[tauri::command]
pub async fn collection_export_openapi(
    core: Core<'_>,
    payload: ExportCollectionPayload,
) -> AppResult<ExportResult> {
    let root = core.workspace.root()?;
    let text = openapi::export_collection(&root, &payload.path)?;
    write_export(text, payload.destination)
}

#[allow(dead_code)]
fn require_non_empty(label: &str, value: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(AppError::Validation(format!("{label} is required")));
    }
    Ok(())
}
