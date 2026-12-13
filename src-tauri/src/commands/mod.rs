//! Tauri command handlers, grouped by feature area.
//!
//! 约定（见 docs/04.ipc-api.md §1）：每个 command 接收单个 `payload` 对象，
//! 字段使用小驼峰；command 只做校验与编排，实际逻辑落在 `thread-core`。

pub mod collection;
pub mod config;
pub mod context;
pub mod environment;
pub mod graphql;
pub mod grpc;
pub mod history;
pub mod http;
pub mod mqtt;
pub mod proxy;
pub mod request;
pub mod websocket;
pub mod window;
pub mod workspace;

use serde::Serialize;

/// Result of moving a workspace file into the local trash directory.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashResult {
    pub trashed_path: String,
}
