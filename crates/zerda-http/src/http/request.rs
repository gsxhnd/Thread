//! 普通请求、cURL 导出与 GraphQL 订阅共用的校验和编码。这里不打开文件或连接。
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, header};
use percent_encoding::percent_decode_str;
use url::{Url, form_urlencoded};
use zerda_model::{Auth, Body, Draft, Field};

use super::{expand, fields};

/// 可重放的请求。None 表示没有正文，与显式发送空字符串区分。
pub type Request = http::Request<Option<Bytes>>;

pub(super) fn timeout(draft: &Draft) -> Duration {
    Duration::from_secs(draft.timeout.clamp(1, 300).into())
}

/// 在本地校验并编码普通请求；文件和 multipart 必须通过 [`super::send`] 发送。
pub fn build(draft: &Draft, vars: &[Field]) -> Result<Request, String> {
    let mut request = prepare(draft, vars)?;
    let body = match draft.body {
        Body::None => return Ok(request),
        Body::File | Body::Multipart => {
            return Err("上传请求请直接发送，暂不支持复制为 cURL".into());
        }
        Body::Form => {
            let mut form = form_urlencoded::Serializer::new(String::new());
            for pair in fields(&draft.form, vars) {
                let (key, value) = pair?;
                form.append_pair(key, &value);
            }
            form.finish()
        }
        Body::Text | Body::Json => {
            let text = expand(&draft.content, vars)?;
            if draft.body == Body::Json {
                serde_json::from_str::<serde::de::IgnoredAny>(&text)
                    .map_err(|e| format!("JSON 格式错误：{e}"))?;
            }
            text.into_owned()
        }
        Body::GraphQL => graphql_body(draft, vars)?,
    };
    *request.body_mut() = Some(body.into());
    Ok(request)
}

fn graphql_body(draft: &Draft, vars: &[Field]) -> Result<String, String> {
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
    Ok(serde_json::json!({"query": query, "variables": variables}).to_string())
}

pub(super) fn prepare(draft: &Draft, vars: &[Field]) -> Result<Request, String> {
    let mut url = Url::parse(&expand(draft.url.trim(), vars)?)
        .map_err(|_| "请输入完整的 http:// 或 https:// 地址")?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err("仅支持 HTTP 和 HTTPS 地址".into());
    }
    url.set_fragment(None);
    for pair in fields(&draft.params, vars) {
        let (key, value) = pair?;
        url.query_pairs_mut().append_pair(key, &value);
    }
    let method = Method::from_bytes(draft.method.as_bytes()).map_err(|_| "无效的请求方法")?;
    let mut headers = HeaderMap::new();
    for pair in fields(&draft.headers, vars) {
        let (key, value) = pair?;
        let name = header_name(key)?;
        let mut value =
            HeaderValue::from_str(&value).map_err(|_| format!("请求头内容无效：{key}"))?;
        if matches!(
            name,
            header::AUTHORIZATION | header::COOKIE | header::PROXY_AUTHORIZATION
        ) {
            value.set_sensitive(true);
        }
        headers.try_append(name, value).map_err(|_| "请求头过多")?;
    }
    // 为认证、正文及传输层自动补齐的请求头预留空间。
    headers.try_reserve(8).map_err(|_| "请求头过多")?;
    apply_auth(&mut headers, &mut url, draft, vars)?;
    set_content_type(&mut headers, draft.body)?;
    let mut request = http::Request::builder()
        .method(method)
        .uri(url.as_str())
        .extension(timeout(draft))
        .body(None)
        .map_err(|_| "请求地址无效")?;
    *request.headers_mut() = headers;
    Ok(request)
}

fn set_content_type(headers: &mut HeaderMap, body: Body) -> Result<(), String> {
    if matches!(body, Body::Multipart | Body::File)
        && (headers.contains_key(header::CONTENT_LENGTH)
            || headers.contains_key(header::TRANSFER_ENCODING))
    {
        return Err("上传时请移除手动设置的传输长度和编码".into());
    }
    let mime = match body {
        Body::Multipart if headers.contains_key(header::CONTENT_TYPE) => {
            return Err("请移除 Content-Type，上传时会自动生成 multipart 边界".into());
        }
        Body::Json | Body::GraphQL => "application/json",
        Body::Form => "application/x-www-form-urlencoded",
        Body::File => "application/octet-stream",
        _ => return Ok(()),
    };
    headers
        .entry(header::CONTENT_TYPE)
        .or_insert(HeaderValue::from_static(mime));
    Ok(())
}

fn header_name(key: &str) -> Result<HeaderName, String> {
    HeaderName::from_bytes(key.as_bytes()).map_err(|_| format!("请求头名称无效：{key}"))
}

fn insert_secret(headers: &mut HeaderMap, name: HeaderName, value: &str) -> Result<(), String> {
    if headers.contains_key(&name) {
        return Err(format!("请只在一处设置 {name}"));
    }
    let mut value = HeaderValue::from_str(value).map_err(|_| format!("请求头内容无效：{name}"))?;
    value.set_sensitive(true);
    headers.insert(name, value);
    Ok(())
}

fn basic(headers: &mut HeaderMap, user: &str, password: &str) -> Result<(), String> {
    let encoded = STANDARD.encode(format!("{user}:{password}"));
    insert_secret(headers, header::AUTHORIZATION, &format!("Basic {encoded}"))
}

fn apply_auth(
    headers: &mut HeaderMap,
    url: &mut Url,
    draft: &Draft,
    vars: &[Field],
) -> Result<(), String> {
    // 从地址中移除凭据，避免连接器或错误消息记录 URL 中的密码。
    if !url.username().is_empty() || url.password().is_some() {
        let user = percent_decode_str(url.username())
            .decode_utf8()
            .map_err(|_| "用户名需要 UTF-8 编码")?;
        let password = percent_decode_str(url.password().unwrap_or_default())
            .decode_utf8()
            .map_err(|_| "密码需要 UTF-8 编码")?;
        basic(headers, &user, &password)?;
        url.set_username("").map_err(|_| "无效的请求地址")?;
        url.set_password(None).map_err(|_| "无效的请求地址")?;
    }
    if !draft.cookie.is_empty() {
        insert_secret(headers, header::COOKIE, &expand(&draft.cookie, vars)?)?;
    }
    match draft.auth {
        Auth::None => Ok(()),
        Auth::Basic => basic(
            headers,
            &expand(&draft.connection.username, vars)?,
            &expand(&draft.connection.password, vars)?,
        ),
        Auth::Bearer | Auth::ApiKey => {
            let token = expand(draft.token.trim(), vars)?;
            if token.trim().is_empty() {
                return Err("请在认证中填写令牌或密钥".into());
            }
            if draft.auth == Auth::Bearer {
                return insert_secret(headers, header::AUTHORIZATION, &format!("Bearer {token}"));
            }
            let key = draft.api_key.trim();
            if key.is_empty() {
                return Err("请填写 API Key 的请求头名称".into());
            }
            insert_secret(headers, header_name(key)?, &token)
        }
    }
}
