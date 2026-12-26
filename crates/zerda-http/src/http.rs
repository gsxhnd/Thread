//! HTTP 请求、响应预览和断言。传输层只负责网络 I/O。
mod request;
mod transport;
mod uploads;

use std::borrow::Cow;
use std::fmt::Write;
use std::time::{Duration, Instant};

pub use http::StatusCode;
use serde_json::Value;
use zerda_model::{Body, Draft, Field};

use crate::checks::{self, Outcome};
pub use request::{Request, build};
use transport::read_body;
pub use transport::{Client, client};

/// 普通响应预览最多保留的解压后字节数。
pub const PREVIEW_LIMIT: usize = 512 * 1024;

/// 最终 HTTP 响应的预览及断言结果。非 2xx 状态也会返回预览。
pub struct Reply {
    /// 最后一次请求的状态码。
    pub status: StatusCode,
    /// 从开始发送到读完预览的耗时。
    pub elapsed: Duration,
    /// 实际保留的字节数，不一定是完整响应的长度。
    pub bytes: usize,
    /// 解压后的正文是否超过预览上限。
    pub truncated: bool,
    /// 逐行显示的响应头。
    pub headers: String,
    /// UTF-8 正文；截断时无效的字节序列用替代字符显示。
    pub text: String,
    /// 未截断且适合格式化的 JSON 对象或数组。
    pub pretty: Option<String>,
    /// 未截断且无法按 UTF-8 解码时保留的原始字节。
    pub binary: Option<Vec<u8>>,
    /// 实际跟随的同源重定向次数。
    pub redirects: usize,
    /// 针对最终响应执行的断言。
    pub checks: Vec<Outcome>,
}

impl Reply {
    /// 有断言时要求全部通过，否则检查状态码是否为 2xx。
    pub fn passed(&self) -> bool {
        if self.checks.is_empty() {
            self.status.is_success()
        } else {
            self.checks.iter().all(|c| c.failure.is_none())
        }
    }

    /// 返回可导出的完整正文，截断时返回 `None`。
    pub fn complete_body(&self) -> Option<&[u8]> {
        (!self.truncated).then(|| self.binary.as_deref().unwrap_or(self.text.as_bytes()))
    }
}

/// 只替换一次占位符，变量值中包含的花括号保持原样。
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

/// 按原顺序解析启用的字段，校验键名并展开字段值中的变量。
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

async fn with_timeout<T>(
    draft: &Draft,
    task: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(request::timeout(draft), task)
        .await
        .map_err(|_| "请求超时，请检查网络或调整超时时间")?
}

/// 发送草稿并生成响应预览。文件和 multipart 请求不会因重定向而重放。
pub async fn send(client: &Client, draft: &Draft, vars: &[Field]) -> Result<Reply, String> {
    with_timeout(draft, send_inner(client, draft, vars)).await
}

/// 需要完整正文的调用方不能把截断的预览当作有效响应。
#[derive(Debug)]
pub enum LimitedBody {
    /// 成功状态下的完整正文。
    Complete(Vec<u8>),
    /// 非 2xx 状态，不读取正文。
    NonSuccess(StatusCode),
    /// 正文超限，丢弃已读取的部分。
    TooLarge,
}

/// 发送一次普通请求，不跟随重定向。仅对成功状态读取正文，限制解压后的字节数。
/// 请求校验、网络和超时错误通过 `Err` 返回，超时包括读取正文的时间。
pub async fn fetch_limited(
    client: &Client,
    draft: &Draft,
    vars: &[Field],
    limit: usize,
) -> Result<LimitedBody, String> {
    let request = build(draft, vars)?;
    with_timeout(draft, async {
        let (mut response, _) = client.execute(request, false).await?;
        if !response.status().is_success() {
            return Ok(LimitedBody::NonSuccess(response.status()));
        }
        let (body, truncated) = read_body(&mut response, limit).await?;
        if truncated {
            Ok(LimitedBody::TooLarge)
        } else {
            Ok(LimitedBody::Complete(body))
        }
    })
    .await
}

async fn send_inner(client: &Client, draft: &Draft, vars: &[Field]) -> Result<Reply, String> {
    let start;
    let (mut response, redirects) = if matches!(draft.body, Body::Multipart | Body::File) {
        let request = uploads::build(draft, vars).await?;
        start = Instant::now();
        (client.send_once(request).await?, 0)
    } else {
        let request = build(draft, vars)?;
        start = Instant::now();
        client.execute(request, draft.follow_redirects).await?
    };
    let (data, truncated) = read_body(&mut response, PREVIEW_LIMIT).await?;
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

/// 导出 cURL 命令，结果包含展开后的环境变量和认证信息。
pub fn curl(draft: &Draft, vars: &[Field]) -> Result<String, String> {
    let req = build(draft, vars)?;
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let mut code = format!("curl -X {}", quote(req.method().as_str()));
    for (name, value) in req.headers() {
        let value = value.to_str().map_err(|_| "请求头无法转换为文本")?;
        let _ = write!(code, " -H {}", quote(&format!("{name}: {value}")));
    }
    if let Some(bytes) = req.body() {
        let _ = write!(
            code,
            " --data-raw {}",
            quote(&String::from_utf8_lossy(bytes))
        );
    }
    let _ = write!(code, " --url {}", quote(&req.uri().to_string()));
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::http::header;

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
        let req = build(&draft, &[]).unwrap();
        let body: Value = serde_json::from_slice(req.body().as_deref().unwrap()).unwrap();
        assert_eq!(body["query"], draft.content);
        assert_eq!(body["variables"]["page"], 2);
        assert_eq!(req.headers()[header::CONTENT_TYPE], "application/json");
    }

    #[test]
    fn validation_happens_before_network_io() {
        let mut draft = Draft::examples()[1].clone();
        draft.content = "{".into();
        assert!(build(&draft, &[]).is_err());
        draft.body = Body::None;
        draft.headers[0].key = "bad key".into();
        assert!(build(&draft, &[]).is_err());
        draft.headers.clear();
        draft.url = "file:///path".into();
        assert!(build(&draft, &[]).is_err());
    }
}
