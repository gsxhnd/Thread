//! 会话编排和跨协议公共行为的回归测试。
use std::time::Duration;

use zerda_model::Draft;
use zerda_net::error::{AppError, AppResult};

use super::Session;

#[test]
fn service_registries_share_the_public_error_type() {
    let results: [AppResult<()>; 3] = [
        zerda_grpc::ProtoCatalog::new().close_stream("missing"),
        zerda_mqtt::MqttRegistry::new().subscribe("missing", "topic", 0),
        zerda_websocket::WsRegistry::new().send("missing", zerda_websocket::WsOutgoing::Close),
    ];
    for result in results {
        assert!(matches!(result, Err(AppError::NotFound(_))));
    }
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
    let mut session = Session::default();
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
