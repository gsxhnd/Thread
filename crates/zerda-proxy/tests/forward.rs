use std::time::Duration;
#[tokio::test]
async fn proxy_forwards_local_http_and_omits_query_and_credentials_from_log() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let origin = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = origin.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let (mut stream, _) = origin.accept().await.unwrap();
        let mut data = vec![0; 4096];
        let n = stream.read(&mut data).await.unwrap();
        let request = String::from_utf8_lossy(&data[..n]);
        assert!(request.starts_with("GET /echo?key=secret HTTP/1.1"));
        assert!(!request.to_lowercase().contains("proxy-authorization"));
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\npong")
            .await
            .unwrap();
    });
    let mut cap = zerda_proxy::Capture::default();
    cap.port = 0;
    cap.start(|| {}).unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(4), async {
        let mut stream = tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, cap.port)).await.unwrap();
        let request = format!(
            "GET http://{address}/echo?key=secret HTTP/1.1\r\nHost: {address}\r\nProxy-Authorization: private\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    }).await.unwrap();
    assert!(reply.starts_with("HTTP/1.1 200 "));
    assert_eq!(reply.split_once("\r\n\r\n").unwrap().1, "pong");
    handle.await.unwrap();
    let entries = cap.drain();
    cap.stop();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, 200);
    assert_eq!(entries[0].target, format!("{address}/echo"));
    let metadata = format!("{:?}", entries[0]);
    assert!(!metadata.contains("secret") && !metadata.contains("private"));
}
