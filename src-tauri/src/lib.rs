//! Thread / 灰线 —— Tauri v2 application entry point.
//!
//! `thread-core` owns every piece of shared state (workspace files, SQLite,
//! protocol clients, capture proxy). This crate only bridges that layer to the
//! React frontend: commands validate IPC payloads and Tauri events carry
//! proxy traffic, workspace changes and live protocol frames.

mod commands;
mod curl;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager};
use thread_core::AppCore;
use thread_core::ProxyEvent;

/// How often the proxy event queue is drained into Tauri events.
const PROXY_EVENT_POLL: Duration = Duration::from_millis(120);

/// Applies the translucent vibrancy material to a macOS window.
#[cfg(target_os = "macos")]
pub(crate) fn apply_macos_window_effects(window: &tauri::WebviewWindow) {
    use tauri::window::{Effect, EffectState, EffectsBuilder};

    let _ = window.set_effects(Some(
        EffectsBuilder::new()
            .effect(Effect::WindowBackground)
            .state(EffectState::Active)
            .radius(10.0)
            .build(),
    ));
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn apply_macos_window_effects(_window: &tauri::WebviewWindow) {}

/// Drains proxy events from `thread-core` and forwards them as Tauri events.
fn spawn_proxy_event_bridge(app: tauri::AppHandle, core: Arc<AppCore>) {
    std::thread::spawn(move || {
        loop {
            for event in core.take_proxy_events() {
                match event {
                    ProxyEvent::Entry(entry) => {
                        let _ = app.emit("proxy://entry", &entry);
                    }
                    ProxyEvent::Status(status) => {
                        let _ = app.emit("proxy://status", &status);
                    }
                }
            }
            std::thread::sleep(PROXY_EVENT_POLL);
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    thread_core::init_tracing();
    tracing::info!("starting Thread");

    let core = match AppCore::new() {
        Ok(core) => Arc::new(core),
        Err(error) => {
            tracing::error!(%error, "failed to initialize core");
            eprintln!("thread: failed to initialize core: {error}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(core.clone())
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            if let Some(window) = app.get_webview_window("main") {
                apply_macos_window_effects(&window);
            }

            // Settings is a standalone window declared as hidden in tauri.conf.json.
            // Hide-on-close keeps it alive so reopening is instant.
            commands::window::configure_settings_window(app.handle());

            // Re-open the workspace that was active when the app last exited.
            if let Some(index) = core.reopen_last_workspace() {
                let _ = app.emit(
                    "workspace://opened",
                    serde_json::json!({
                        "path": index.root,
                        "name": index.name,
                    }),
                );
            }

            // External edits / `git pull` / branch switches: poll the workspace
            // fingerprint and notify the frontend when the index actually changed.
            let watcher_app = app.handle().clone();
            core.watch_workspace(move |index| {
                let _ = watcher_app.emit(
                    "workspace://changed",
                    serde_json::json!({
                        "reason": thread_core::workspace::watcher::REASON_EXTERNAL_CHANGE,
                        "requestCount": index.request_count,
                        "collectionCount": index.collection_count,
                        "digest": index.digest,
                    }),
                );
            });

            spawn_proxy_event_bridge(app.handle().clone(), core.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // App / configuration
            commands::config::app_paths,
            commands::window::settings_window_open,
            commands::config::recent_workspaces,
            commands::config::app_settings_get,
            commands::config::app_settings_set,
            commands::config::session_get,
            commands::config::session_forget_workspace,
            commands::config::get_config_load_warnings,
            commands::config::load_config_sections,
            commands::config::set_config_section,
            commands::config::get_config_section,
            commands::config::proxy_settings_get,
            commands::config::proxy_settings_set,
            // Workspace
            commands::workspace::workspace_create,
            commands::workspace::workspace_init,
            commands::workspace::workspace_open,
            commands::workspace::workspace_current,
            commands::workspace::workspace_close,
            commands::workspace::workspace_refresh,
            commands::workspace::workspace_update_settings,
            commands::workspace::workspace_search,
            commands::workspace::workspace_set_active_environment,
            commands::workspace::workspace_backup,
            commands::workspace::workspace_restore,
            // Collection
            commands::collection::collection_create,
            commands::collection::collection_get,
            commands::collection::collection_update,
            commands::collection::collection_delete,
            commands::collection::collection_reorder_requests,
            commands::collection::collection_import_postman,
            commands::collection::collection_import_openapi,
            commands::collection::collection_import_har,
            commands::collection::collection_import_curl,
            commands::collection::collection_export_postman,
            commands::collection::collection_export_openapi,
            // Request
            commands::request::request_create,
            commands::request::request_get,
            commands::request::request_update,
            commands::request::request_update_config,
            commands::request::request_delete,
            commands::request::request_duplicate,
            commands::request::request_move,
            // Environment
            commands::environment::environment_list,
            commands::environment::environment_get,
            commands::environment::environment_create,
            commands::environment::environment_update,
            commands::environment::environment_delete,
            commands::environment::environment_activate,
            commands::environment::env_variable_set,
            commands::environment::env_variable_rename,
            commands::environment::env_variable_delete,
            commands::environment::env_variable_reveal,
            commands::environment::variables_preview,
            // HTTP
            commands::http::http_send,
            commands::http::http_cancel,
            commands::http::http_active_tasks,
            commands::http::http_codegen,
            commands::http::http_export_curl,
            // GraphQL
            commands::graphql::graphql_send,
            commands::graphql::graphql_introspect,
            commands::graphql::graphql_subscribe,
            commands::graphql::graphql_unsubscribe,
            commands::graphql::graphql_schema_from_introspection,
            commands::graphql::graphql_complete_fields,
            // WebSocket
            commands::websocket::ws_connect,
            commands::websocket::ws_send,
            commands::websocket::ws_disconnect,
            commands::websocket::ws_list_connections,
            // gRPC
            commands::grpc::grpc_load_proto,
            commands::grpc::grpc_reflect,
            commands::grpc::grpc_invoke,
            commands::grpc::grpc_open_stream,
            commands::grpc::grpc_stream_send,
            commands::grpc::grpc_stream_close,
            commands::grpc::grpc_cancel_stream,
            // MQTT
            commands::mqtt::mqtt_connect,
            commands::mqtt::mqtt_subscribe,
            commands::mqtt::mqtt_unsubscribe,
            commands::mqtt::mqtt_publish,
            commands::mqtt::mqtt_disconnect,
            commands::mqtt::mqtt_list_connections,
            // History
            commands::history::history_list,
            commands::history::history_get,
            commands::history::history_delete,
            commands::history::history_clear,
            commands::history::history_clear_for_request,
            commands::history::history_for_request,
            commands::history::history_latest_for_request,
            commands::history::history_save_to_collection,
            commands::history::history_export_har,
            // Capture proxy / certificates
            commands::proxy::proxy_status,
            commands::proxy::proxy_start,
            commands::proxy::proxy_stop,
            commands::proxy::proxy_pause,
            commands::proxy::proxy_entries,
            commands::proxy::proxy_entry,
            commands::proxy::proxy_clear,
            commands::proxy::proxy_sessions,
            commands::proxy::proxy_delete_session,
            commands::proxy::certificate_info,
            commands::proxy::certificate_export,
            commands::proxy::certificate_regenerate,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
