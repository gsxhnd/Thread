use std::{
    io::{Read, Write},
    net::TcpListener,
    time::Duration,
};
use zerda_core::model::{Draft, Field};
use zerda_net::http;
#[test]
fn sends_real_post_and_reads_http_error_response() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let thread = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut received = Vec::new();
        let mut buf = [0u8; 4096];
        while !received.ends_with(b"}") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0);
            received.extend_from_slice(&buf[..n]);
        }
        stream.write_all(b"HTTP/1.1 409 Conflict\r\nContent-Type: application/json\r\nContent-Length: 11\r\n\r\n{\"ok\":true}").unwrap();
        String::from_utf8(received).unwrap()
    });
    let mut draft = Draft::examples()[1].clone();
    draft.url = format!("http://{addr}/users?lang=zh");
    draft.auth = zerda_core::model::Auth::Bearer;
    draft.token = "{{token}}".into();
    draft.params = vec![Field {
        enabled: true,
        key: "q".into(),
        value: "a & b".into(),
    }];
    draft.headers = vec![Field {
        enabled: false,
        key: "x-test".into(),
        value: "ignored".into(),
    }];
    let vars = [Field {
        enabled: true,
        key: "token".into(),
        value: "test-token".into(),
    }];
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let reply = runtime
        .block_on(http::send(&http::client().unwrap(), &draft, &vars))
        .unwrap();
    let request = thread.join().unwrap();
    assert!(request.starts_with("POST /users?lang=zh&q=a+%26+b HTTP/1.1"));
    assert!(request.contains("authorization: Bearer test-token"));
    assert!(request.contains("content-type: application/json"));
    assert!(!request.contains("x-test"));
    assert!(request.ends_with(&draft.content));
    assert_eq!(reply.status, 409);
    assert_eq!(reply.text, r#"{"ok":true}"#);
    assert!(reply.pretty.is_some());
}

#[test]
fn curl_quotes_text_body_and_secrets_are_not_serialized() {
    let mut draft = Draft::examples()[1].clone();
    draft.auth = zerda_core::model::Auth::Basic;
    draft.connection.username = "dev".into();
    draft.connection.password = "private password".into();
    draft.body = zerda_core::model::Body::Text;
    draft.content = "it's ready".into();
    let code = http::curl(&http::client().unwrap(), &draft, &[]).unwrap();
    assert!(code.contains("authorization: Basic "));
    assert!(code.contains("'it'\\''s ready'"));
    assert!(
        !serde_json::to_string(&draft)
            .unwrap()
            .contains("private password")
    );
}

#[test]
fn auth_modes_read_previous_collections_and_reject_duplicate_headers() {
    use zerda_core::model::Auth;
    let mut draft: Draft =
        serde_json::from_str(r#"{"bearer":true,"url":"https://example.org"}"#).unwrap();
    assert_eq!(draft.auth, Auth::Bearer);
    draft.auth = Auth::ApiKey;
    draft.token = "key-value".into();
    let client = http::client().unwrap();
    let request = http::build(&client, &draft, &[]).unwrap();
    assert_eq!(request.headers()["x-api-key"], "key-value");
    assert!(!request.headers().contains_key("authorization"));
    draft.headers[0].key = "x-api-KEY".into();
    assert!(http::build(&client, &draft, &[]).is_err());
    let loaded: Draft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
    assert_eq!(loaded.auth, Auth::ApiKey);
    assert!(loaded.token.is_empty());
}

#[tokio::test]
async fn websocket_session_sends_and_receives_then_stops() {
    use futures_util::{SinkExt, StreamExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut draft = Draft::examples()[3].clone();
    draft.url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(socket).await.unwrap();
        let msg = ws.next().await.unwrap().unwrap();
        assert_eq!(msg.to_text().unwrap(), "Hello, Zerda!");
        ws.send(tokio_tungstenite::tungstenite::Message::text(
            "reply from server",
        ))
        .await
        .unwrap();
        ws.close(None).await.unwrap();
    });
    let mut session = zerda_net::live::Session::default();
    let notify = std::sync::Arc::new(tokio::sync::Notify::new());
    let wake = notify.clone();
    session
        .start(&draft, &[], move || wake.notify_one(), false)
        .unwrap();
    tokio::time::timeout(Duration::from_secs(4), async {
        while !session.ready {
            notify.notified().await;
            session.drain();
        }
        session.send(&draft, &[]).unwrap();
        while !session.log.contains("reply from server") {
            notify.notified().await;
            session.drain();
        }
    })
    .await
    .unwrap();
    session.stop();
    assert!(!session.ready && !session.active());
    server.await.unwrap();
}
