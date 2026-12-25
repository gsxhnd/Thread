use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub enabled: bool,
    pub key: String,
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
    pub fn active(&self) -> bool {
        self.enabled && (!self.key.trim().is_empty() || !self.value.is_empty())
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize, Hash)]
pub enum Body {
    #[default]
    None,
    Json,
    Text,
    Form,
    Multipart,
    File,
    GraphQL,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Protocol {
    #[default]
    Http,
    GraphQL,
    WebSocket,
    Mqtt,
    Grpc,
}
impl Protocol {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Http, "HTTP"),
        (Self::GraphQL, "GraphQL"),
        (Self::WebSocket, "WebSocket"),
        (Self::Mqtt, "MQTT"),
        (Self::Grpc, "gRPC"),
    ];
    pub fn live(self) -> bool {
        matches!(self, Self::WebSocket | Self::Mqtt | Self::Grpc)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub client_id: String,
    pub username: String,
    #[serde(skip)]
    pub password: String,
    pub topic: String,
    pub qos: u8,
    pub retain: bool,
    pub v5: bool,
    pub binary: bool,
    pub reconnect: bool,
    pub proto: String,
    pub service: String,
    pub rpc: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Auth {
    #[default]
    None,
    Bearer,
    Basic,
    ApiKey,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Upload {
    pub key: String,
    // Only paths explicitly selected in this session may be sent.
    #[serde(skip)]
    pub path: Option<std::path::PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CheckKind {
    #[default]
    Status,
    MaxTime,
    Contains,
    Header,
    Json,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub kind: CheckKind,
    pub key: String,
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub protocol: Protocol,
    pub group: String,
    pub connection: Connection,
    #[serde(alias = "bearer", deserialize_with = "read_auth")]
    pub auth: Auth,
    pub api_key: String,
    pub name: String,
    pub method: String,
    pub url: String,
    pub params: Vec<Field>,
    pub headers: Vec<Field>,
    pub body: Body,
    pub content: String,
    pub form: Vec<Field>,
    pub uploads: Vec<Upload>,
    #[serde(skip)]
    pub file: Option<std::path::PathBuf>,
    #[serde(skip)]
    pub cookie: String,
    pub checks: Vec<Check>,
    pub follow_redirects: bool,
    pub graphql_variables: String,
    #[serde(skip)]
    pub token: String,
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
    pub fn subscription(&self) -> bool {
        self.protocol == Protocol::GraphQL && graphql_operation(&self.content) == "subscription"
    }
    pub fn label(&self) -> &str {
        match self.protocol {
            Protocol::Http => &self.method,
            Protocol::GraphQL => "GQL",
            Protocol::WebSocket => "WS",
            Protocol::Mqtt => "MQTT",
            Protocol::Grpc => "gRPC",
        }
    }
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
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.group.to_lowercase().contains(query)
            || self.name.to_lowercase().contains(query)
            || self.url.to_lowercase().contains(query)
    }

    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            self.url.trim()
        } else {
            self.name.trim()
        }
    }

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
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Environment {
    pub name: String,
    pub vars: Vec<Field>,
}
impl Environment {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vars: vec![Field::default()],
        }
    }
    pub fn defaults() -> Vec<Self> {
        vec![Self::new("本地环境"), Self::new("测试环境")]
    }
}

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
