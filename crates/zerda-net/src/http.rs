mod uploads;
use crate::checks::{self, Outcome};
use std::borrow::Cow;
use std::fmt::Write;
use std::time::{Duration, Instant};

use reqwest::{Client, Method, Request, Url, header};
use serde_json::Value;

use zerda_core::model::{Auth, Body, Draft, Field};

pub const PREVIEW_LIMIT: usize = 512 * 1024;

pub struct Reply {
    pub status: reqwest::StatusCode,
    pub elapsed: Duration,
    pub bytes: usize,
    pub truncated: bool,
    pub headers: String,
    pub text: String,
    pub pretty: Option<String>,
    pub binary: Option<Vec<u8>>,
    pub redirects: usize,
    pub checks: Vec<Outcome>,
}

impl Reply {
    pub fn passed(&self) -> bool {
        if self.checks.is_empty() {
            self.status.is_success()
        } else {
            self.checks.iter().all(|c| c.failure.is_none())
        }
    }
    pub fn complete_body(&self) -> Option<&[u8]> {
        (!self.truncated).then(|| self.binary.as_deref().unwrap_or(self.text.as_bytes()))
    }
}

pub fn client() -> reqwest::Result<Client> {
    Client::builder()
        .user_agent(concat!("Zerda/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .build()
}

// Resolve each placeholder once. A variable containing braces is still a literal value.
pub fn expand<'a>(mut text: &'a str, vars: &[Field]) -> Result<Cow<'a, str>, String> {
    if !text.contains("{{") {
        return Ok(Cow::Borrowed(text));
    }
    let mut out = String::new();
    while let Some((prefix, tail)) = text.split_once("{{") {
        out.push_str(prefix);
        let (name, rest) = tail.split_once("}}").ok_or("变量缺少结束标记 }}")?;
        let name = name.trim();
        let field = vars
            .iter()
            .find(|v| v.enabled && !name.is_empty() && v.key.trim() == name)
            .ok_or_else(|| format!("未设置变量：{name}"))?;
        out.push_str(&field.value);
        text = rest;
    }
    out.push_str(text);
    Ok(Cow::Owned(out))
}

pub fn fields<'a>(
    items: &'a [Field],
    vars: &[Field],
) -> impl Iterator<Item = Result<(&'a str, Cow<'a, str>), String>> {
    items.iter().filter(|item| item.active()).map(|item| {
        let key = item.key.trim();
        if key.is_empty() {
            return Err("请填写已启用行的键名".into());
        }
        Ok((key, expand(&item.value, vars)?))
    })
}

pub fn error(err: reqwest::Error) -> String {
    if err.is_timeout() {
        return "请求超时，请检查网络或调整超时时间".into();
    }
    let reason = if err.is_connect() {
        "连接失败"
    } else {
        "请求失败"
    };
    let err = err.without_url();
    let mut cause = &err as &dyn std::error::Error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    format!("{reason}：{cause}")
}

fn prepare(
    client: &Client,
    draft: &Draft,
    vars: &[Field],
) -> Result<reqwest::RequestBuilder, String> {
    let mut url = Url::parse(&expand(draft.url.trim(), vars)?)
        .map_err(|_| "请输入完整的 http:// 或 https:// 地址")?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("仅支持 HTTP 和 HTTPS 地址".into());
    }
    for pair in fields(&draft.params, vars) {
        let (key, value) = pair?;
        url.query_pairs_mut().append_pair(key, &value);
    }
    let method = Method::from_bytes(draft.method.as_bytes()).map_err(|_| "无效的请求方法")?;
    let mut req = client
        .request(method, url)
        .timeout(Duration::from_secs(draft.timeout.clamp(1, 300).into()));
    let mut has_type = false;
    for pair in fields(&draft.headers, vars) {
        let (key, value) = pair?;
        let name = header::HeaderName::from_bytes(key.as_bytes())
            .map_err(|_| format!("请求头名称无效：{key}"))?;
        if name == header::AUTHORIZATION && matches!(draft.auth, Auth::Bearer | Auth::Basic) {
            return Err("请只在一处设置 Authorization".into());
        }
        if draft.auth == Auth::ApiKey && name.as_str().eq_ignore_ascii_case(draft.api_key.trim()) {
            return Err("认证中的 API Key 与请求头重名".into());
        }
        let value =
            header::HeaderValue::from_str(&value).map_err(|_| format!("请求头内容无效：{key}"))?;
        if name == header::COOKIE && !draft.cookie.is_empty() {
            return Err("请只在一处设置 Cookie".into());
        }
        if matches!(draft.body, Body::Multipart | Body::File)
            && matches!(name, header::CONTENT_LENGTH | header::TRANSFER_ENCODING)
        {
            return Err("上传时请移除手动设置的传输长度和编码".into());
        }
        if name == header::CONTENT_TYPE && draft.body == Body::Multipart {
            return Err("请移除 Content-Type，上传时会自动生成 multipart 边界".into());
        }
        has_type |= name == header::CONTENT_TYPE;
        req = req.header(name, value);
    }
    if !draft.cookie.is_empty() {
        req = req.header(header::COOKIE, expand(&draft.cookie, vars)?.as_ref());
    }
    match draft.auth {
        Auth::None => {}
        Auth::Basic => {
            req = req.basic_auth(
                expand(&draft.connection.username, vars)?,
                Some(expand(&draft.connection.password, vars)?),
            );
        }
        Auth::Bearer | Auth::ApiKey => {
            let token = expand(draft.token.trim(), vars)?;
            if token.trim().is_empty() {
                return Err("请在认证中填写令牌或密钥".into());
            }
            if draft.auth == Auth::Bearer {
                req = req.bearer_auth(token);
            } else {
                let key = draft.api_key.trim();
                if key.is_empty() {
                    return Err("请填写 API Key 的请求头名称".into());
                }
                req = req.header(key, token.as_ref());
            }
        }
    }
    if !has_type && matches!(draft.body, Body::Json | Body::GraphQL) {
        req = req.header(header::CONTENT_TYPE, "application/json");
    }
    Ok(req)
}

pub fn build(client: &Client, draft: &Draft, vars: &[Field]) -> Result<Request, String> {
    let req = prepare(client, draft, vars)?;
    let req = match draft.body {
        Body::Multipart | Body::File => {
            return Err("上传请求请直接发送，暂不支持复制为 cURL".into());
        }
        Body::None => req,
        Body::Form => req.form(&fields(&draft.form, vars).collect::<Result<Vec<_>, _>>()?),
        Body::Text | Body::Json => {
            let text = expand(&draft.content, vars)?;
            if draft.body == Body::Json {
                serde_json::from_str::<serde::de::IgnoredAny>(&text)
                    .map_err(|e| format!("JSON 格式错误：{e}"))?;
            }
            req.body(text.into_owned())
        }
        Body::GraphQL => {
            let query = expand(&draft.content, vars)?;
            if query.trim().is_empty() {
                return Err("请输入 GraphQL 查询".into());
            }
            let variables = if draft.graphql_variables.trim().is_empty() {
                serde_json::Map::new()
            } else {
                serde_json::from_str(&expand(&draft.graphql_variables, vars)?)
                    .map_err(|e| format!("GraphQL 变量需要 JSON 对象：{e}"))?
            };
            req.body(serde_json::json!({"query": query, "variables": variables}).to_string())
        }
    };
    req.build().map_err(error)
}

async fn execute(
    client: &Client,
    mut request: Request,
    follow: bool,
) -> Result<(reqwest::Response, usize), String> {
    let mut count = 0;
    loop {
        let retry = if follow { request.try_clone() } else { None };
        let response = client.execute(request).await.map_err(error)?;
        let code = response.status().as_u16();
        let Some(mut next) = retry else {
            return Ok((response, count));
        };
        let location = response
            .headers()
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| response.url().join(s).ok());
        let Some(url) = location.filter(|u| {
            matches!(code, 301 | 302 | 303 | 307 | 308)
                && u.origin() == response.url().origin()
                && u.username().is_empty()
                && u.password().is_none()
        }) else {
            return Ok((response, count));
        };
        if count == 5 {
            return Err("已超过 5 次同源重定向".into());
        }
        if (code == 303 && next.method() != Method::HEAD)
            || (matches!(code, 301 | 302) && next.method() == Method::POST)
        {
            *next.method_mut() = Method::GET;
            *next.body_mut() = None;
            for key in [
                header::CONTENT_TYPE,
                header::CONTENT_LENGTH,
                header::TRANSFER_ENCODING,
                header::CONTENT_ENCODING,
            ] {
                next.headers_mut().remove(key);
            }
        }
        *next.url_mut() = url;
        request = next;
        count += 1;
    }
}
pub async fn send(client: &Client, draft: &Draft, vars: &[Field]) -> Result<Reply, String> {
    let timeout = Duration::from_secs(draft.timeout.clamp(1, 300).into());
    tokio::time::timeout(timeout, send_inner(client, draft, vars))
        .await
        .map_err(|_| "请求超时，请检查网络或调整超时时间")?
}

async fn send_inner(client: &Client, draft: &Draft, vars: &[Field]) -> Result<Reply, String> {
    let upload = matches!(draft.body, Body::Multipart | Body::File);
    let req = if upload {
        uploads::build(prepare(client, draft, vars)?, draft, vars).await?
    } else {
        build(client, draft, vars)?
    };
    let start = Instant::now();
    let (mut response, redirects) = execute(client, req, draft.follow_redirects && !upload).await?;
    let mut data = Vec::new();
    let mut truncated = false;
    while let Some(chunk) = response.chunk().await.map_err(error)? {
        let remaining = PREVIEW_LIMIT - data.len();
        data.extend_from_slice(&chunk[..remaining.min(chunk.len())]);
        if chunk.len() > remaining {
            truncated = true;
            break;
        }
    }
    let elapsed = start.elapsed();
    let mut headers = String::new();
    for (key, value) in response.headers() {
        let _ = writeln!(
            headers,
            "{key}: {}",
            String::from_utf8_lossy(value.as_bytes())
        );
    }
    let bytes = data.len();
    let (text, binary) = match String::from_utf8(data) {
        Ok(text) => (text, None),
        Err(err) if truncated => (String::from_utf8_lossy(err.as_bytes()).into_owned(), None),
        Err(err) => (String::new(), Some(err.into_bytes())),
    };
    let pretty = if !truncated && bytes <= 64 * 1024 {
        serde_json::from_str::<Value>(&text)
            .ok()
            .filter(|v| v.is_object() || v.is_array())
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
            .filter(|pretty| pretty.len() <= PREVIEW_LIMIT)
    } else {
        None
    };
    let mut reply = Reply {
        status: response.status(),
        elapsed,
        bytes,
        truncated,
        headers,
        text,
        pretty,
        binary,
        redirects,
        checks: Vec::new(),
    };
    reply.checks = checks::evaluate(&draft.checks, vars, &reply);
    Ok(reply)
}

pub fn curl(client: &Client, d: &Draft, vars: &[Field]) -> Result<String, String> {
    let req = build(client, d, vars)?;
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let mut code = format!("curl -X {}", quote(req.method().as_str()));
    for (name, value) in req.headers() {
        let value = value.to_str().map_err(|_| "请求头无法转换为文本")?;
        let _ = write!(code, " -H {}", quote(&format!("{name}: {value}")));
    }
    if let Some(bytes) = req.body().and_then(reqwest::Body::as_bytes) {
        let _ = write!(
            code,
            " --data-raw {}",
            quote(&String::from_utf8_lossy(bytes))
        );
    }
    let _ = write!(code, " --url {}", quote(req.url().as_str()));
    Ok(code)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_and_disabled_variables() {
        let vars = [Field {
            key: "host".into(),
            enabled: false,
            value: "disabled".into(),
        }];
        assert!(expand("https://{{host}}/", &vars).is_err());
        assert!(expand("{{missing}}", &vars).is_err());
    }

    #[test]
    fn expansion_is_single_pass() {
        let vars = [Field {
            key: "name".into(),
            enabled: true,
            value: "{{other}}".into(),
        }];
        assert_eq!(
            expand("{{name}}-{{ name }}", &vars).unwrap(),
            "{{other}}-{{other}}"
        );
    }

    #[test]
    fn builds_graphql_json_object() {
        let mut draft = Draft::examples()[2].clone();
        draft.graphql_variables = r#"{"page":2}"#.into();
        let req = build(&client().unwrap(), &draft, &[]).unwrap();
        let body: Value = serde_json::from_slice(req.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["query"], draft.content);
        assert_eq!(body["variables"]["page"], 2);
        assert_eq!(req.headers()[header::CONTENT_TYPE], "application/json");
    }

    #[test]
    fn validation_happens_before_network_io() {
        let client = client().unwrap();
        let mut draft = Draft::examples()[1].clone();
        draft.content = "{".into();
        assert!(build(&client, &draft, &[]).is_err());
        draft.body = Body::None;
        draft.headers[0].key = "bad key".into();
        assert!(build(&client, &draft, &[]).is_err());
        draft.headers.clear();
        draft.url = "file:///path".into();
        assert!(build(&client, &draft, &[]).is_err());
    }
}
