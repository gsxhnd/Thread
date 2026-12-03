//! HTTP send/cancel commands. Execution and history live in `thread-core`.

use std::sync::Arc;

use serde::Deserialize;
use tauri::State;
use thread_core::AppCore;
use thread_core::AppResult;
use thread_core::HttpSendPayload;
use thread_core::services::http::{HttpRequestConfig, HttpResponse};

type Core<'a> = State<'a, Arc<AppCore>>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpCancelPayload {
    pub task_id: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpCancelResult {
    pub cancelled: bool,
}

#[tauri::command]
pub async fn http_send(core: Core<'_>, payload: HttpSendPayload) -> AppResult<HttpResponse> {
    core.send_http(payload).await
}

#[tauri::command]
pub async fn http_cancel(
    core: Core<'_>,
    payload: HttpCancelPayload,
) -> AppResult<HttpCancelResult> {
    Ok(HttpCancelResult {
        cancelled: core.cancel_http(&payload.task_id),
    })
}

#[tauri::command]
pub async fn http_active_tasks(core: Core<'_>) -> AppResult<Vec<String>> {
    Ok(core.active_http_tasks())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodegenPayload {
    pub config: HttpRequestConfig,
    /// curl | javascript | python | go | java
    #[serde(default = "default_language")]
    pub language: String,
}

fn default_language() -> String {
    "curl".to_string()
}

#[tauri::command]
pub async fn http_codegen(payload: CodegenPayload) -> AppResult<String> {
    Ok(thread_app_codegen(&payload.config, &payload.language))
}

#[tauri::command]
pub async fn http_export_curl(payload: CodegenPayload) -> AppResult<String> {
    Ok(crate::curl::command(&payload.config))
}

/// Minimal snippet renderer kept in the Tauri layer; cURL uses the full
/// exporter shared with the import flow.
fn thread_app_codegen(config: &HttpRequestConfig, language: &str) -> String {
    match language.to_ascii_lowercase().as_str() {
        "javascript" | "js" => render_javascript(config),
        "python" | "py" => render_python(config),
        "go" | "golang" => render_go(config),
        "java" => render_java(config),
        _ => crate::curl::command(config),
    }
}

struct PreparedCall {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
    content_type: Option<String>,
}

fn prepare_call(config: &HttpRequestConfig) -> PreparedCall {
    let mut headers: Vec<(String, String)> = config
        .headers
        .iter()
        .filter(|header| header.enabled && !header.key.trim().is_empty())
        .map(|header| (header.key.clone(), header.value.clone()))
        .collect();
    let mut query: Vec<(String, String)> = config
        .query_params
        .iter()
        .filter(|param| param.enabled && !param.key.trim().is_empty())
        .map(|param| (param.key.clone(), param.value.clone()))
        .collect();

    match config.auth.kind.as_str() {
        "bearer" => {
            if let Some(token) = config
                .auth
                .token
                .as_deref()
                .filter(|token| !token.is_empty())
            {
                headers.push(("Authorization".into(), format!("Bearer {token}")));
            }
        }
        "basic" => {
            let username = config.auth.username.clone().unwrap_or_default();
            let password = config.auth.password.clone().unwrap_or_default();
            if !username.is_empty() || !password.is_empty() {
                headers.push((
                    "Authorization".into(),
                    format!("Basic {username}:{password}"),
                ));
            }
        }
        "apiKey" => {
            let key = config.auth.key.clone().unwrap_or_default();
            let value = config.auth.value.clone().unwrap_or_default();
            if !key.is_empty() {
                if config.auth.location.as_deref() == Some("query") {
                    query.push((key, value));
                } else {
                    headers.push((key, value));
                }
            }
        }
        _ => {}
    }

    let mut url = config.url.clone();
    if !query.is_empty() {
        let encoded: Vec<String> = query
            .iter()
            .map(|(key, value)| format!("{}={}", url_encode(key), url_encode(value)))
            .collect();
        let joiner = if url.contains('?') { "&" } else { "?" };
        url.push_str(joiner);
        url.push_str(&encoded.join("&"));
    }

    let has_content_type = headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let mut content_type = None;
    let body = match config.body.kind.as_str() {
        "json" => {
            if !has_content_type {
                content_type = Some("application/json".into());
            }
            (!config.body.content.is_empty()).then(|| config.body.content.clone())
        }
        "raw" => (!config.body.content.is_empty()).then(|| config.body.content.clone()),
        _ => None,
    };

    PreparedCall {
        method: config.method.to_uppercase(),
        url,
        headers,
        body,
        content_type,
    }
}

fn url_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char)
            }
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    encoded
}

fn render_javascript(config: &HttpRequestConfig) -> String {
    let call = prepare_call(config);
    let mut output = String::new();
    output.push_str("const response = await fetch(");
    output.push_str(&format!("{:?}, {{\n", call.url));
    output.push_str(&format!("  method: {:?},\n", call.method));
    if !call.headers.is_empty() || call.content_type.is_some() {
        output.push_str("  headers: {\n");
        for (key, value) in &call.headers {
            output.push_str(&format!("    {:?}: {:?},\n", key, value));
        }
        if let Some(content_type) = &call.content_type {
            output.push_str(&format!("    \"Content-Type\": {:?},\n", content_type));
        }
        output.push_str("  },\n");
    }
    if let Some(body) = &call.body {
        output.push_str(&format!("  body: {},\n", js_string(body)));
    }
    output.push_str("});\n");
    output.push_str("const data = await response.text();\n");
    output
}

fn js_string(value: &str) -> String {
    let mut output = String::from("`");
    for ch in value.chars() {
        match ch {
            '`' => output.push_str("\\`"),
            '$' => output.push_str("\\$"),
            '\\' => output.push_str("\\\\"),
            other => output.push(other),
        }
    }
    output.push('`');
    output
}

fn render_python(config: &HttpRequestConfig) -> String {
    let call = prepare_call(config);
    let mut output = String::new();
    output.push_str("import requests\n\n");
    output.push_str(&format!("url = {:?}\n", call.url));
    output.push_str("headers = {\n");
    for (key, value) in &call.headers {
        output.push_str(&format!("    {:?}: {:?},\n", key, value));
    }
    if let Some(content_type) = &call.content_type {
        output.push_str(&format!("    \"Content-Type\": {:?},\n", content_type));
    }
    output.push_str("}\n\n");
    output.push_str(&format!(
        "response = requests.request({:?}, url, headers=headers",
        call.method
    ));
    if let Some(body) = &call.body {
        output.push_str(&format!(", data={:?}", body));
    }
    output.push_str(")\nprint(response.status_code, response.text)\n");
    output
}

fn render_go(config: &HttpRequestConfig) -> String {
    let call = prepare_call(config);
    let mut output = String::new();
    output.push_str("package main\n\nimport (\n\t\"fmt\"\n\t\"io\"\n\t\"net/http\"\n");
    if call.body.is_some() {
        output.push_str("\t\"strings\"\n");
    }
    output.push_str(")\n\nfunc main() {\n");
    if let Some(body) = &call.body {
        output.push_str(&format!("\tpayload := strings.NewReader({:?})\n", body));
    }
    output.push_str(&format!(
        "\treq, err := http.NewRequest({:?}, {:?}, {}",
        call.method,
        call.url,
        if call.body.is_some() {
            "payload"
        } else {
            "nil"
        }
    ));
    output.push_str(")\n\tif err != nil {\n\t\tpanic(err)\n\t}\n");
    for (key, value) in &call.headers {
        output.push_str(&format!("\treq.Header.Set({:?}, {:?})\n", key, value));
    }
    if let Some(content_type) = &call.content_type {
        output.push_str(&format!(
            "\treq.Header.Set(\"Content-Type\", {:?})\n",
            content_type
        ));
    }
    output.push_str("\tresp, err := http.DefaultClient.Do(req)\n\tif err != nil {\n\t\tpanic(err)\n\t}\n\tdefer resp.Body.Close()\n\tbody, _ := io.ReadAll(resp.Body)\n\tfmt.Println(resp.Status, string(body))\n}\n");
    output
}

fn render_java(config: &HttpRequestConfig) -> String {
    let call = prepare_call(config);
    let mut output = String::new();
    output.push_str("import java.net.URI;\nimport java.net.http.HttpClient;\nimport java.net.http.HttpRequest;\nimport java.net.http.HttpResponse;\n\n");
    output.push_str("public class ThreadRequest {\n  public static void main(String[] args) throws Exception {\n");
    output.push_str("    HttpClient client = HttpClient.newHttpClient();\n");
    output.push_str(&format!(
        "    HttpRequest request = HttpRequest.newBuilder()\n        .uri(URI.create({:?}))\n",
        call.url
    ));
    output.push_str(&format!("        .method({:?}, ", call.method));
    if let Some(body) = &call.body {
        output.push_str(&format!(
            "HttpRequest.BodyPublishers.ofString({:?}))\n",
            body
        ));
    } else {
        output.push_str("HttpRequest.BodyPublishers.noBody())\n");
    }
    for (key, value) in &call.headers {
        output.push_str(&format!("        .header({:?}, {:?})\n", key, value));
    }
    if let Some(content_type) = &call.content_type {
        output.push_str(&format!(
            "        .header(\"Content-Type\", {:?})\n",
            content_type
        ));
    }
    output.push_str("        .build();\n");
    output.push_str("    HttpResponse<String> response = client.send(request, HttpResponse.BodyHandlers.ofString());\n");
    output.push_str("    System.out.println(response.statusCode());\n    System.out.println(response.body());\n  }\n}\n");
    output
}
