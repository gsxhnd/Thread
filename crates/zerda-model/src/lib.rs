//! 桌面应用和网络协议共享的请求与环境模型，不负责文件读写。
#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

/// 可单独启用的参数、请求头、表单项或环境变量。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// 是否启用此行。
    pub enabled: bool,
    /// 字段名。
    pub key: String,
    /// 未展开环境变量的字段值。
    pub value: String,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            enabled: true,
            key: String::new(),
            value: String::new(),
        }
    }
}

impl Field {
    /// 已启用且不是空白占位行时需要参与请求构建。
    pub fn active(&self) -> bool {
        self.enabled && (!self.key.trim().is_empty() || !self.value.is_empty())
    }
}

/// 请求正文的编码方式。
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize, Hash)]
pub enum Body {
    /// 无正文，区别于空文本。
    #[default]
    None,
    /// JSON 文档。
    Json,
    /// 原始文本。
    Text,
    /// URL 编码的表单。
    Form,
    /// 包含文本与文件的多段表单。
    Multipart,
    /// 单个文件的字节流。
    File,
    /// GraphQL 操作及其 JSON 变量。
    GraphQL,
}

/// 请求使用的应用层协议。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Protocol {
    /// HTTP 或 HTTPS 请求。
    #[default]
    Http,
    /// GraphQL 查询、变更或订阅。
    GraphQL,
    /// WebSocket 消息会话。
    WebSocket,
    /// MQTT 发布与订阅。
    Mqtt,
    /// gRPC 一元或流式调用。
    Grpc,
}

impl Protocol {
    /// 协议选择列表及其显示顺序。
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Http, "HTTP"),
        (Self::GraphQL, "GraphQL"),
        (Self::WebSocket, "WebSocket"),
        (Self::Mqtt, "MQTT"),
        (Self::Grpc, "gRPC"),
    ];
    /// 是否使用会话编辑器。GraphQL 订阅由 [`Draft::subscription`] 单独判断。
    pub fn live(self) -> bool {
        matches!(self, Self::WebSocket | Self::Mqtt | Self::Grpc)
    }
}

/// 认证和会话参数，密码仅在内存中保留。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    /// MQTT 客户端标识。
    pub client_id: String,
    /// Basic 或 MQTT 用户名。
    pub username: String,
    /// Basic 或 MQTT 密码。
    #[serde(skip)]
    pub password: String,
    /// MQTT 发布主题或订阅过滤器。
    pub topic: String,
    /// MQTT 服务质量等级。
    pub qos: u8,
    /// 是否发布 MQTT 保留消息。
    pub retain: bool,
    /// 是否使用 MQTT 5.0 而非 3.1.1。
    pub v5: bool,
    /// 是否将 Base64 输入作为 WebSocket 二进制帧发送。
    pub binary: bool,
    /// WebSocket 异常断开后是否重连。
    pub reconnect: bool,
    /// 本地 Protobuf 文件路径，留空时使用服务反射。
    pub proto: String,
    /// gRPC 服务名。
    pub service: String,
    /// gRPC 方法名。
    pub rpc: String,
}

/// 由请求构建器添加的认证方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Auth {
    /// 不自动添加认证头。
    #[default]
    None,
    /// Bearer 令牌。
    Bearer,
    /// HTTP Basic 用户名与密码。
    Basic,
    /// 通过指定请求头传递 API 密钥。
    ApiKey,
}

/// 多段表单中的文件字段。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Upload {
    /// 表单字段名。
    pub key: String,
    /// 只允许使用当前会话中手动选择的路径。
    #[serde(skip)]
    pub path: Option<std::path::PathBuf>,
}

/// 需要检查的响应属性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CheckKind {
    /// HTTP 状态码。
    #[default]
    Status,
    /// 最大耗时（毫秒）。
    MaxTime,
    /// 正文包含指定文本。
    Contains,
    /// 指定响应头包含预期值。
    Header,
    /// JSON Pointer 对应的值。
    Json,
}

/// 一条响应断言。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    /// 断言种类。
    pub kind: CheckKind,
    /// 用于定位响应头或 JSON 字段的键。
    pub key: String,
    /// 支持环境变量的预期值表达式。
    pub expected: String,
}

// The first desktop collection format used a boolean `bearer` field.
fn read_auth<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Auth, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Method(Auth),
        Legacy(bool),
    }
    Stored::deserialize(deserializer).map(|value| match value {
        Stored::Method(method) => method,
        Stored::Legacy(true) => Auth::Bearer,
        Stored::Legacy(false) => Auth::None,
    })
}

/// 可编辑请求。凭据值和上传路径在序列化、反序列化时都跳过。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    /// 所选协议。
    pub protocol: Protocol,
    /// 所属文件夹，空字符串代表默认集合。
    pub group: String,
    /// 连接及认证参数。
    pub connection: Connection,
    /// 认证方式，兼容旧集合中的布尔字段 `bearer`。
    #[serde(alias = "bearer", deserialize_with = "read_auth")]
    pub auth: Auth,
    /// 传递 API 密钥的请求头名称，不是密钥值。
    pub api_key: String,
    /// 集合中的请求名称。
    pub name: String,
    /// HTTP 方法。
    pub method: String,
    /// 目标地址，发送时展开环境变量。
    pub url: String,
    /// 附加的查询参数。
    pub params: Vec<Field>,
    /// 请求头或协议元数据。
    pub headers: Vec<Field>,
    /// 正文类型。
    pub body: Body,
    /// 文本正文、操作或待发送的消息。
    pub content: String,
    /// 表单的文本字段。
    pub form: Vec<Field>,
    /// 多段表单的文件字段。
    pub uploads: Vec<Upload>,
    /// 当前会话选择的单文件上传路径。
    #[serde(skip)]
    pub file: Option<std::path::PathBuf>,
    /// 当前会话的 Cookie 值。
    #[serde(skip)]
    pub cookie: String,
    /// 响应断言，按列表顺序执行。
    pub checks: Vec<Check>,
    /// 是否跟随同源重定向。
    pub follow_redirects: bool,
    /// GraphQL 操作的 JSON 变量。
    pub graphql_variables: String,
    /// 当前会话的 Bearer 令牌或 API 密钥值。
    #[serde(skip)]
    pub token: String,
    /// 请求超时（秒）。
    pub timeout: u32,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            protocol: Protocol::Http,
            group: String::new(),
            connection: Connection::default(),
            auth: Auth::None,
            api_key: "X-API-Key".into(),
            name: String::new(),
            method: "GET".into(),
            url: String::new(),
            params: vec![Field::default()],
            headers: vec![Field::default()],
            body: Body::None,
            content: String::new(),
            form: vec![Field::default()],
            uploads: Vec::new(),
            file: None,
            cookie: String::new(),
            checks: Vec::new(),
            follow_redirects: false,
            graphql_variables: String::new(),
            token: String::new(),
            timeout: 30,
        }
    }
}

impl Draft {
    /// 是否需要通过 WebSocket 发起 GraphQL 订阅。
    pub fn subscription(&self) -> bool {
        self.protocol == Protocol::GraphQL && graphql_operation(&self.content) == "subscription"
    }
    /// 请求列表中使用的方法名或协议缩写。
    pub fn label(&self) -> &str {
        match self.protocol {
            Protocol::Http => &self.method,
            Protocol::GraphQL => "GQL",
            Protocol::WebSocket => "WS",
            Protocol::Mqtt => "MQTT",
            Protocol::Grpc => "gRPC",
        }
    }
    /// 切换协议并同步正文类型；进入或离开 MQTT 时清空用户名和密码。
    pub fn set_protocol(&mut self, next: Protocol) {
        if self.protocol == next {
            return;
        }
        if self.protocol == Protocol::Mqtt || next == Protocol::Mqtt {
            self.connection.password.clear();
            self.connection.username.clear();
        }
        if next == Protocol::GraphQL {
            self.method = "POST".into();
            self.body = Body::GraphQL;
        } else if self.body == Body::GraphQL {
            self.body = Body::None;
        }
        self.protocol = next;
    }
    /// 使用已转为小写的查询匹配文件夹、名称或地址。
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.group.to_lowercase().contains(query)
            || self.name.to_lowercase().contains(query)
            || self.url.to_lowercase().contains(query)
    }

    /// 请求名为空时使用地址作为标题。
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            self.url.trim()
        } else {
            self.name.trim()
        }
    }

    /// 生成内置示例，不发起网络请求。
    pub fn examples() -> [Draft; 6] {
        [
            Self {
                name: "查询参数".into(),
                url: "https://httpbin.org/get".into(),
                params: vec![Field {
                    enabled: true,
                    key: "q".into(),
                    value: "Zerda".into(),
                }],
                ..Self::default()
            },
            Self {
                name: "提交 JSON".into(),
                method: "POST".into(),
                url: "https://httpbin.org/post".into(),
                body: Body::Json,
                content: "{\n  \"name\": \"Zerda\",\n  \"version\": 1\n}".into(),
                ..Self::default()
            },
            Self {
                name: "GraphQL 查询".into(),
                protocol: Protocol::GraphQL,
                method: "POST".into(),
                url: "https://countries.trevorblades.com/graphql".into(),
                body: Body::GraphQL,
                content: "query {\n  country(code: \"CN\") {\n    name\n    capital\n  }\n}".into(),
                ..Self::default()
            },
            Self {
                name: "WebSocket 回显".into(),
                protocol: Protocol::WebSocket,
                url: "ws://localhost:8080/ws".into(),
                content: "Hello, Zerda!".into(),
                ..Self::default()
            },
            Self {
                name: "订阅与发布".into(),
                protocol: Protocol::Mqtt,
                url: "mqtt://localhost:1883".into(),
                connection: Connection {
                    topic: "zerda/demo".into(),
                    ..Connection::default()
                },
                content: "Hello, MQTT!".into(),
                ..Self::default()
            },
            Self {
                name: "服务反射".into(),
                protocol: Protocol::Grpc,
                url: "localhost:50051".into(),
                content: "{}".into(),
                ..Self::default()
            },
        ]
    }
}

/// 一组具名的工作区环境变量。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    /// 环境显示名。
    pub name: String,
    /// 按编辑顺序保存的变量。
    pub vars: Vec<Field>,
}

impl Environment {
    /// 创建含一行空白变量的环境。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: vec![Field::default()],
        }
    }
    /// 尚未保存环境时使用的初始列表。
    pub fn defaults() -> Vec<Self> {
        vec![Self::new("本地环境"), Self::new("测试环境")]
    }
}

/// 跳过空行和行首注释，识别 GraphQL 操作；匿名操作视为查询。
pub fn graphql_operation(query: &str) -> &'static str {
    let first = query
        .lines()
        .map(str::trim_start)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default();
    match first
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
    {
        Some("subscription") => "subscription",
        Some("mutation") => "mutation",
        _ => "query",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_credentials_and_local_files_never_cross_the_json_boundary() {
        let stored = serde_json::json!({
            "token": "token-value", "cookie": "session=value", "file": "/local/file",
            "connection": {"password": "password-value"},
            "uploads": [{"key": "avatar", "path": "/local/avatar"}]
        });
        let mut draft: Draft = serde_json::from_value(stored).unwrap();
        assert!(draft.token.is_empty() && draft.cookie.is_empty());
        assert!(draft.connection.password.is_empty());
        assert!(draft.file.is_none() && draft.uploads[0].path.is_none());

        draft.token = "new-token".into();
        draft.cookie = "session=new".into();
        draft.connection.password = "new-password".into();
        draft.file = Some("/new/file".into());
        draft.uploads[0].path = Some("/new/avatar".into());
        let saved = serde_json::to_value(draft).unwrap();
        for key in [
            "/token",
            "/cookie",
            "/file",
            "/connection/password",
            "/uploads/0/path",
        ] {
            assert!(saved.pointer(key).is_none(), "不应保存 {key}");
        }
        assert_eq!(saved["uploads"][0]["key"], "avatar");
    }
}
