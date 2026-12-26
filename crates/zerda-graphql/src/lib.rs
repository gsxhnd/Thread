//! GraphQL schema discovery, selection-set completion and graphql-transport-ws.
#![deny(missing_docs)]

use std::collections::BTreeMap;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use zerda_http::http::{self, LimitedBody};
use zerda_model::{Draft, Field, graphql_operation};

const SCHEMA_LIMIT: usize = 8 * 1024 * 1024;

/// 通过 HTTP 内省查询获取 Schema，使用独立于普通响应预览的大小上限。
pub async fn discover(
    client: &http::Client,
    mut draft: Draft,
    vars: &[Field],
) -> Result<GraphqlSchema, String> {
    draft.content = INTROSPECTION_QUERY.into();
    draft.graphql_variables.clear();
    let body = match http::fetch_limited(client, &draft, vars, SCHEMA_LIMIT).await? {
        LimitedBody::Complete(body) => body,
        LimitedBody::NonSuccess(status) => return Err(format!("Schema 请求失败：{status}")),
        LimitedBody::TooLarge => return Err("Schema 超过 8 MiB".into()),
    };
    schema_from_introspection(std::str::from_utf8(&body).map_err(|_| "Schema 需要 UTF-8 编码")?)
}

/// 使用 HTTP 请求中的地址、请求头和 JSON 正文建立订阅，逐条回调直到服务端完成。
pub async fn subscribe(
    request: http::Request,
    mut emit: impl FnMut(String),
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let body: Value = serde_json::from_slice(request.body().as_deref().ok_or("缺少订阅请求体")?)?;
    let mut url = url::Url::parse(&request.uri().to_string())?;
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    url.set_scheme(scheme).map_err(|_| "无效的订阅地址")?;
    let mut handshake = url.as_str().into_client_request()?;
    let mut params = serde_json::Map::new();
    for (name, value) in request.headers() {
        if matches!(
            name.as_str(),
            "host"
                | "content-length"
                | "content-type"
                | "connection"
                | "upgrade"
                | "transfer-encoding"
        ) || name.as_str().starts_with("sec-websocket-")
        {
            continue;
        }
        handshake.headers_mut().append(name, value.clone());
        params.insert(name.to_string(), Value::String(value.to_str()?.into()));
    }
    handshake.headers_mut().insert(
        "sec-websocket-protocol",
        ::http::HeaderValue::from_static("graphql-transport-ws"),
    );
    let timeout = request
        .extensions()
        .get::<std::time::Duration>()
        .copied()
        .unwrap_or(std::time::Duration::from_secs(30));
    let mut socket = tokio::time::timeout(timeout, async move {
        let (mut socket, _) = tokio_tungstenite::connect_async(handshake).await?;
        socket
            .send(Message::text(
                json!({"type":"connection_init","payload":params}).to_string(),
            ))
            .await?;
        while let Some(frame) = socket.next().await {
            let msg = frame?;
            if msg.is_ping() || msg.is_pong() {
                continue;
            }
            let frame: Value = serde_json::from_str(msg.to_text()?)?;
            match frame["type"].as_str() {
                Some("connection_ack") => {
                    return Ok::<_, Box<dyn std::error::Error + Send + Sync>>(socket);
                }
                Some("ping") => socket.send(Message::text(r#"{"type":"pong"}"#)).await?,
                _ => return Err(format!("订阅握手失败：{frame}").into()),
            }
        }
        Err("服务端提前关闭连接".into())
    })
    .await??;
    socket
        .send(Message::text(
            json!({"type":"subscribe","id":"1","payload":body}).to_string(),
        ))
        .await?;
    emit("已订阅".into());
    while let Some(msg) = socket.next().await {
        let msg = msg?;
        if msg.is_ping() || msg.is_pong() {
            continue;
        }
        if msg.is_close() {
            break;
        }
        let frame: Value = serde_json::from_str(msg.to_text()?)?;
        match frame["type"].as_str() {
            Some("ping") => socket.send(Message::text(r#"{"type":"pong"}"#)).await?,
            Some("next") => emit(format!("{:#}", frame["payload"])),
            Some("complete") => return Ok(()),
            Some("error") => return Err(frame["payload"].to_string().into()),
            _ => {}
        }
    }
    Err("订阅连接已断开".into())
}

/// 字段补全所需的内省查询，由 [`discover`] 发送。
pub const INTROSPECTION_QUERY: &str = r#"query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    subscriptionType { name }
    types {
      kind
      name
      fields(includeDeprecated: true) {
        name
        type { ...TypeRef }
      }
    }
  }
}

fragment TypeRef on __Type {
  kind
  name
  ofType {
    kind
    name
    ofType {
      kind
      name
      ofType { kind name }
    }
  }
}
"#;

/// One field on an object / interface / input type, after unwrapping List and Non-Null.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphqlField {
    /// 选择集中的字段名。
    pub name: String,
    /// Named type used to continue completion inside a selection set.
    pub named_type: String,
    /// Display form, including `!` and `[]`.
    pub type_label: String,
}

/// 内省返回的具名类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphqlType {
    /// Schema 中的类型名。
    pub name: String,
    /// 类型种类，如 `OBJECT` 或 `SCALAR`。
    pub kind: String,
    /// 可在该类型上选择的字段。
    pub fields: Vec<GraphqlField>,
}

/// Schema built from an introspection response. Used for field completion.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphqlSchema {
    /// 查询操作的根类型名。
    pub query: Option<String>,
    /// 变更操作的根类型名。
    pub mutation: Option<String>,
    /// 订阅操作的根类型名。
    pub subscription: Option<String>,
    /// 按名称索引的类型，不含 `__` 开头的内省类型。
    pub types: BTreeMap<String, GraphqlType>,
}

/// 光标所在选择集的字段补全项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldCompletion {
    /// 候选字段名。
    pub label: String,
    /// 包含列表和非空标记的返回类型。
    pub detail: String,
    /// 选中候选项后插入的文本。
    pub insert: String,
}

/// Parses a GraphQL introspection JSON body (`data.__schema` or a bare `__schema`).
pub fn schema_from_introspection(body: &str) -> Result<GraphqlSchema, String> {
    let value: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let schema = value
        .pointer("/data/__schema")
        .or_else(|| value.get("__schema"))
        .ok_or_else(|| "服务没有返回 __schema，请确认允许查询 Schema".to_string())?;

    let mut parsed = GraphqlSchema {
        query: schema
            .pointer("/queryType/name")
            .and_then(Value::as_str)
            .map(str::to_string),
        mutation: schema
            .pointer("/mutationType/name")
            .and_then(Value::as_str)
            .map(str::to_string),
        subscription: schema
            .pointer("/subscriptionType/name")
            .and_then(Value::as_str)
            .map(str::to_string),
        types: BTreeMap::new(),
    };

    let Some(types) = schema.get("types").and_then(Value::as_array) else {
        return Ok(parsed);
    };
    for item in types {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        if name.starts_with("__") {
            continue;
        }
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("OBJECT")
            .to_string();
        let mut fields = Vec::new();
        if let Some(list) = item.get("fields").and_then(Value::as_array) {
            for field in list {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let (type_label, named_type) = field
                    .get("type")
                    .map(unwrap_type)
                    .unwrap_or_else(|| (String::new(), String::new()));
                fields.push(GraphqlField {
                    name: field_name.to_string(),
                    named_type,
                    type_label,
                });
            }
        }
        parsed.types.insert(
            name.to_string(),
            GraphqlType {
                name: name.to_string(),
                kind,
                fields,
            },
        );
    }
    Ok(parsed)
}

/// Field suggestions for the selection set that contains the end of `query`.
pub fn complete_fields(schema: &GraphqlSchema, query: &str) -> Vec<FieldCompletion> {
    let root_name = match graphql_operation(query) {
        "mutation" => schema.mutation.as_deref(),
        "subscription" => schema.subscription.as_deref(),
        _ => schema.query.as_deref(),
    };
    let Some(root_name) = root_name else {
        return Vec::new();
    };
    if !schema.types.contains_key(root_name) {
        return Vec::new();
    }

    let tokens = graphql_tokens(query);
    let mut stack = vec![root_name.to_string()];
    let mut inside = false;
    let mut pending: Option<String> = None;
    let mut fragment_type: Option<String> = None;
    let mut paren = 0_i32;

    for token in &tokens {
        if paren > 0 {
            match token {
                GqlToken::LParen => paren += 1,
                GqlToken::RParen => paren -= 1,
                _ => {}
            }
            continue;
        }
        match token {
            GqlToken::LParen => paren += 1,
            GqlToken::RParen => {}
            GqlToken::Ident(_) if !inside => {}
            GqlToken::LBrace if !inside => {
                inside = true;
                pending = None;
            }
            GqlToken::Ident(name) if name == "on" => {
                pending = Some(name.clone());
            }
            GqlToken::Ident(name) => {
                if pending.as_deref() == Some("on") {
                    fragment_type = Some(name.clone());
                    pending = None;
                } else {
                    pending = Some(name.clone());
                }
            }
            GqlToken::LBrace => {
                if let Some(type_name) = fragment_type.take() {
                    if schema.types.contains_key(&type_name) {
                        stack.push(type_name);
                    }
                    pending = None;
                } else if let Some(field) = pending.take()
                    && let Some(named) = field_named_type(schema, stack.last(), &field)
                {
                    stack.push(named);
                }
            }
            GqlToken::RBrace => {
                if stack.len() > 1 {
                    stack.pop();
                }
                pending = None;
                fragment_type = None;
            }
        }
    }

    let prefix = match pending {
        Some(name) if name != "on" && query.ends_with(&name) => name,
        _ => String::new(),
    };
    let Some(type_name) = stack.last() else {
        return Vec::new();
    };
    let Some(ty) = schema.types.get(type_name) else {
        return Vec::new();
    };
    ty.fields
        .iter()
        .filter(|field| prefix.is_empty() || field.name.starts_with(&prefix))
        .take(16)
        .map(|field| FieldCompletion {
            label: field.name.clone(),
            detail: field.type_label.clone(),
            insert: field.name.clone(),
        })
        .collect()
}

fn field_named_type(
    schema: &GraphqlSchema,
    parent: Option<&String>,
    field: &str,
) -> Option<String> {
    let parent = parent?;
    let named = schema
        .types
        .get(parent)?
        .fields
        .iter()
        .find(|candidate| candidate.name == field)?
        .named_type
        .clone();
    if named.is_empty() || !schema.types.contains_key(&named) {
        None
    } else {
        Some(named)
    }
}

fn unwrap_type(value: &Value) -> (String, String) {
    let mut display = String::new();
    let mut named = String::new();
    walk_type(value, &mut display, &mut named);
    (display, named)
}

fn walk_type(value: &Value, display: &mut String, named: &mut String) {
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "NON_NULL" => {
            if let Some(inner) = value.get("ofType") {
                walk_type(inner, display, named);
            }
            display.push('!');
        }
        "LIST" => {
            display.push('[');
            if let Some(inner) = value.get("ofType") {
                walk_type(inner, display, named);
            }
            display.push(']');
        }
        _ => {
            if let Some(name) = value.get("name").and_then(Value::as_str) {
                named.clear();
                named.push_str(name);
                display.push_str(name);
            }
        }
    }
}

#[derive(Debug)]
enum GqlToken {
    Ident(String),
    LBrace,
    RBrace,
    LParen,
    RParen,
}

fn graphql_tokens(query: &str) -> Vec<GqlToken> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = query.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '#' {
            index += 1;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if ch == '"' {
            index += 1;
            let block = index + 1 < chars.len() && chars[index] == '"' && chars[index + 1] == '"';
            if block {
                index += 2;
                while index + 2 < chars.len()
                    && !(chars[index] == '"' && chars[index + 1] == '"' && chars[index + 2] == '"')
                {
                    index += 1;
                }
                index = (index + 3).min(chars.len());
            } else {
                while index < chars.len() && chars[index] != '"' {
                    if chars[index] == '\\' {
                        index += 1;
                    }
                    index += 1;
                }
                index = (index + 1).min(chars.len());
            }
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            tokens.push(GqlToken::Ident(chars[start..index].iter().collect()));
            continue;
        }
        match ch {
            '{' => tokens.push(GqlToken::LBrace),
            '}' => tokens.push(GqlToken::RBrace),
            '(' => tokens.push(GqlToken::LParen),
            ')' => tokens.push(GqlToken::RParen),
            _ => {}
        }
        index += 1;
    }
    tokens
}

#[cfg(test)]
fn select_graphql_protocol(
    _request: &tokio_tungstenite::tungstenite::handshake::server::Request,
    mut response: tokio_tungstenite::tungstenite::handshake::server::Response,
) -> Result<
    tokio_tungstenite::tungstenite::handshake::server::Response,
    tokio_tungstenite::tungstenite::handshake::server::ErrorResponse,
> {
    response.headers_mut().insert(
        "sec-websocket-protocol",
        tokio_tungstenite::tungstenite::http::HeaderValue::from_static("graphql-transport-ws"),
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anonymous_selection_is_a_query() {
        assert_eq!(graphql_operation("{ hello }"), "query");
        assert_eq!(graphql_operation("mutation Add { add }"), "mutation");
        assert_eq!(
            graphql_operation("# note\nsubscription OnEvent { event }"),
            "subscription"
        );
    }

    #[test]
    fn completion_follows_the_open_selection_set() {
        let body = r#"{
          "data": {"__schema": {
            "queryType": {"name": "Query"},
            "mutationType": null,
            "subscriptionType": null,
            "types": [
              {"kind":"OBJECT","name":"Query","fields":[
                {"name":"user","args":[],"type":{"kind":"OBJECT","name":"User","ofType":null}}
              ]},
              {"kind":"OBJECT","name":"User","fields":[
                {"name":"id","args":[],"type":{"kind":"SCALAR","name":"ID","ofType":null}},
                {"name":"name","args":[],"type":{"kind":"NON_NULL","name":null,"ofType":{"kind":"SCALAR","name":"String","ofType":null}}}
              ]}
            ]
          }}
        }"#;
        let schema = schema_from_introspection(body).unwrap();
        let hits = complete_fields(&schema, "query { user { na");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].insert, "name");
        assert_eq!(hits[0].detail, "String!");
        let root = complete_fields(&schema, "query { ");
        assert_eq!(root[0].insert, "user");
    }

    #[tokio::test]
    async fn subscription_receives_next_then_complete() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut draft = Draft::examples()[2].clone();
        draft.url = format!("http://{}/graphql", listener.local_addr().unwrap());
        draft.content = "subscription Events { tick }".into();
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_hdr_async(socket, select_graphql_protocol)
                .await
                .unwrap();
            let init = ws.next().await.unwrap().unwrap();
            assert!(init.to_text().unwrap().contains("connection_init"));
            ws.send(Message::text(r#"{"type":"connection_ack"}"#))
                .await
                .unwrap();
            let sub = ws.next().await.unwrap().unwrap();
            assert!(sub.to_text().unwrap().contains("subscription Events"));
            for text in [
                r#"{"type":"next","id":"1","payload":{"data":{"tick":17}}}"#,
                r#"{"type":"complete","id":"1"}"#,
            ] {
                ws.send(Message::text(text)).await.unwrap();
            }
        });
        let req = http::build(&draft, &[]).unwrap();
        let mut events = vec![];
        subscribe(req, |event| events.push(event)).await.unwrap();
        server.await.unwrap();
        assert_eq!(events.len(), 2);
        assert!(events[1].contains("17"));
    }
}
