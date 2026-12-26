//! MQTT client sessions on top of the in-tree `mqtt_codec` crate.
//!
//! Each connection is a tokio task. The codec only frames packets; this module
//! owns the socket (TCP, TLS, or WebSocket), keep-alive, and the QoS 1/2
//! handshake. Unacknowledged publishes are not retried after a disconnect.
#![deny(missing_docs)]

mod packets;
#[cfg(test)]
mod tests;
mod transport;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use serde::Serialize;
use tokio::sync::mpsc;

use zerda_net::error::{AppError, AppResult};
use zerda_net::{lock, new_id, now_ms};

use transport::{Endpoint, Reader, Writer};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// 连接 MQTT 代理所需的传输、认证和会话参数。
#[derive(Debug, Clone)]
pub struct MqttConnect {
    /// 支持 MQTT、MQTTS、WS 和 WSS 地址。
    pub broker_url: String,
    /// Upgrade `mqtt://` / `tcp://` / `ws://` to TLS. `mqtts://` and `wss://` are always TLS.
    pub tls: bool,
    /// 客户端标识，持久会话必须提供。
    pub client_id: String,
    /// 用户名，留空时从地址读取。
    pub username: String,
    /// 密码，提供密码时必须同时提供用户名。
    pub password: String,
    /// 保活秒数，服务端可通过 MQTT 5.0 的连接确认覆盖。
    pub keep_alive: u16,
    /// 是否在连接时请求全新会话。
    pub clean_session: bool,
    /// `4` is MQTT 3.1.1, `5` is MQTT 5.0.
    pub protocol_level: u8,
    /// 连接成功后自动订阅的主题过滤器和 QoS。
    pub subscriptions: Vec<(String, u8)>,
}

/// 连接任务按队列顺序处理的操作。
#[derive(Debug, Clone)]
pub enum MqttCommand {
    /// 订阅匹配过滤器的消息。
    Subscribe {
        /// 允许通配符的主题过滤器。
        topic: String,
        /// 请求的最大 QoS，取值 0–2。
        qos: u8,
    },
    /// 取消指定过滤器的订阅。
    Unsubscribe {
        /// 订阅时使用的主题过滤器。
        topic: String,
    },
    /// 向指定主题发布消息。
    Publish {
        /// 不含通配符的主题名。
        topic: String,
        /// 发送的原始字节。
        payload: Vec<u8>,
        /// 发布的 QoS，取值 0–2。
        qos: u8,
        /// 是否设置保留标志。
        retain: bool,
    },
    /// 请求断开会话。
    Disconnect,
}

/// 一条收发的 MQTT 发布消息。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttMessageEvent {
    /// 产生此记录的连接标识。
    pub connection_id: String,
    /// 接收为 `in`，发送为 `out`。
    pub direction: String,
    /// 实际发布的主题名。
    pub topic: String,
    /// UTF-8 内容，无法解码时为 `base64:` 前缀加编码后的数据。
    pub payload: String,
    /// 消息的服务质量等级。
    pub qos: u8,
    /// 发布报文的保留标志。
    pub retain: bool,
    /// Unix 时间戳（毫秒）。
    pub timestamp: i64,
}

/// 连接状态或订阅结果通知。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttStatusEvent {
    /// 通知所属的连接标识。
    pub connection_id: String,
    /// 会话状态，`open` 表示已收到成功的 CONNACK。
    pub status: String,
    /// 订阅主题、关闭原因或错误详情。
    pub reason: Option<String>,
}

/// 当前登记的 MQTT 连接快照。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttConnectionInfo {
    /// 用于后续会话操作的标识。
    pub connection_id: String,
    /// 连接时的原始地址，可能含有凭据。
    pub broker_url: String,
}

/// 由会话任务调用的消息和状态接收器。
#[derive(Clone)]
pub struct MqttSink {
    message: Arc<dyn Fn(MqttMessageEvent) + Send + Sync>,
    status: Arc<dyn Fn(MqttStatusEvent) + Send + Sync>,
}

impl MqttSink {
    /// 分别注册发布消息和状态变化回调。
    pub fn new(
        message: impl Fn(MqttMessageEvent) + Send + Sync + 'static,
        status: impl Fn(MqttStatusEvent) + Send + Sync + 'static,
    ) -> Self {
        Self {
            message: Arc::new(message),
            status: Arc::new(status),
        }
    }
}

struct LiveSession {
    broker_url: String,
    outgoing: mpsc::UnboundedSender<MqttCommand>,
    abort: tokio::task::AbortHandle,
}

/// Active MQTT sessions. Dropping the registry aborts every task.
#[derive(Default)]
pub struct MqttRegistry {
    live: Mutex<std::collections::BTreeMap<String, LiveSession>>,
}

impl MqttRegistry {
    /// 创建一个空的会话登记表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 校验参数后在当前 Tokio 运行时启动会话并返回标识，连接结果通过 `sink` 通知。
    pub fn connect(self: &Arc<Self>, mut config: MqttConnect, sink: MqttSink) -> AppResult<String> {
        let endpoint = normalize_connect(&mut config)?;
        let id = new_id();
        let (tx, rx) = mpsc::unbounded_channel();
        let broker_url = config.broker_url.clone();
        let id_task = id.clone();
        let registry = Arc::downgrade(self);
        let mut sessions = lock(&self.live);
        let handle = tokio::spawn(async move {
            emit_status(&sink, &id_task, "connecting", None);
            match run_connection(&id_task, config, endpoint, rx, &sink).await {
                Ok(reason) => emit_status(&sink, &id_task, "closed", reason),
                Err(error) => emit_status(&sink, &id_task, "error", Some(error.to_string())),
            }
            if let Some(registry) = registry.upgrade() {
                lock(&registry.live).remove(&id_task);
            }
        });
        sessions.insert(
            id.clone(),
            LiveSession {
                broker_url,
                outgoing: tx,
                abort: handle.abort_handle(),
            },
        );
        Ok(id)
    }

    /// 将订阅请求加入队列，不等待服务端确认。
    pub fn subscribe(&self, id: &str, topic: &str, qos: u8) -> AppResult<()> {
        check_filter(topic)?;
        check_qos(qos)?;
        self.command(
            id,
            MqttCommand::Subscribe {
                topic: topic.to_string(),
                qos,
            },
        )
    }

    /// 将取消订阅请求加入队列。
    pub fn unsubscribe(&self, id: &str, topic: &str) -> AppResult<()> {
        check_filter(topic)?;
        self.command(
            id,
            MqttCommand::Unsubscribe {
                topic: topic.to_string(),
            },
        )
    }

    /// 校验主题名和 QoS 后将原始消息加入发送队列。
    pub fn publish(
        &self,
        id: &str,
        topic: &str,
        payload: Vec<u8>,
        qos: u8,
        retain: bool,
    ) -> AppResult<()> {
        check_publish_topic(topic)?;
        check_qos(qos)?;
        self.command(
            id,
            MqttCommand::Publish {
                topic: topic.to_string(),
                payload,
                qos,
                retain,
            },
        )
    }

    /// 移除连接并中止任务；连接不存在时返回 `false`。
    pub fn disconnect(&self, id: &str) -> bool {
        let Some(session) = lock(&self.live).remove(id) else {
            return false;
        };
        let _ = session.outgoing.send(MqttCommand::Disconnect);
        true
    }

    /// 列出已登记的连接，包括仍在握手的任务。
    pub fn list(&self) -> Vec<MqttConnectionInfo> {
        lock(&self.live)
            .iter()
            .map(|(id, session)| MqttConnectionInfo {
                connection_id: id.clone(),
                broker_url: session.broker_url.clone(),
            })
            .collect()
    }

    fn command(&self, id: &str, command: MqttCommand) -> AppResult<()> {
        let live = lock(&self.live);
        let Some(session) = live.get(id) else {
            return Err(AppError::NotFound(format!("mqtt not connected: {id}")));
        };
        session
            .outgoing
            .send(command)
            .map_err(|_| AppError::Network("mqtt connection is closed".into()))
    }
}

impl Drop for MqttRegistry {
    fn drop(&mut self) {
        for session in lock(&self.live).values() {
            session.abort.abort();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Version {
    V4,
    V5,
}

struct PacketIds {
    next: u16,
}

impl PacketIds {
    fn new() -> Self {
        Self { next: 1 }
    }

    fn alloc(&mut self) -> u16 {
        let id = self.next;
        self.next = if self.next == u16::MAX {
            1
        } else {
            self.next + 1
        };
        id
    }
}

struct ConnAckInfo {
    ok: bool,
    reason: String,
    server_keep_alive: Option<u16>,
    max_packet_size: Option<u32>,
}

struct Published {
    topic: String,
    payload: Bytes,
    qos: u8,
    retain: bool,
    packet_id: Option<u16>,
}

struct AckInfo {
    packet_id: u16,
    ok: bool,
    detail: String,
}

enum Incoming {
    ConnAck(ConnAckInfo),
    Publish(Published),
    PubAck(u16),
    PubRec(u16),
    PubRel(u16),
    PubComp(u16),
    SubAck(AckInfo),
    UnsubAck(u16),
    PingResp,
    Disconnect(String),
    Auth,
}

fn normalize_connect(config: &mut MqttConnect) -> AppResult<Endpoint> {
    let mut endpoint = transport::parse_broker(&config.broker_url, config.tls)?;
    if config.username.trim().is_empty() {
        config.username = std::mem::take(&mut endpoint.username);
    }
    if config.password.is_empty() {
        config.password = std::mem::take(&mut endpoint.password);
    }
    config.client_id = config.client_id.trim().to_string();
    config.username = config.username.trim().to_string();
    if !config.password.is_empty() && config.username.is_empty() {
        return Err(AppError::Validation(
            "mqtt password requires a username".into(),
        ));
    }
    if config.client_id.is_empty() && !config.clean_session {
        return Err(AppError::Validation(
            "a persistent session needs a client id".into(),
        ));
    }
    match config.protocol_level {
        4 | 5 => {}
        other => {
            return Err(AppError::Validation(format!(
                "mqtt protocol level must be 4 or 5, got {other}"
            )));
        }
    }
    for (topic, qos) in &config.subscriptions {
        if topic.trim().is_empty() {
            continue;
        }
        check_filter(topic)?;
        check_qos(*qos)?;
    }
    Ok(endpoint)
}

/// 写入端和报文编号在整个连接期间共用，读取端独立等候网络数据。
struct Session {
    writer: Writer,
    version: Version,
    max_packet: u32,
    ids: PacketIds,
    pending_sub: HashMap<u16, String>,
}

async fn run_connection(
    id: &str,
    config: MqttConnect,
    endpoint: Endpoint,
    mut outgoing: mpsc::UnboundedReceiver<MqttCommand>,
    sink: &MqttSink,
) -> AppResult<Option<String>> {
    let version = if config.protocol_level == 5 {
        Version::V5
    } else {
        Version::V4
    };
    let (mut reader, writer) = transport::connect_link(&endpoint).await?;
    let mut session = Session {
        writer,
        version,
        max_packet: 0,
        ids: PacketIds::new(),
        pending_sub: HashMap::new(),
    };
    let mut buf = BytesMut::new();
    session.send_connect(&config).await?;
    let first = tokio::time::timeout(
        CONNECT_TIMEOUT,
        next_incoming(&mut reader, version, 0, &mut buf),
    )
    .await
    .map_err(|_| AppError::Timeout("等待 CONNACK 超时".into()))??;
    let Incoming::ConnAck(connack) = first else {
        return Err(AppError::Network("服务端未返回 CONNACK".into()));
    };
    if !connack.ok {
        return Err(AppError::Network(connack.reason));
    }
    session.max_packet = connack.max_packet_size.unwrap_or_default();
    let keep_alive = connack.server_keep_alive.unwrap_or(config.keep_alive);
    emit_status(sink, id, "open", None);
    for (topic, qos) in config.subscriptions {
        let topic = topic.trim();
        if !topic.is_empty()
            && let Err(error) = session.send_subscribe(topic, qos).await
        {
            emit_status(sink, id, "rejected", Some(format!("{topic}: {error}")));
        }
    }

    let mut ping = tokio::time::interval(ping_period(keep_alive));
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ping.tick().await;
    loop {
        tokio::select! {
            command = outgoing.recv() => {
                let result = match command.unwrap_or(MqttCommand::Disconnect) {
                    MqttCommand::Subscribe { topic, qos } => session.send_subscribe(&topic, qos).await,
                    MqttCommand::Unsubscribe { topic } => session.send_unsubscribe(&topic).await,
                    MqttCommand::Publish { topic, payload, qos, retain } => {
                        session.send_publish(id, sink, &topic, payload, qos, retain).await
                    }
                    MqttCommand::Disconnect => {
                        let _ = session.send_disconnect().await;
                        return Ok(None);
                    }
                };
                if let Err(error) = result {
                    emit_status(sink, id, "rejected", Some(error.to_string()));
                }
            }
            packet = next_incoming(&mut reader, version, session.max_packet, &mut buf) => {
                if let Some(reason) = session.on_packet(id, sink, packet?).await? {
                    return Ok((!reason.is_empty()).then_some(reason));
                }
            }
            _ = ping.tick(), if keep_alive > 0 => session.send_ping().await?,
        }
    }
}

async fn next_incoming(
    reader: &mut Reader,
    version: Version,
    max_packet: u32,
    buf: &mut BytesMut,
) -> AppResult<Incoming> {
    loop {
        if let Some(packet) = packets::decode_one(version, max_packet, buf)? {
            return Ok(packet);
        }
        let n = transport::read_some(reader, buf).await?;
        if n == 0 {
            return Err(AppError::Network("mqtt connection closed".into()));
        }
    }
}

fn check_qos(qos: u8) -> AppResult<()> {
    if qos > 2 {
        Err(AppError::Validation("qos must be 0, 1, or 2".into()))
    } else {
        Ok(())
    }
}

fn check_filter(topic: &str) -> AppResult<()> {
    if topic.trim().is_empty() || topic.contains('\0') {
        Err(AppError::Validation("topic filter is required".into()))
    } else {
        Ok(())
    }
}

fn check_publish_topic(topic: &str) -> AppResult<()> {
    if topic.is_empty() || topic.contains('\0') || topic.contains('+') || topic.contains('#') {
        Err(AppError::Validation(
            "publish topic must be a non-empty name without wildcards".into(),
        ))
    } else {
        Ok(())
    }
}

fn ping_period(keep_alive: u16) -> Duration {
    if keep_alive == 0 {
        Duration::from_secs(3600)
    } else {
        Duration::from_secs((u64::from(keep_alive) * 3 / 4).max(1))
    }
}

fn payload_text(bytes: &[u8]) -> String {
    use base64::Engine;
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => {
            format!(
                "base64:{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        }
    }
}

fn emit_message(
    sink: &MqttSink,
    id: &str,
    direction: &str,
    topic: &str,
    payload: &[u8],
    qos: u8,
    retain: bool,
) {
    (sink.message)(MqttMessageEvent {
        connection_id: id.to_string(),
        direction: direction.to_string(),
        topic: topic.to_string(),
        payload: payload_text(payload),
        qos,
        retain,
        timestamp: now_ms(),
    });
}

fn emit_status(sink: &MqttSink, id: &str, status: &str, reason: Option<String>) {
    (sink.status)(MqttStatusEvent {
        connection_id: id.to_string(),
        status: status.to_string(),
        reason,
    });
}
