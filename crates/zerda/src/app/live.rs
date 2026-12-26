//! 将草稿转换为协议操作，并向工作区汇集会话事件。
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::task::AbortHandle;
use zerda_model::{Draft, Field, Protocol};
use zerda_net::lock;

use zerda_graphql::subscribe;
use zerda_grpc::{GrpcInvoke, ProtoCatalog, ProtoDefinition};
use zerda_http::http::{Request, expand, fields};
use zerda_mqtt::{MqttConnect, MqttRegistry, MqttSink};
use zerda_websocket::{WsConnect, WsOutgoing, WsRegistry, WsSink};

#[derive(Default)]
struct Events {
    lines: VecDeque<String>,
    ended: bool,
    ready: bool,
    definition: Option<ProtoDefinition>,
}

#[derive(Clone)]
struct Sink(Arc<Mutex<Events>>, Arc<dyn Fn() + Send + Sync>);

impl Sink {
    fn emit(&self, mut line: String, done: bool) {
        let mut events = lock(&self.0);
        if line.len() > 32768 {
            line.truncate(line.floor_char_boundary(32768));
            line.push_str(" …（已截断）");
        }
        if events.lines.len() == 200 {
            events.lines.pop_front();
        }
        events.lines.push_back(line);
        events.ended |= done;
        drop(events);
        (self.1)();
    }
    fn status(&self, status: &str, reason: Option<String>) {
        if matches!(status, "open" | "reconnecting") {
            lock(&self.0).ready = status == "open";
        }
        self.emit(
            format!("{status}  {}", reason.unwrap_or_default()),
            matches!(status, "closed" | "error"),
        );
    }
}

enum Running {
    Ws(Arc<WsRegistry>, String),
    Mqtt(Arc<MqttRegistry>, String),
    Stream(Arc<ProtoCatalog>, String),
    Job(AbortHandle),
}

impl Drop for Running {
    fn drop(&mut self) {
        match self {
            Self::Ws(registry, id) => {
                registry.disconnect(id);
            }
            Self::Mqtt(registry, id) => {
                registry.disconnect(id);
            }
            Self::Stream(registry, id) => {
                registry.cancel_stream(id);
            }
            Self::Job(handle) => handle.abort(),
        }
    }
}

#[derive(Default)]
pub struct Session {
    running: Option<Running>,
    events: Arc<Mutex<Events>>,
    catalog: Arc<ProtoCatalog>,
    pub definition: Option<ProtoDefinition>,
    pub ready: bool,
    pub log: String,
}

impl Session {
    pub fn active(&self) -> bool {
        self.running.is_some()
    }
    pub fn loading(&self) -> bool {
        matches!(self.running, Some(Running::Job(_)))
    }
    pub fn stop(&mut self) {
        self.running = None;
        self.events = Arc::default();
        self.ready = false;
        self.log.push_str("已停止\n");
    }
    pub fn drain(&mut self) {
        if !self.active() {
            return;
        }
        let mut events = lock(&self.events);
        if let Some(def) = events.definition.take() {
            self.definition = Some(def);
        }
        self.ready = events.ready && !events.ended;
        for line in events.lines.drain(..) {
            self.log.push_str(&line);
            self.log.push('\n');
        }
        if self.log.len() > 256 * 1024 {
            self.log
                .drain(..self.log.ceil_char_boundary(self.log.len() - 192 * 1024));
        }
        if events.ended {
            self.running = None;
        }
    }
    pub fn start_subscription(
        &mut self,
        request: Request,
        waker: impl Fn() + Send + Sync + 'static,
    ) {
        self.events = Arc::default();
        let sink = Sink(self.events.clone(), Arc::new(waker));
        let task = tokio::spawn(async move {
            let result = subscribe(request, |line| {
                lock(&sink.0).ready = true;
                sink.emit(line, false);
            })
            .await;
            sink.emit(
                match result {
                    Ok(()) => "订阅结束".into(),
                    Err(e) => e.to_string(),
                },
                true,
            );
        });
        self.running = Some(Running::Job(task.abort_handle()));
    }
    pub fn start(
        &mut self,
        d: &Draft,
        vars: &[Field],
        waker: impl Fn() + Send + Sync + 'static,
        discover: bool,
    ) -> Result<(), String> {
        if self.active() {
            return Err("当前会话尚未结束".into());
        }
        let resolve = |s: &str| expand(s, vars).map(|s| s.into_owned());
        let url = resolve(d.url.trim())?;
        let options = &d.connection;
        let metadata = if d.protocol == Protocol::Mqtt {
            vec![]
        } else {
            fields(&d.headers, vars)
                .map(|item| item.map(|(key, v)| (key.to_owned(), v.into_owned())))
                .collect::<Result<Vec<_>, _>>()?
        };
        self.events = Arc::default();
        let sink = Sink(self.events.clone(), Arc::new(waker));
        let status = sink.clone();
        let op = match d.protocol {
            Protocol::WebSocket => {
                let registry = Arc::new(WsRegistry::new());
                let id = registry
                    .connect(
                        WsConnect {
                            url,
                            headers: metadata,
                            protocols: vec![],
                            auto_reconnect: options.reconnect,
                        },
                        WsSink::new(
                            move |event| {
                                sink.emit(format!("{}  {}", event.direction, event.payload), false)
                            },
                            move |event| status.status(&event.status, event.reason),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Running::Ws(registry, id)
            }
            Protocol::Mqtt => {
                let registry = Arc::new(MqttRegistry::new());
                let client_id = if options.client_id.is_empty() {
                    format!(
                        "zerda-{:x}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_nanos()
                    )
                } else {
                    resolve(&options.client_id)?
                };
                let config = MqttConnect {
                    broker_url: url,
                    tls: false,
                    client_id,
                    username: resolve(&options.username)?,
                    password: resolve(&options.password)?,
                    keep_alive: 60,
                    clean_session: true,
                    protocol_level: if options.v5 { 5 } else { 4 },
                    subscriptions: vec![],
                };
                let id = registry
                    .connect(
                        config,
                        MqttSink::new(
                            move |event| {
                                sink.emit(
                                    format!(
                                        "{}  {}  QoS {}  {}",
                                        event.direction, event.topic, event.qos, event.payload
                                    ),
                                    false,
                                )
                            },
                            move |event| status.status(&event.status, event.reason),
                        ),
                    )
                    .map_err(|e| e.to_string())?;
                Running::Mqtt(registry, id)
            }
            Protocol::Grpc if discover => {
                self.definition = None;
                self.catalog = Arc::new(ProtoCatalog::new());
                let catalog = self.catalog.clone();
                let path = options.proto.clone();
                Running::Job(
                    tokio::spawn(async move {
                        let result = if path.trim().is_empty() {
                            catalog
                                .reflect(&url, false, &metadata)
                                .await
                                .map_err(|e| e.to_string())
                        } else {
                            tokio::task::spawn_blocking(move || {
                                catalog.load_file(std::path::Path::new(&path))
                            })
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r.map_err(|e| e.to_string()))
                        };
                        match result {
                            Ok(def) => {
                                let n = def.services.len();
                                lock(&sink.0).definition = Some(def);
                                sink.emit(format!("已加载 {n} 个服务"), true);
                            }
                            Err(err) => sink.emit(err, true),
                        }
                    })
                    .abort_handle(),
                )
            }
            Protocol::Grpc => {
                let def = self
                    .definition
                    .as_ref()
                    .ok_or("请先加载 .proto 或获取服务反射")?;
                let method = def
                    .services
                    .iter()
                    .find(|s| s.name == options.service)
                    .and_then(|s| s.methods.iter().find(|m| m.name == options.rpc))
                    .ok_or("请选择服务和方法")?;
                let request = GrpcInvoke {
                    host: url,
                    tls: false,
                    metadata,
                    pool_id: def.pool_id.clone(),
                    service: options.service.clone(),
                    method: options.rpc.clone(),
                    payload: resolve(&d.content)?,
                    timeout: Duration::from_secs(d.timeout.into()),
                };
                let catalog = self.catalog.clone();
                if method.server_streaming || method.client_streaming {
                    lock(&self.events).ready = method.client_streaming;
                    let id = catalog
                        .open_stream(
                            request,
                            Arc::new(move |event| {
                                let line = event
                                    .error
                                    .or_else(|| event.data.map(|data| data.to_string()))
                                    .unwrap_or_else(|| "流已结束".into());
                                sink.emit(line, event.done);
                            }),
                        )
                        .map_err(|e| e.to_string())?;
                    Running::Stream(catalog, id)
                } else {
                    Running::Job(
                        tokio::spawn(async move {
                            match catalog.unary(&request).await {
                                Ok(reply) => sink.emit(
                                    format!("{:.1} ms\n{:#}", reply.duration_ms, reply.response),
                                    true,
                                ),
                                Err(err) => sink.emit(err.to_string(), true),
                            }
                        })
                        .abort_handle(),
                    )
                }
            }
            _ => return Err("当前协议不支持长连接".into()),
        };
        self.running = Some(op);
        Ok(())
    }
    pub fn subscribe(&self, d: &Draft, vars: &[Field], subscribe: bool) -> Result<(), String> {
        let Some(Running::Mqtt(client, id)) = &self.running else {
            return Err("尚未连接".into());
        };
        let topic = expand(&d.connection.topic, vars)?;
        if subscribe {
            client.subscribe(id, &topic, d.connection.qos)
        } else {
            client.unsubscribe(id, &topic)
        }
        .map_err(|e| e.to_string())
    }
    pub fn finish_stream(&mut self) -> Result<(), String> {
        if let Some(Running::Stream(catalog, id)) = &self.running {
            catalog.close_stream(id).map_err(|e| e.to_string())?;
            lock(&self.events).ready = false;
        }
        Ok(())
    }
    pub fn send(&self, d: &Draft, vars: &[Field]) -> Result<(), String> {
        let text = expand(&d.content, vars)?;
        let options = &d.connection;
        match &self.running {
            Some(Running::Ws(client, id)) => client.send(
                id,
                if options.binary {
                    WsOutgoing::Binary(
                        STANDARD
                            .decode(text.trim())
                            .map_err(|_| "二进制消息请使用 Base64")?,
                    )
                } else {
                    WsOutgoing::Text(text.into_owned())
                },
            ),
            Some(Running::Mqtt(client, id)) => client.publish(
                id,
                &expand(&options.topic, vars)?,
                text.into_owned().into_bytes(),
                options.qos,
                options.retain,
            ),
            Some(Running::Stream(client, id)) => client.send_stream(id, &text),
            _ => return Err("尚未连接".into()),
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests;
