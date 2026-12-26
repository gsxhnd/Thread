//! 解析 MQTT 服务地址，处理 MQTT 的 TCP、TLS 和 WebSocket 传输。
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::rustls;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{Message, client::IntoClientRequest},
};

use zerda_net::error::{AppError, AppResult};
use zerda_net::tls_provider;

use super::CONNECT_TIMEOUT;

pub(super) struct Endpoint {
    kind: TransportKind,
    host: String,
    port: u16,
    path: String,
    pub(super) username: String,
    pub(super) password: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TransportKind {
    Tcp,
    Tls,
    WebSocket { tls: bool },
}

type Socket = MaybeTlsStream<TcpStream>;
type WsStream = WebSocketStream<Socket>;

pub(super) enum Reader {
    Stream(tokio::io::ReadHalf<Socket>),
    Ws(futures_util::stream::SplitStream<WsStream>),
}

pub(super) enum Writer {
    Stream(tokio::io::WriteHalf<Socket>),
    Ws(futures_util::stream::SplitSink<WsStream, Message>),
}

pub(super) fn parse_broker(raw: &str, force_tls: bool) -> AppResult<Endpoint> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("broker url is required".into()));
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else if force_tls {
        format!("mqtts://{trimmed}")
    } else {
        format!("mqtt://{trimmed}")
    };
    let parsed = url::Url::parse(&with_scheme)
        .map_err(|error| AppError::Validation(format!("invalid broker url: {error}")))?;
    let (mut kind, default_port) = match parsed.scheme() {
        "mqtt" | "tcp" => (TransportKind::Tcp, 1883),
        "mqtts" | "ssl" | "tls" => (TransportKind::Tls, 8883),
        "ws" => (TransportKind::WebSocket { tls: false }, 80),
        "wss" => (TransportKind::WebSocket { tls: true }, 443),
        other => {
            return Err(AppError::Validation(format!(
                "unsupported broker scheme: {other}"
            )));
        }
    };
    if force_tls {
        kind = match kind {
            TransportKind::Tcp | TransportKind::Tls => TransportKind::Tls,
            TransportKind::WebSocket { .. } => TransportKind::WebSocket { tls: true },
        };
    }
    let host = parsed
        .host_str()
        .filter(|host| !host.is_empty())
        .ok_or_else(|| AppError::Validation("broker url is missing a host".into()))?
        .to_string();
    let port = parsed.port().unwrap_or(default_port);
    let path = match kind {
        TransportKind::WebSocket { .. } => {
            let path = parsed.path();
            if path.is_empty() || path == "/" {
                "/mqtt".to_string()
            } else {
                path.to_string()
            }
        }
        TransportKind::Tcp | TransportKind::Tls => String::new(),
    };
    Ok(Endpoint {
        kind,
        host,
        port,
        path,
        username: parsed.username().to_string(),
        password: parsed.password().unwrap_or("").to_string(),
    })
}

pub(super) async fn connect_link(endpoint: &Endpoint) -> AppResult<(Reader, Writer)> {
    let stream = match endpoint.kind {
        TransportKind::Tcp => Socket::Plain(tcp_connect(&endpoint.host, endpoint.port).await?),
        TransportKind::Tls => Socket::Rustls(tls_connect(&endpoint.host, endpoint.port).await?),
        TransportKind::WebSocket { tls } => {
            let url = websocket_url(endpoint, tls);
            let mut request = url.as_str().into_client_request().map_err(|error| {
                AppError::Validation(format!("invalid websocket broker url: {error}"))
            })?;
            request.headers_mut().insert(
                http::header::SEC_WEBSOCKET_PROTOCOL,
                http::HeaderValue::from_static("mqtt"),
            );
            let (socket, _) =
                tokio::time::timeout(CONNECT_TIMEOUT, tokio_tungstenite::connect_async(request))
                    .await
                    .map_err(|_| AppError::Timeout(format!("timed out connecting to {url}")))?
                    .map_err(|error| AppError::Network(error.to_string()))?;
            let (write, read) = socket.split();
            return Ok((Reader::Ws(read), Writer::Ws(write)));
        }
    };
    let (read, write) = tokio::io::split(stream);
    Ok((Reader::Stream(read), Writer::Stream(write)))
}

fn websocket_url(endpoint: &Endpoint, tls: bool) -> String {
    let scheme = if tls { "wss" } else { "ws" };
    let host = if endpoint.host.contains(':') {
        format!("[{}]", endpoint.host)
    } else {
        endpoint.host.clone()
    };
    format!("{scheme}://{host}:{}{}", endpoint.port, endpoint.path)
}

async fn tcp_connect(host: &str, port: u16) -> AppResult<TcpStream> {
    tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect((host, port)))
        .await
        .map_err(|_| AppError::Timeout(format!("timed out connecting to {host}:{port}")))?
        .map_err(|error| AppError::Network(error.to_string()))
}

async fn tls_connect(
    host: &str,
    port: u16,
) -> AppResult<tokio_rustls::client::TlsStream<TcpStream>> {
    let tcp = tcp_connect(host, port).await?;
    let config = native_roots_config()?;
    let server_name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| AppError::Validation(format!("invalid tls server name: {host}")))?;
    tokio_rustls::TlsConnector::from(config)
        .connect(server_name, tcp)
        .await
        .map_err(|error| AppError::Tls(error.to_string()))
}

#[cfg(test)]
pub(super) static TEST_ROOT: std::sync::OnceLock<rustls::pki_types::CertificateDer<'static>> =
    std::sync::OnceLock::new();

fn native_roots_config() -> AppResult<Arc<rustls::ClientConfig>> {
    let loaded = rustls_native_certs::load_native_certs();
    let mut roots = rustls::RootCertStore::empty();
    roots.add_parsable_certificates(loaded.certs);
    #[cfg(test)]
    if let Some(cert) = TEST_ROOT.get() {
        roots.add(cert.clone()).unwrap();
    }
    if roots.is_empty() {
        let detail = if loaded.errors.is_empty() {
            "no native root certificates".to_string()
        } else {
            loaded
                .errors
                .iter()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        };
        return Err(AppError::Tls(detail));
    }
    Ok(Arc::new(
        rustls::ClientConfig::builder_with_provider(tls_provider())
            .with_safe_default_protocol_versions()
            .map_err(|e| AppError::Tls(e.to_string()))?
            .with_root_certificates(roots)
            .with_no_client_auth(),
    ))
}

pub(super) async fn read_some(reader: &mut Reader, buf: &mut BytesMut) -> AppResult<usize> {
    match reader {
        Reader::Stream(stream) => {
            buf.reserve(4096);
            stream
                .read_buf(buf)
                .await
                .map_err(|e| AppError::Network(e.to_string()))
        }
        Reader::Ws(socket) => {
            while let Some(message) = socket.next().await {
                let message = message.map_err(|e| AppError::Network(e.to_string()))?;
                match message {
                    Message::Binary(_) | Message::Text(_) => {
                        let data = message.into_data();
                        if !data.is_empty() {
                            buf.extend_from_slice(&data);
                            return Ok(data.len());
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            Ok(0)
        }
    }
}

pub(super) async fn write_bytes(writer: &mut Writer, bytes: Bytes) -> AppResult<()> {
    match writer {
        Writer::Stream(stream) => {
            stream
                .write_all(&bytes)
                .await
                .map_err(|e| AppError::Network(e.to_string()))?;
            stream
                .flush()
                .await
                .map_err(|e| AppError::Network(e.to_string()))
        }
        Writer::Ws(socket) => socket
            .send(Message::Binary(bytes))
            .await
            .map_err(|e| AppError::Network(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_broker_urls() {
        let tcp = parse_broker("mqtt://127.0.0.1:1883", false).unwrap();
        assert!(matches!(tcp.kind, TransportKind::Tcp));
        assert_eq!(tcp.port, 1883);

        let tls = parse_broker("mqtts://localhost", false).unwrap();
        assert!(matches!(tls.kind, TransportKind::Tls));
        assert_eq!(tls.port, 8883);

        let forced = parse_broker("mqtt://localhost:1883", true).unwrap();
        assert!(matches!(forced.kind, TransportKind::Tls));
        assert_eq!(forced.port, 1883);

        let plain = parse_broker("localhost:1884", false).unwrap();
        assert!(matches!(plain.kind, TransportKind::Tcp));
        assert_eq!(plain.port, 1884);

        let ws = parse_broker("ws://localhost:8083", false).unwrap();
        assert!(matches!(ws.kind, TransportKind::WebSocket { tls: false }));
        assert_eq!(ws.path, "/mqtt");

        let wss = parse_broker("wss://localhost/custom", false).unwrap();
        assert!(matches!(wss.kind, TransportKind::WebSocket { tls: true }));
        assert_eq!(wss.port, 443);
        assert_eq!(wss.path, "/custom");

        assert!(parse_broker("ftp://localhost", false).is_err());
        assert!(parse_broker("", false).is_err());
    }
}
