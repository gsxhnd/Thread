use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use zerda_http::{curl, http};
use zerda_model::{Auth, Body, Check, CheckKind, Draft, Field, Upload};
use zerda_store as store;

struct Captured {
    headers: String,
    body: Vec<u8>,
}

async fn respond(listener: &TcpListener, head: &str, content: &[u8]) -> Captured {
    let (mut conn, _) = listener.accept().await.unwrap();
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    let end = loop {
        let n = conn.read(&mut buf).await.unwrap();
        assert_ne!(n, 0);
        bytes.extend_from_slice(&buf[..n]);
        if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let mut body = bytes.split_off(end);
    let headers = String::from_utf8(bytes).unwrap();
    let length = headers
        .lines()
        .find_map(|s| s.strip_prefix("content-length: "))
        .unwrap_or("0")
        .parse::<usize>()
        .unwrap();
    let offset = body.len();
    body.resize(length, 0);
    conn.read_exact(&mut body[offset..]).await.unwrap();
    let response = format!(
        "HTTP/1.1 {head}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        content.len()
    );
    conn.write_all(response.as_bytes()).await.unwrap();
    conn.write_all(content).await.unwrap();
    Captured { headers, body }
}

async fn local() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/request", listener.local_addr().unwrap());
    (listener, url)
}

fn check(kind: CheckKind, key: &str, expected: &str) -> Check {
    Check {
        kind,
        key: key.into(),
        expected: expected.into(),
    }
}

#[tokio::test]
async fn imported_json_post_follows_same_origin_and_validates_the_final_response() {
    let (listener, url) = local().await;
    let server = tokio::spawn(async move {
        let post = respond(&listener, "303 See Other\r\nLocation: /results", b"").await;
        let get = respond(
            &listener,
            "409 Conflict\r\nContent-Type: application/json",
            br#"{"items":[{"id":42}]}"#,
        )
        .await;
        (post, get)
    });
    let mut d = curl::parse(&format!(
        r#"curl -L -b 'sid=test' --json '{{"name":"zerda"}}' '{url}?q=foo'"#
    ))
    .unwrap();
    d.checks = vec![
        check(CheckKind::Status, "", "409"),
        check(CheckKind::MaxTime, "", "30000"),
        check(CheckKind::Contains, "", "items"),
        check(CheckKind::Header, "CONTENT-TYPE", "json"),
        check(CheckKind::Json, "/items/0/id", "{{id}}"),
    ];
    let vars = [Field {
        key: "id".into(),
        value: "42".into(),
        enabled: true,
    }];
    let reply = http::send(&http::client().unwrap(), &d, &vars)
        .await
        .unwrap();
    assert_eq!(reply.redirects, 1);
    assert_eq!(reply.status, 409);
    assert_eq!(reply.checks.len(), 5);
    assert!(reply.passed());
    let (post, get) = server.await.unwrap();
    assert!(post.headers.starts_with("POST /request?q=foo "));
    assert_eq!(post.body, br#"{"name":"zerda"}"#);
    assert!(get.headers.starts_with("GET /results "));
    assert!(get.headers.contains("cookie: sid=test"));
    assert!(!get.headers.contains("content-type:"));
    assert!(get.body.is_empty());
}

#[tokio::test]
async fn preserves_redirects_by_default_and_never_forwards_to_another_origin() {
    let (listener, url) = local().await;
    let (other, target) = local().await;
    let server = tokio::spawn(async move {
        respond(&listener, "302 Found\r\nLocation: /next", b"").await;
        respond(
            &listener,
            &format!("307 Temporary Redirect\r\nLocation: {target}"),
            b"",
        )
        .await;
    });
    let mut d = Draft {
        url,
        timeout: 2,
        ..Default::default()
    };
    let client = http::client().unwrap();
    assert_eq!(http::send(&client, &d, &[]).await.unwrap().status, 302);
    d.follow_redirects = true;
    let reply = http::send(&client, &d, &[]).await.unwrap();
    assert_eq!(reply.status, 307);
    assert_eq!(reply.redirects, 0);
    assert!(!reply.passed());
    server.await.unwrap();
    drop(other);
}

#[tokio::test]
async fn redirect_loops_stop_at_five_hops() {
    let (listener, url) = local().await;
    let server = tokio::spawn(async move {
        for _ in 0..6 {
            respond(&listener, "307 Temporary Redirect\r\nLocation: /loop", b"").await;
        }
    });
    let d = Draft {
        url,
        follow_redirects: true,
        ..Default::default()
    };
    assert!(
        http::send(&http::client().unwrap(), &d, &[])
            .await
            .err()
            .unwrap()
            .contains("5 次")
    );
    server.await.unwrap();
}

#[tokio::test]
async fn mismatches_are_reported_individually_without_exposing_expanded_variables() {
    let (listener, url) = local().await;
    let server = tokio::spawn(async move { respond(&listener, "200 OK", br#"{"id":"42"}"#).await });
    let d = Draft {
        url,
        checks: vec![
            check(CheckKind::Status, "", "201"),
            check(CheckKind::Json, "/id", "42"),
            check(CheckKind::Json, "/absent", "null"),
            check(CheckKind::Json, "/id", "\"42\""),
            check(CheckKind::Contains, "", "{{token}}"),
            check(CheckKind::Header, "x-missing", "abc"),
            check(CheckKind::MaxTime, "", "bad number"),
        ],
        ..Default::default()
    };
    let vars = [Field {
        key: "token".into(),
        value: "secret".into(),
        enabled: true,
    }];
    let reply = http::send(&http::client().unwrap(), &d, &vars)
        .await
        .unwrap();
    server.await.unwrap();
    assert!(!reply.passed());
    for (i, outcome) in reply.checks.iter().enumerate() {
        assert_eq!(outcome.failure.is_none(), i == 3);
        assert!(!outcome.label.contains("secret"));
        assert!(
            !outcome
                .failure
                .as_deref()
                .unwrap_or_default()
                .contains("secret")
        );
    }
}

#[tokio::test]
async fn raw_file_and_binary_export_preserve_bytes() {
    let (listener, url) = local().await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("binary.bin");
    let data = [0, 0xff, 0x0d, 0x0a, 0xf1];
    std::fs::write(&path, data).unwrap();
    let server = tokio::spawn(async move { respond(&listener, "200 OK", &data).await });
    let d = Draft {
        url,
        method: "PUT".into(),
        body: Body::File,
        file: Some(path),
        ..Default::default()
    };
    let reply = http::send(&http::client().unwrap(), &d, &[]).await.unwrap();
    let request = server.await.unwrap();
    assert_eq!(request.body, data);
    assert!(
        request
            .headers
            .contains("content-type: application/octet-stream")
    );
    let output = dir.path().join("saved.bin");
    store::save_bytes(&output, reply.complete_body().unwrap()).unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), data);
    assert!(!serde_json::to_string(&d).unwrap().contains("binary.bin"));
}

#[tokio::test]
async fn multipart_streams_repeated_file_fields_and_enabled_text_values() {
    let (listener, url) = local().await;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.txt");
    std::fs::write(&path, "sample data").unwrap();
    let server = tokio::spawn(async move { respond(&listener, "200 OK", b"done").await });
    let upload = Upload {
        key: "files".into(),
        path: Some(path),
    };
    let d = Draft {
        url,
        method: "POST".into(),
        body: Body::Multipart,
        uploads: vec![upload; 2],
        form: vec![
            Field {
                key: "title".into(),
                value: "{{value}}".into(),
                enabled: true,
            },
            Field {
                key: "ignored".into(),
                value: "skip".into(),
                enabled: false,
            },
        ],
        ..Default::default()
    };
    let vars = [Field {
        key: "value".into(),
        value: "测试".into(),
        enabled: true,
    }];
    let client = http::client().unwrap();
    http::send(&client, &d, &vars).await.unwrap();
    let request = server.await.unwrap();
    let boundary = request
        .headers
        .lines()
        .find_map(|s| s.strip_prefix("content-type: multipart/form-data; boundary="))
        .unwrap();
    let body = String::from_utf8(request.body).unwrap();
    assert!(body.ends_with(&format!("--{boundary}--\r\n")));
    assert_eq!(
        body.matches("name=\"files\"; filename=\"demo.txt\"")
            .count(),
        2
    );
    assert_eq!(body.matches("sample data").count(), 2);
    assert!(body.contains("测试"));
    assert!(!body.contains("ignored"));
    assert!(!body.contains(dir.path().to_str().unwrap()));
    let saved = dir.path().join("requests.json");
    store::save(&saved, &[d]).unwrap();
    let restored = store::read(&saved).unwrap().remove(0);
    assert_eq!(restored.uploads[0].key, "files");
    assert!(restored.uploads[0].path.is_none());
    assert!(
        http::send(&client, &restored, &vars)
            .await
            .err()
            .unwrap()
            .contains("选择")
    );
}

#[test]
fn workspace_json_cannot_select_local_files_or_supply_session_cookies() {
    let d: Draft = serde_json::from_str(r#"{"body":"File","file":"/path/to/secret","uploads":[{"key":"name","path":"/test"}],"cookie":"sid=secret"}"#).unwrap();
    assert!(d.file.is_none());
    assert!(d.uploads[0].path.is_none());
    assert!(d.cookie.is_empty());
}

#[tokio::test]
async fn replays_urlencoded_form_on_307_and_decodes_gzip() {
    // gzip 压缩的文本 "zerda"。
    const GZIP: &[u8] = b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x02\x13\xab\x4a\x2d\x4a\x49\x04\x00\x11\x4b\xe9\x15\x05\x00\x00\x00";
    let (listener, url) = local().await;
    let server = tokio::spawn(async move {
        let first = respond(&listener, "307 Temporary Redirect\r\nLocation: /next", b"").await;
        let second = respond(&listener, "200 OK\r\nContent-Encoding: gzip", GZIP).await;
        (first, second)
    });
    let draft = curl::parse(&format!("curl -L -d 'a=x+y&a=%26&empty=' '{url}'")).unwrap();
    assert_eq!(draft.body, Body::Form);
    let reply = http::send(&http::client().unwrap(), &draft, &[])
        .await
        .unwrap();
    let (first, second) = server.await.unwrap();
    assert!(
        first
            .headers
            .contains("content-type: application/x-www-form-urlencoded")
    );
    assert!(second.headers.starts_with("POST /next "));
    assert!(second.headers.contains("accept-encoding: gzip"));
    assert!(second.headers.contains("user-agent: Zerda/"));
    assert_eq!(first.body, b"a=x+y&a=%26&empty=");
    assert_eq!(second.body, first.body);
    assert_eq!(reply.redirects, 1);
    assert_eq!(reply.text, "zerda");
    assert!(!reply.headers.contains("content-encoding"));
    assert!(!reply.headers.contains("content-length"));
}

#[tokio::test]
async fn multipart_escapes_field_names_and_never_replays_a_stream() {
    let (listener, url) = local().await;
    let server = tokio::spawn(async move {
        respond(&listener, "307 Temporary Redirect\r\nLocation: /again", b"").await
    });
    let draft = Draft {
        url,
        method: "POST".into(),
        body: Body::Multipart,
        follow_redirects: true,
        form: vec![Field {
            key: "x\"\r\nInjected: value".into(),
            value: "test".into(),
            enabled: true,
        }],
        ..Default::default()
    };
    let reply = http::send(&http::client().unwrap(), &draft, &[])
        .await
        .unwrap();
    assert_eq!(reply.status, 307);
    assert_eq!(reply.redirects, 0);
    let body = String::from_utf8(server.await.unwrap().body).unwrap();
    assert!(body.contains("name=\"x%22%0D%0AInjected: value\""));
    assert!(!body.contains("\r\nInjected:"));
}

#[test]
fn url_credentials_become_one_sensitive_header_and_fragments_stay_local() {
    let mut draft = Draft {
        url: "https://a:p%40ss@example.org/path#fragment".into(),
        ..Default::default()
    };
    let request = http::build(&draft, &[]).unwrap();
    assert_eq!(request.uri(), "https://example.org/path");
    let auth = &request.headers()["authorization"];
    assert_eq!(auth, "Basic YTpwQHNz");
    assert!(auth.is_sensitive());
    draft.auth = Auth::Bearer;
    draft.token = "another-token".into();
    assert!(http::build(&draft, &[]).is_err());
}

async fn stalled_response() -> (Draft, tokio::task::JoinHandle<tokio::net::TcpStream>) {
    let (listener, url) = local().await;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut bytes = [0; 4096];
        assert!(socket.read(&mut bytes).await.unwrap() > 0);
        socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\na")
            .await
            .unwrap();
        socket
    });
    let draft = Draft {
        url,
        timeout: 1,
        ..Default::default()
    };
    (draft, server)
}

#[tokio::test]
async fn timeout_includes_reading_an_unfinished_body() {
    let (draft, server) = stalled_response().await;
    let err = http::send(&http::client().unwrap(), &draft, &[])
        .await
        .err()
        .unwrap();
    assert!(err.contains("请求超时"), "{err}");
    drop(server.await.unwrap());
}

#[tokio::test]
async fn limited_fetch_times_out_while_reading_the_body() {
    let (draft, server) = stalled_response().await;
    let err = http::fetch_limited(&http::client().unwrap(), &draft, &[], 10)
        .await
        .unwrap_err();
    assert!(err.contains("请求超时"), "{err}");
    drop(server.await.unwrap());
}
