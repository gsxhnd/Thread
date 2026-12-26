//! Dynamic gRPC client: `.proto` files, server reflection, and all four call modes.
//!
//! Payloads are canonical protobuf JSON. Unary calls return one JSON value.
//! Streaming calls push each message through a sink and can be cancelled.
#![deny(missing_docs)]

mod codec;
mod endpoint;
mod reflect;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prost_reflect::{
    DescriptorPool, DeserializeOptions, DynamicMessage, MessageDescriptor, MethodDescriptor,
    SerializeOptions, ServiceDescriptor,
};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;

use zerda_net::error::{AppError, AppResult};
use zerda_net::{lock, new_id};

use self::codec::DynamicCodec;
use self::endpoint::connect_channel;

/// 从描述符中提取的 RPC 签名及请求示例。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodInfo {
    /// 服务内的方法名。
    pub name: String,
    /// 包含包名和服务名的完整方法名。
    pub full_name: String,
    /// 客户端是否可以连续发送多条消息。
    pub client_streaming: bool,
    /// 服务端是否可以连续返回多条消息。
    pub server_streaming: bool,
    /// 输入消息的完整类型名。
    pub request_type: String,
    /// 输出消息的完整类型名。
    pub response_type: String,
    /// 根据输入消息默认值生成的 JSON 模板。
    pub request_template: String,
}

/// 一个 Protobuf 服务及其 RPC 列表。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    /// 包含包名的服务名。
    pub name: String,
    /// 按描述符顺序排列的方法。
    pub methods: Vec<MethodInfo>,
}

/// 通过本地文件或反射加载的服务定义。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtoDefinition {
    /// 在原 [`ProtoCatalog`] 中定位描述符池的标识。
    pub pool_id: String,
    /// 可供调用的服务，不含反射服务。
    pub services: Vec<ServiceInfo>,
}

/// 一元调用或打开流时的参数。
#[derive(Debug, Clone)]
pub struct GrpcInvoke {
    /// 主机和端口，可带 `http://` 或 `https://` 前缀。
    pub host: String,
    /// 强制 TLS；HTTPS 地址始终使用 TLS。
    pub tls: bool,
    /// 随调用发送的文本元数据。
    pub metadata: Vec<(String, String)>,
    /// 加载定义时获得的 [`ProtoDefinition::pool_id`]。
    pub pool_id: String,
    /// 服务的完整名称。
    pub service: String,
    /// 方法短名或完整名称。
    pub method: String,
    /// 首条 JSON 消息。客户端流留空时不会发送初始消息。
    pub payload: String,
    /// 通过 gRPC 超时头传递给服务端的时限。
    pub timeout: Duration,
}

/// 一元调用完成后的响应及耗时。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrpcResult {
    /// 调用的服务名。
    pub service: String,
    /// 调用的方法名。
    pub method: String,
    /// 转为 Protobuf JSON 的响应消息。
    pub response: Value,
    /// 从开始连接到收到响应的毫秒数。
    pub duration_ms: f64,
}

/// 一条流式响应、错误或结束通知。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamEvent {
    /// 打开流时返回的标识。
    pub stream_id: String,
    /// 消息方向，接收为 `in`。
    pub direction: String,
    /// 服务端响应的 JSON 数据。
    pub data: Option<Value>,
    /// 结束通知置为 `true`，与错误分开发送。
    pub done: bool,
    /// 调用失败时的错误说明。
    pub error: Option<String>,
}

/// 在流任务中同步调用的事件接收器。
pub type StreamSink = Arc<dyn Fn(StreamEvent) + Send + Sync>;

struct StreamSession {
    input: MessageDescriptor,
    outgoing: Option<mpsc::UnboundedSender<DynamicMessage>>,
    abort: tokio::task::AbortHandle,
    client_streaming: bool,
}

/// 持有描述符池和活动流。释放目录时取消所有尚未完成的流。
#[derive(Default)]
pub struct ProtoCatalog {
    pools: Mutex<std::collections::BTreeMap<String, DescriptorPool>>,
    streams: Mutex<std::collections::BTreeMap<String, StreamSession>>,
}

impl ProtoCatalog {
    /// 创建尚未加载任何定义的目录。
    pub fn new() -> Self {
        Self::default()
    }

    /// 同步编译本地 `.proto`，以所在目录作为导入根目录。
    pub fn load_file(&self, path: &Path) -> AppResult<ProtoDefinition> {
        if !path.is_file() {
            return Err(AppError::NotFound(format!(
                "proto file not found: {}",
                path.display()
            )));
        }
        let include = path.parent().unwrap_or(Path::new("."));
        let set = protox::compile([path], [include])
            .map_err(|error| AppError::Proto(error.to_string()))?;
        let pool = DescriptorPool::from_file_descriptor_set(set)
            .map_err(|error| AppError::Proto(error.to_string()))?;
        Ok(self.insert_pool(pool))
    }

    /// 请求服务反射，并将获得的描述符注册到当前目录。
    pub async fn reflect(
        &self,
        host: &str,
        tls: bool,
        metadata: &[(String, String)],
    ) -> AppResult<ProtoDefinition> {
        let pool = reflect::discover(host, tls, metadata).await?;
        if pool.services().next().is_none() {
            return Err(AppError::Proto(
                "reflection returned no application services".into(),
            ));
        }
        Ok(self.insert_pool(pool))
    }

    /// 发送一条请求并等待单条响应，流式方法请使用 [`Self::open_stream`]。
    pub async fn unary(&self, request: &GrpcInvoke) -> AppResult<GrpcResult> {
        let method = self.method(request)?;
        if method.is_client_streaming() || method.is_server_streaming() {
            return Err(AppError::Validation(
                "streaming methods use grpc_open_stream".into(),
            ));
        }
        let message = message_from_json(method.input(), &request.payload)?;
        let started = Instant::now();
        let channel = connect_channel(&request.host, request.tls, Some(request.timeout)).await?;
        let mut client = tonic::client::Grpc::new(channel);
        client.ready().await.map_err(endpoint::transport_error)?;
        let path = method_path(&method)?;
        let codec = DynamicCodec {
            response: method.output(),
        };
        let call = make_call(message, request)?;
        let response = client
            .unary(call, path, codec)
            .await
            .map_err(status_error)?;
        Ok(GrpcResult {
            service: request.service.clone(),
            method: request.method.clone(),
            response: message_to_json(response.get_ref())?,
            duration_ms: started.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// 在当前 Tokio 运行时启动流，立即返回流标识，后续响应通过 `sink` 发送。
    pub fn open_stream(
        self: &Arc<Self>,
        request: GrpcInvoke,
        sink: StreamSink,
    ) -> AppResult<String> {
        let method = self.method(&request)?;
        if !method.is_client_streaming() && !method.is_server_streaming() {
            return Err(AppError::Validation("unary methods use grpc_invoke".into()));
        }
        let first = if method.is_client_streaming() && request.payload.trim().is_empty() {
            None
        } else {
            Some(message_from_json(method.input(), &request.payload)?)
        };
        let id = new_id();
        let (tx, rx) = mpsc::unbounded_channel();
        if let Some(message) = first {
            tx.send(message)
                .map_err(|_| AppError::Network("stream closed".into()))?;
        }
        let input = method.input();
        let client_streaming = method.is_client_streaming();
        let outgoing = if client_streaming { Some(tx) } else { None };
        let catalog = Arc::downgrade(self);
        let id_task = id.clone();
        let mut sessions = lock(&self.streams);
        let handle = tokio::spawn(async move {
            let result = drive_stream(request, method, rx, &id_task, &sink).await;
            if let Err(error) = result {
                sink(StreamEvent {
                    stream_id: id_task.clone(),
                    direction: "in".into(),
                    data: None,
                    done: false,
                    error: Some(error.to_string()),
                });
            }
            sink(StreamEvent {
                stream_id: id_task.clone(),
                direction: "in".into(),
                data: None,
                done: true,
                error: None,
            });
            if let Some(catalog) = catalog.upgrade() {
                lock(&catalog.streams).remove(&id_task);
            }
        });
        sessions.insert(
            id.clone(),
            StreamSession {
                input,
                outgoing,
                abort: handle.abort_handle(),
                client_streaming,
            },
        );
        Ok(id)
    }

    /// 向仍可写入的客户端流或双向流追加一条 JSON 消息。
    pub fn send_stream(&self, id: &str, payload: &str) -> AppResult<()> {
        let streams = lock(&self.streams);
        let Some(session) = streams.get(id) else {
            return Err(AppError::NotFound(format!("gRPC stream not found: {id}")));
        };
        if !session.client_streaming {
            return Err(AppError::Validation(
                "this method does not accept further client messages".into(),
            ));
        }
        let Some(outgoing) = session.outgoing.as_ref() else {
            return Err(AppError::Validation(
                "client stream is already half-closed".into(),
            ));
        };
        let message = message_from_json(session.input.clone(), payload)?;
        outgoing
            .send(message)
            .map_err(|_| AppError::Network("gRPC stream is closed".into()))
    }

    /// 关闭客户端写入端，继续接收服务端响应。
    pub fn close_stream(&self, id: &str) -> AppResult<()> {
        let mut streams = lock(&self.streams);
        let Some(session) = streams.get_mut(id) else {
            return Err(AppError::NotFound(format!("gRPC stream not found: {id}")));
        };
        session.outgoing.take();
        Ok(())
    }

    /// 立即中止流任务；流已结束或不存在时返回 `false`。
    pub fn cancel_stream(&self, id: &str) -> bool {
        let Some(session) = lock(&self.streams).remove(id) else {
            return false;
        };
        session.abort.abort();
        true
    }

    fn insert_pool(&self, pool: DescriptorPool) -> ProtoDefinition {
        let definition = describe(&pool);
        let id = new_id();
        lock(&self.pools).insert(id.clone(), pool);
        ProtoDefinition {
            pool_id: id,
            services: definition,
        }
    }

    fn method(&self, request: &GrpcInvoke) -> AppResult<MethodDescriptor> {
        let pools = lock(&self.pools);
        let pool = pools.get(&request.pool_id).ok_or_else(|| {
            AppError::NotFound(
                "descriptor pool expired; reload the proto file or run reflection again".into(),
            )
        })?;
        find_method(pool, &request.service, &request.method)
    }
}

impl Drop for ProtoCatalog {
    fn drop(&mut self) {
        for session in lock(&self.streams).values() {
            session.abort.abort();
        }
    }
}

async fn drive_stream(
    request: GrpcInvoke,
    method: MethodDescriptor,
    rx: mpsc::UnboundedReceiver<DynamicMessage>,
    stream_id: &str,
    sink: &StreamSink,
) -> AppResult<()> {
    let channel = connect_channel(&request.host, request.tls, None).await?;
    let mut client = tonic::client::Grpc::new(channel);
    client.ready().await.map_err(endpoint::transport_error)?;
    let path = method_path(&method)?;
    let codec = DynamicCodec {
        response: method.output(),
    };
    let call = make_call(UnboundedReceiverStream::new(rx), &request)?;
    let response = client
        .streaming(call, path, codec)
        .await
        .map_err(status_error)?;
    let mut inbound = response.into_inner();
    while let Some(message) = inbound.message().await.map_err(status_error)? {
        sink(StreamEvent {
            stream_id: stream_id.to_string(),
            direction: "in".into(),
            data: Some(message_to_json(&message)?),
            done: false,
            error: None,
        });
    }
    Ok(())
}

fn make_call<T>(payload: T, request: &GrpcInvoke) -> AppResult<tonic::Request<T>> {
    let mut call = tonic::Request::new(payload);
    call.set_timeout(request.timeout);
    apply_metadata(&mut call, &request.metadata)?;
    Ok(call)
}

fn describe(pool: &DescriptorPool) -> Vec<ServiceInfo> {
    pool.services()
        .filter(|service| !service.full_name().starts_with("grpc.reflection."))
        .map(describe_service)
        .collect()
}

fn describe_service(service: ServiceDescriptor) -> ServiceInfo {
    ServiceInfo {
        name: service.full_name().to_string(),
        methods: service.methods().map(describe_method).collect(),
    }
}

fn describe_method(method: MethodDescriptor) -> MethodInfo {
    MethodInfo {
        name: method.name().to_string(),
        full_name: method.full_name().to_string(),
        client_streaming: method.is_client_streaming(),
        server_streaming: method.is_server_streaming(),
        request_type: method.input().full_name().to_string(),
        response_type: method.output().full_name().to_string(),
        request_template: request_template(&method.input()),
    }
}

fn request_template(descriptor: &MessageDescriptor) -> String {
    let message = DynamicMessage::new(descriptor.clone());
    let options = SerializeOptions::new().skip_default_fields(false);
    let mut buf = Vec::new();
    let mut serializer = serde_json::Serializer::new(&mut buf);
    if message
        .serialize_with_options(&mut serializer, &options)
        .is_err()
    {
        return "{}".into();
    }
    String::from_utf8(buf).unwrap_or_else(|_| "{}".into())
}

fn find_method(pool: &DescriptorPool, service: &str, method: &str) -> AppResult<MethodDescriptor> {
    let service_desc = pool
        .get_service_by_name(service)
        .ok_or_else(|| AppError::Proto(format!("service not found: {service}")))?;
    service_desc
        .methods()
        .find(|item| item.name() == method || item.full_name() == method)
        .ok_or_else(|| AppError::Proto(format!("method not found: {service}/{method}")))
}

fn method_path(method: &MethodDescriptor) -> AppResult<http::uri::PathAndQuery> {
    let service = method.parent_service().full_name();
    let path = format!("/{service}/{}", method.name());
    http::uri::PathAndQuery::from_maybe_shared(path)
        .map_err(|error| AppError::Proto(error.to_string()))
}

fn message_from_json(descriptor: MessageDescriptor, payload: &str) -> AppResult<DynamicMessage> {
    let text = if payload.trim().is_empty() {
        "{}"
    } else {
        payload
    };
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let options = DeserializeOptions::new().deny_unknown_fields(false);
    let message = DynamicMessage::deserialize_with_options(descriptor, &mut deserializer, &options)
        .map_err(|error| AppError::Validation(error.to_string()))?;
    deserializer
        .end()
        .map_err(|error| AppError::Validation(error.to_string()))?;
    Ok(message)
}

fn message_to_json(message: &DynamicMessage) -> AppResult<Value> {
    serde_json::to_value(message).map_err(|error| AppError::Proto(error.to_string()))
}

fn apply_metadata<T>(
    request: &mut tonic::Request<T>,
    metadata: &[(String, String)],
) -> AppResult<()> {
    for (key, value) in metadata {
        let key = tonic::metadata::MetadataKey::from_bytes(key.as_bytes())
            .map_err(|error| AppError::Validation(format!("invalid metadata {key}: {error}")))?;
        let value = tonic::metadata::MetadataValue::try_from(value.as_str())
            .map_err(|error| AppError::Validation(format!("invalid metadata value: {error}")))?;
        request.metadata_mut().insert(key, value);
    }
    Ok(())
}

fn status_error(status: tonic::Status) -> AppError {
    let text = format!("{}: {}", status.code(), status.message());
    match status.code() {
        tonic::Code::DeadlineExceeded => AppError::Timeout(text),
        tonic::Code::Cancelled => AppError::Cancelled,
        tonic::Code::InvalidArgument => AppError::Validation(text),
        _ => endpoint::transport_error(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proto_file_lists_methods_and_a_json_template() {
        let dir = std::env::temp_dir().join(format!("zerda-proto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hello.proto");
        std::fs::write(
            &path,
            r#"syntax = "proto3";
package hello;
service Greeter {
  rpc SayHello (HelloRequest) returns (HelloReply);
  rpc SayHelloStream (HelloRequest) returns (stream HelloReply);
}
message HelloRequest { string name = 1; }
message HelloReply { string message = 1; }
"#,
        )
        .unwrap();

        let catalog = ProtoCatalog::new();
        let definition = catalog.load_file(&path).unwrap();
        assert_eq!(definition.services.len(), 1);
        assert_eq!(definition.services[0].name, "hello.Greeter");
        let methods = &definition.services[0].methods;
        assert!(
            methods
                .iter()
                .any(|method| method.name == "SayHello" && !method.server_streaming)
        );
        let stream = methods
            .iter()
            .find(|method| method.name == "SayHelloStream")
            .unwrap();
        assert!(stream.server_streaming);
        assert!(stream.request_template.contains("name"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
