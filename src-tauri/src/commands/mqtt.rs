//! MQTT commands. Messages and status are emitted as `mqtt://message` and
//! `mqtt://status`.

use std::sync::Arc;

use serde::Deserialize;
use tauri::{AppHandle, Emitter, State};
use thread_core::AppCore;
use thread_core::error::{AppError, AppResult};
use thread_core::services::mqtt::{self, MqttConnect, MqttSink};
use thread_core::services::variables::substitute;
use thread_core::workspace::formats::MqttSubscription;

use super::context;

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttConnectPayload {
    #[serde(default, alias = "url")]
    pub broker_url: String,
    #[serde(default)]
    pub tls_enabled: bool,
    #[serde(default = "default_client_id")]
    pub client_id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default = "default_keep_alive")]
    pub keep_alive_secs: u16,
    #[serde(default = "default_true")]
    pub clean_session: bool,
    #[serde(default = "default_protocol_level")]
    pub protocol_level: u8,
    #[serde(default)]
    pub subscriptions: Vec<MqttSubscription>,
    #[serde(default)]
    pub environment_path: Option<String>,
    #[serde(default)]
    pub collection_path: Option<String>,
}

fn default_client_id() -> String {
    format!("thread-{}", uuid_like())
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{:x}", nanos)
}

fn default_keep_alive() -> u16 {
    60
}

fn default_true() -> bool {
    true
}

fn default_protocol_level() -> u8 {
    4
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttSubscribePayload {
    pub connection_id: String,
    pub topic: String,
    #[serde(default)]
    pub qos: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttPublishPayload {
    pub connection_id: String,
    pub topic: String,
    pub payload: String,
    #[serde(default)]
    pub qos: u8,
    #[serde(default)]
    pub retain: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttDisconnectPayload {
    pub connection_id: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttConnected {
    pub connection_id: String,
}

fn required(
    text: &str,
    variables: &std::collections::BTreeMap<String, String>,
) -> AppResult<String> {
    let mut missing = Vec::new();
    let resolved = substitute(text, variables, &mut missing);
    if missing.is_empty() {
        Ok(resolved)
    } else {
        Err(AppError::Validation(format!(
            "unresolved variables: {}",
            missing.join(", ")
        )))
    }
}

#[tauri::command]
pub async fn mqtt_connect(
    app: AppHandle,
    core: Core<'_>,
    payload: MqttConnectPayload,
) -> AppResult<MqttConnected> {
    let call = context::prepare(
        &core,
        None,
        payload.environment_path.as_deref(),
        payload.collection_path.as_deref(),
    )?;
    let broker_url = required(&payload.broker_url, &call.variables)?;
    let client_id = required(&payload.client_id, &call.variables)?;
    let username = required(&payload.username, &call.variables)?;
    let password = required(&payload.password, &call.variables)?;
    let mut subscriptions = Vec::new();
    for subscription in payload.subscriptions {
        subscriptions.push((
            required(&subscription.topic, &call.variables)?,
            subscription.qos,
        ));
    }

    let message_app = app.clone();
    let status_app = app.clone();
    let id = core.mqtt.connect(
        MqttConnect {
            broker_url,
            tls: payload.tls_enabled,
            verify_ssl: call.verify_ssl,
            client_id,
            username,
            password,
            keep_alive: payload.keep_alive_secs,
            clean_session: payload.clean_session,
            protocol_level: payload.protocol_level,
            subscriptions,
        },
        MqttSink::new(
            move |event| {
                let _ = message_app.emit("mqtt://message", &event);
            },
            move |event| {
                let _ = status_app.emit("mqtt://status", &event);
            },
        ),
    )?;
    Ok(MqttConnected { connection_id: id })
}

#[tauri::command]
pub async fn mqtt_subscribe(core: Core<'_>, payload: MqttSubscribePayload) -> AppResult<()> {
    core.mqtt
        .subscribe(&payload.connection_id, &payload.topic, payload.qos)
}

#[tauri::command]
pub async fn mqtt_unsubscribe(core: Core<'_>, payload: MqttSubscribePayload) -> AppResult<()> {
    core.mqtt
        .unsubscribe(&payload.connection_id, &payload.topic)
}

#[tauri::command]
pub async fn mqtt_publish(core: Core<'_>, payload: MqttPublishPayload) -> AppResult<()> {
    core.mqtt.publish(
        &payload.connection_id,
        &payload.topic,
        payload.payload.into_bytes(),
        payload.qos,
        payload.retain,
    )
}

#[tauri::command]
pub async fn mqtt_disconnect(core: Core<'_>, payload: MqttDisconnectPayload) -> AppResult<()> {
    core.mqtt.disconnect(&payload.connection_id);
    Ok(())
}

#[tauri::command]
pub async fn mqtt_list_connections(core: Core<'_>) -> AppResult<Vec<mqtt::MqttConnectionInfo>> {
    Ok(core.mqtt.list())
}
