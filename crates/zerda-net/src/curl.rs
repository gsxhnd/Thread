//! Import a single cURL command as data. No shell, file access or network calls.
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Url, header};
use url::form_urlencoded;
use zerda_core::model::{Auth, Body, Draft, Field};

pub fn parse(input: &str) -> Result<Draft, String> {
    if input.contains('\0') || input.len() > 1024 * 1024 {
        return Err("请粘贴 1 MiB 以内的文本命令".into());
    }
    let args = shlex::split(&input.replace("\r\n", "\n")).ok_or("请检查引号和转义符是否配对")?;
    let mut args = args.iter().map(String::as_str);
    if !matches!(args.next(), Some("curl" | "curl.exe")) {
        return Err("请粘贴以 curl 开头的命令（Bash 格式）".into());
    }
    let mut d = Draft {
        headers: Vec::new(),
        ..Default::default()
    };
    let mut method = None;
    let mut get = false;
    let mut data = Vec::new();
    let mut json = false;
    while let Some(arg) = args.next() {
        // shlex emits an empty word for a standalone backslash-newline.
        if arg.is_empty() {
            continue;
        }
        let (flag, inline) = option(arg);
        let mut value = || {
            inline
                .or_else(|| args.next())
                .ok_or_else(|| format!("{flag} 缺少参数"))
        };
        match flag {
            "-X" | "--request" => method = Some(value()?.to_ascii_uppercase()),
            "-I" | "--head" if inline.is_none() => method = Some("HEAD".into()),
            "-G" | "--get" if inline.is_none() => get = true,
            "-L" | "--location" if inline.is_none() => d.follow_redirects = true,
            "-s" | "-S" | "-sS" | "--silent" | "--show-error" | "-i" | "--include"
            | "--compressed"
                if inline.is_none() => {}
            "-H" | "--header" => {
                let (key, text) = value()?.split_once(':').ok_or("请按 名称: 值 填写请求头")?;
                add_header(&mut d, key.trim(), text.trim())?;
            }
            "-A" | "--user-agent" => add_header(&mut d, "User-Agent", value()?)?,
            "-e" | "--referer" => add_header(&mut d, "Referer", value()?)?,
            "-b" | "--cookie" => {
                let cookie = value()?;
                if !cookie.contains('=') {
                    return Err("不支持从文件读取 Cookie".into());
                }
                add_header(&mut d, "Cookie", cookie)?;
            }
            "-u" | "--user" => basic(&mut d, value()?)?,
            "-m" | "--max-time" => {
                d.timeout = value()?
                    .parse()
                    .ok()
                    .filter(|v| (1..=300).contains(v))
                    .ok_or("超时需为 1–300 的整数秒")?;
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--json" | "--data-ascii" => {
                let body = value()?;
                if flag != "--data-raw" && body.starts_with('@') {
                    return Err("不读取本地文件，请在请求体中选择文件".into());
                }
                json |= flag == "--json";
                data.push(body.to_owned());
            }
            "--data-urlencode" => {
                let (key, text) = value()?
                    .split_once('=')
                    .ok_or("--data-urlencode 仅支持 key=value")?;
                if key.contains('@') {
                    return Err("不支持从文件读取字段".into());
                }
                data.push(
                    form_urlencoded::Serializer::new(String::new())
                        .append_pair(key, text)
                        .finish(),
                );
            }
            "--url" => set_url(&mut d, value()?)?,
            _ if !arg.starts_with('-') => set_url(&mut d, arg)?,
            _ => {
                return Err(format!(
                    "暂不支持此 cURL 选项：{}",
                    flag.chars().take(36).collect::<String>()
                ));
            }
        }
    }
    let mut url = Url::parse(&d.url).map_err(|_| "需要完整的 HTTP(S) 地址")?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("请输入不含用户名和密码的 HTTP(S) 地址".into());
    }
    d.method = method.unwrap_or_else(|| {
        if data.is_empty() || get {
            "GET"
        } else {
            "POST"
        }
        .into()
    });
    if !matches!(
        d.method.as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    ) {
        return Err("不支持该 HTTP 方法".into());
    }
    if !data.is_empty() {
        let body = data.join(if json { "" } else { "&" });
        if get {
            let query = url
                .query()
                .map_or_else(|| body.clone(), |q| format!("{q}&{body}"));
            url.set_query(Some(&query));
        } else {
            set_body(&mut d, body, json)?;
        }
    }
    if let Some(pairs) = url.query().and_then(editable_pairs) {
        d.params = pairs;
        url.set_query(None);
    }
    d.url = url.into();
    if d.headers.is_empty() {
        d.headers.push(Field::default());
    }
    Ok(d)
}

fn option(arg: &str) -> (&str, Option<&str>) {
    if arg.starts_with("--")
        && let Some((flag, value)) = arg.split_once('=')
    {
        return (flag, Some(value));
    }
    if let Some((flag, value)) = arg.split_at_checked(2)
        && !value.is_empty()
        && matches!(flag, "-X" | "-H" | "-m" | "-A" | "-u" | "-d" | "-e" | "-b")
    {
        return (flag, Some(value));
    }
    (arg, None)
}

fn set_url(d: &mut Draft, url: &str) -> Result<(), String> {
    if !d.url.is_empty() || url.is_empty() {
        return Err("一次只能导入一条请求和一个 URL".into());
    }
    d.url = url.to_owned();
    Ok(())
}

fn basic(d: &mut Draft, value: &str) -> Result<(), String> {
    if d.auth != Auth::None {
        return Err("重复的认证信息".into());
    }
    let (username, password) = value.split_once(':').ok_or("Basic 认证需要 用户名:密码")?;
    d.auth = Auth::Basic;
    d.connection.username = username.to_owned();
    d.connection.password = password.to_owned();
    Ok(())
}

fn add_header(d: &mut Draft, key: &str, value: &str) -> Result<(), String> {
    let name = header::HeaderName::from_bytes(key.as_bytes()).map_err(|_| "无效的请求头名称")?;
    header::HeaderValue::from_str(value).map_err(|_| "无效的请求头内容")?;
    match name.as_str() {
        "content-length" | "transfer-encoding" => {}
        "cookie" => {
            if !d.cookie.is_empty() {
                d.cookie.push_str("; ");
            }
            d.cookie.push_str(value);
        }
        "authorization" | "x-api-key" => {
            if d.auth != Auth::None {
                return Err("重复的认证信息，请在导入后手动补充".into());
            }
            if name.as_str() == "x-api-key" {
                d.auth = Auth::ApiKey;
                d.token = value.into();
                return Ok(());
            }
            let (kind, token) = value.split_once(' ').ok_or("无效的 Authorization")?;
            if kind.eq_ignore_ascii_case("basic") {
                let bytes = STANDARD
                    .decode(token.trim())
                    .map_err(|_| "Basic 认证编码错误")?;
                return basic(
                    d,
                    std::str::from_utf8(&bytes).map_err(|_| "Basic 认证需要 UTF-8")?,
                );
            }
            if !kind.eq_ignore_ascii_case("bearer") {
                return Err("Authorization 仅支持 Bearer 和 Basic".into());
            }
            d.auth = Auth::Bearer;
            d.token = token.trim().into();
        }
        _ => d.headers.push(Field {
            key: name.to_string(),
            value: value.into(),
            enabled: true,
        }),
    }
    Ok(())
}

// Preserve original bytes when editing as key/value pairs would change the wire format.
fn editable_pairs(raw: &str) -> Option<Vec<Field>> {
    let mut encoded = form_urlencoded::Serializer::new(String::new());
    let mut fields = Vec::new();
    for (key, value) in form_urlencoded::parse(raw.as_bytes()) {
        if key.trim().is_empty() || key.trim() != key {
            return None;
        }
        encoded.append_pair(&key, &value);
        fields.push(Field {
            key: key.into_owned(),
            value: value.into_owned(),
            enabled: true,
        });
    }
    (!fields.is_empty() && encoded.finish() == raw).then_some(fields)
}

fn set_body(d: &mut Draft, body: String, json: bool) -> Result<(), String> {
    if json
        && !d
            .headers
            .iter()
            .any(|f| f.key.eq_ignore_ascii_case("accept"))
    {
        add_header(d, "Accept", "application/json")?;
    }
    let ty = d
        .headers
        .iter()
        .find(|h| h.key.eq_ignore_ascii_case("content-type"))
        .map(|h| {
            h.value
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
        });
    let default = if json {
        "application/json"
    } else {
        "application/x-www-form-urlencoded"
    };
    let mime = ty.as_deref().unwrap_or(default);
    if mime == "application/x-www-form-urlencoded"
        && let Some(form) = editable_pairs(&body)
    {
        d.body = Body::Form;
        d.form = form;
        return Ok(());
    }
    d.body = if mime == "application/json" || mime.ends_with("+json") {
        Body::Json
    } else {
        Body::Text
    };
    if ty.is_none() && d.body == Body::Text {
        add_header(d, "Content-Type", default)?;
    }
    d.content = body;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http;

    #[test]
    fn browser_command_imports_editable_fields_and_keeps_secrets_in_memory() {
        let d = parse(
            r#"curl 'https://example.org/users?page=1&tag=a&tag=b' \
            -H 'authorization: Bearer private-token' \
            -b 'sid=private-cookie' -H 'Content-Type: application/json; charset=utf-8' \
            --data-raw '{"title":"hello world"}' --compressed"#,
        )
        .unwrap();
        assert_eq!(d.url, "https://example.org/users");
        assert_eq!(d.params.len(), 3);
        assert_eq!(d.method, "POST");
        assert_eq!(d.body, Body::Json);
        assert!(!serde_json::to_string(&d).unwrap().contains("private-"));
        let req = http::build(&http::client().unwrap(), &d, &[]).unwrap();
        assert_eq!(req.headers()["cookie"], "sid=private-cookie");
        assert_eq!(req.headers()["authorization"], "Bearer private-token");
    }

    #[test]
    fn round_trips_exported_basic_and_shell_quotes() {
        let client = http::client().unwrap();
        let d = parse(r#"curl -XPATCH -u 'name:pass:word' --url=https://example.org -H'Content-Type: text/plain' -d "it's ready""#).unwrap();
        let imported = parse(&http::curl(&client, &d, &[]).unwrap()).unwrap();
        assert_eq!(imported, d);
    }

    #[test]
    fn keeps_noncanonical_encoding_but_splits_standard_forms() {
        let d =
            parse("curl https://example.org/?sig=a%20b -d a=1 --data-urlencode 'q=a & b'").unwrap();
        assert!(d.url.ends_with("?sig=a%20b"));
        assert_eq!(d.body, Body::Form);
        assert_eq!(d.form[1].value, "a & b");
        let get = parse("curl -G -L -m10 https://example.org/ -d a=hello").unwrap();
        assert_eq!(get.method, "GET");
        assert_eq!(get.params[0].value, "hello");
        assert!(get.follow_redirects);
        assert_eq!(get.timeout, 10);
    }

    #[test]
    fn refuses_files_unsupported_options_and_multiple_requests() {
        for text in [
            "-d @file",
            "-H @file",
            "-K input",
            "-b cookies",
            "-k",
            "--next https://second.org",
            "https://second.org",
            "| sh",
            "-H 'unfinished",
        ] {
            assert!(
                parse(&format!("curl https://example.org {text}")).is_err(),
                "{text}"
            );
        }
        assert!(parse("curl file:///etc/hosts").is_err());
        assert!(parse("curl https://user:pass@example.org").is_err());
    }
}
