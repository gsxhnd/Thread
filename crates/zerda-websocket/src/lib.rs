//! WebSocket sessions with text and binary frames, status callbacks and reconnects.
#![deny(missing_docs)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

use zerda_net::error::{AppError, AppResult};
use zerda_net::{lock, new_id, now_ms};

const MAX_RECONNECTS: u32 = 3;

/// 初次连接和重连时使用的握手参数。
#[derive(Debug, Clone)]
pub struct WsConnect {
    /// `ws://` 或 `wss://` 地址。
    pub url: String,
    /// 握手请求的自定义头。
    pub headers: Vec<(String, String)>,
    /// 客户端声明支持的子协议列表。
    pub protocols: Vec<String>,
    /// 连接失败或异常断开后是否尝试重连。
    pub auto_reconnect: bool,
}

/// 交给连接任务的出站消息。
#[derive(Debug, Clone)]
pub enum WsOutgoing {
    /// UTF-8 文本。
    Text(String),
    /// 未经 Base64 编码的原始字节。
    Binary(Vec<u8>),
    /// 请求发送关闭帧。
    Close,
}

/// WebSocket 收发记录。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WsMessageEvent {
    /// 产生此记录的连接标识。
    pub connection_id: String,
    /// 接收为 `in`，发送为 `out`。
    pub direction: String,
    /// 是否为二进制帧。
    pub is_binary: bool,
    /// 文本内容，二进制帧则为 Base64 字符串。
    pub payload: String,
    /// Unix 时间戳（毫秒）。
    pub timestamp: i64,
}

/// 握手、重连或关闭时的状态变化。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WsStatusEvent {
    /// 重连时保持不变的连接标识。
    pub connection_id: String,
    /// 连接状态，`open` 表示握手成功。
    pub status: String,
    /// 关闭原因或连接错误。
    pub reason: Option<String>,
}

/// 已登记连接的快照。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WsConnectionInfo {
    /// 可用于发送消息或断开连接的标识。
    pub connection_id: String,
    /// 创建连接时的原始地址。
    pub url: String,
}

/// 由连接任务调用的消息和状态接收器。
#[derive(Clone)]
pub struct WsSink {
    message: Arc<dyn Fn(WsMessageEvent) + Send + Sync>,
    status: Arc<dyn Fn(WsStatusEvent) + Send + Sync>,
}

impl WsSink {
    /// 分别注册收发记录和状态变化回调。
    pub fn new(
        message: impl Fn(WsMessageEvent) + Send + Sync + 'static,
        status: impl Fn(WsStatusEvent) + Send + Sync + 'static,
    ) -> Self {
        Self {
            message: Arc::new(message),
            status: Arc::new(status),
        }
    }
}

struct LiveSocket {
    url: String,
    outgoing: mpsc::UnboundedSender<WsOutgoing>,
    abort: tokio::task::AbortHandle,
}

/// WebSocket 连接登记表。释放时终止所有连接任务。
#[derive(Default)]
pub struct WsRegistry {
    live: Mutex<std::collections::BTreeMap<String, LiveSocket>>,
}

impl WsRegistry {
    /// 创建一个空的连接登记表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 在当前 Tokio 运行时启动连接任务并返回标识。握手结果通过 `sink` 通知。
    pub fn connect(self: &Arc<Self>, config: WsConnect, sink: WsSink) -> AppResult<String> {
        validate_ws_url(&config.url)?;
        let id = new_id();
        let (tx, rx) = mpsc::unbounded_channel();
        let id_task = id.clone();
        let url = config.url.clone();
        let registry = Arc::downgrade(self);
        let mut sessions = lock(&self.live);
        let handle = tokio::spawn(async move {
            run_connection(&id_task, config, rx, sink).await;
            // 对端关闭或重试耗尽后任务自己结束，必须从登记表摘掉，否则 id 一直占着。
            if let Some(registry) = registry.upgrade() {
                lock(&registry.live).remove(&id_task);
            }
        });
        sessions.insert(
            id.clone(),
            LiveSocket {
                url,
                outgoing: tx,
                abort: handle.abort_handle(),
            },
        );
        Ok(id)
    }

    /// 将消息放入连接的发送队列，不等待网络写入完成。
    pub fn send(&self, id: &str, message: WsOutgoing) -> AppResult<()> {
        let live = lock(&self.live);
        let Some(socket) = live.get(id) else {
            return Err(AppError::NotFound(format!("websocket not connected: {id}")));
        };
        socket
            .outgoing
            .send(message)
            .map_err(|_| AppError::Network("websocket is closed".into()))
    }

    /// 移除连接并中止任务；连接不存在时返回 `false`。
    pub fn disconnect(&self, id: &str) -> bool {
        let Some(socket) = lock(&self.live).remove(id) else {
            return false;
        };
        let _ = socket.outgoing.send(WsOutgoing::Close);
        socket.abort.abort();
        true
    }

    /// 列出已登记的连接，包括正在连接或重连的任务。
    pub fn list(&self) -> Vec<WsConnectionInfo> {
        lock(&self.live)
            .iter()
            .map(|(id, socket)| WsConnectionInfo {
                connection_id: id.clone(),
                url: socket.url.clone(),
            })
            .collect()
    }
}

impl Drop for WsRegistry {
    fn drop(&mut self) {
        for socket in lock(&self.live).values() {
            socket.abort.abort();
        }
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn run_connection(
    id: &str,
    config: WsConnect,
    mut outgoing: mpsc::UnboundedReceiver<WsOutgoing>,
    sink: WsSink,
) {
    let mut attempt = 0;
    emit_status(&sink, id, "connecting", None);
    loop {
        let result = match connect_once(&config).await {
            Ok(socket) => {
                attempt = 0;
                emit_status(&sink, id, "open", None);
                pump(id, socket, &mut outgoing, &sink).await
            }
            Err(error) => Err(error),
        };
        let Err(error) = result else {
            emit_status(&sink, id, "closed", None);
            return;
        };
        let reason = Some(error.to_string());
        if !config.auto_reconnect || attempt >= MAX_RECONNECTS {
            emit_status(&sink, id, "error", reason);
            return;
        }
        attempt += 1;
        emit_status(&sink, id, "reconnecting", reason);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn connect_once(config: &WsConnect) -> AppResult<Socket> {
    let mut request = config
        .url
        .as_str()
        .into_client_request()
        .map_err(|error| AppError::Validation(format!("invalid websocket url: {error}")))?;
    for (name, value) in &config.headers {
        let header_name = http::HeaderName::try_from(name.as_str())
            .map_err(|error| AppError::Validation(format!("invalid header {name}: {error}")))?;
        let header_value = http::HeaderValue::try_from(value.as_str())
            .map_err(|error| AppError::Validation(format!("invalid header value: {error}")))?;
        request.headers_mut().insert(header_name, header_value);
    }
    if !config.protocols.is_empty() {
        let joined = config.protocols.join(", ");
        request.headers_mut().insert(
            http::header::SEC_WEBSOCKET_PROTOCOL,
            http::HeaderValue::from_str(&joined)
                .map_err(|error| AppError::Validation(error.to_string()))?,
        );
    }
    let (socket, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|error| AppError::Network(error.to_string()))?;
    Ok(socket)
}

async fn pump(
    id: &str,
    socket: Socket,
    outgoing: &mut mpsc::UnboundedReceiver<WsOutgoing>,
    sink: &WsSink,
) -> AppResult<()> {
    let (mut write, mut read) = socket.split();
    loop {
        tokio::select! {
            incoming = read.next() => {
                let Some(incoming) = incoming else {
                    return Err(AppError::Network("connection closed".into()));
                };
                let message = incoming.map_err(|error| AppError::Network(error.to_string()))?;
                match message {
                    Message::Text(text) => emit_message(sink, id, "in", false, text.to_string()),
                    Message::Binary(bytes) => emit_message(
                        sink,
                        id,
                        "in",
                        true,
                        base64::engine::general_purpose::STANDARD.encode(bytes),
                    ),
                    Message::Close(frame) => {
                        let reason = frame.map(|frame| frame.reason.to_string());
                        if reason.is_some() {
                            emit_status(sink, id, "closing", reason);
                        }
                        return Ok(());
                    }
                    Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
                }
            }
            next = outgoing.recv() => {
                let message = match next.unwrap_or(WsOutgoing::Close) {
                    WsOutgoing::Text(text) => {
                        emit_message(sink, id, "out", false, text.clone());
                        Message::Text(text.into())
                    }
                    WsOutgoing::Binary(bytes) => {
                        emit_message(sink, id, "out", true, base64::engine::general_purpose::STANDARD.encode(&bytes));
                        Message::Binary(bytes.into())
                    }
                    WsOutgoing::Close => {
                        let _ = write.send(Message::Close(None)).await;
                        return Ok(());
                    }
                };
                write.send(message).await.map_err(|e| AppError::Network(e.to_string()))?;
            }
        }
    }
}

fn emit_message(sink: &WsSink, id: &str, direction: &str, is_binary: bool, payload: String) {
    (sink.message)(WsMessageEvent {
        connection_id: id.to_string(),
        direction: direction.to_string(),
        is_binary,
        payload,
        timestamp: now_ms(),
    });
}

fn emit_status(sink: &WsSink, id: &str, status: &str, reason: Option<String>) {
    (sink.status)(WsStatusEvent {
        connection_id: id.to_string(),
        status: status.to_string(),
        reason,
    });
}

fn validate_ws_url(url: &str) -> AppResult<()> {
    let trimmed = url.trim();
    if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        return Ok(());
    }
    Err(AppError::Validation(
        "websocket url must start with ws:// or wss://".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    #[tokio::test]
    async fn echo_round_trip_then_close() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            while let Some(message) = socket.next().await {
                let message = message.unwrap();
                if message.is_close() {
                    break;
                }
                socket.send(message).await.unwrap();
            }
        });

        let messages = Arc::new(StdMutex::new(Vec::new()));
        let statuses = Arc::new(StdMutex::new(Vec::new()));
        let messages_sink = messages.clone();
        let statuses_sink = statuses.clone();
        let registry = Arc::new(WsRegistry::new());
        let id = registry
            .connect(
                WsConnect {
                    url: format!("ws://{address}"),
                    headers: Vec::new(),
                    protocols: Vec::new(),
                    auto_reconnect: false,
                },
                WsSink::new(
                    move |event| messages_sink.lock().unwrap().push(event),
                    move |event| statuses_sink.lock().unwrap().push(event.status),
                ),
            )
            .unwrap();

        let opened = wait_status(&statuses, "open").await;
        assert!(opened, "socket did not open: {statuses:?}");
        registry.send(&id, WsOutgoing::Text("ping".into())).unwrap();
        let echoed = wait_message(&messages, "in", "ping").await;
        assert!(echoed, "echo missing: {messages:?}");
        assert!(registry.disconnect(&id));
    }

    async fn wait_status(statuses: &StdMutex<Vec<String>>, expected: &str) -> bool {
        for _ in 0..50 {
            if statuses
                .lock()
                .unwrap()
                .iter()
                .any(|status| status == expected)
            {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }

    async fn wait_message(
        messages: &StdMutex<Vec<WsMessageEvent>>,
        direction: &str,
        payload: &str,
    ) -> bool {
        for _ in 0..50 {
            if messages
                .lock()
                .unwrap()
                .iter()
                .any(|event| event.direction == direction && event.payload == payload)
            {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    }
}
