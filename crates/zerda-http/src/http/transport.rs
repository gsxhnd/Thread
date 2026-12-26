//! HTTP(S) 连接池、响应解压和同源跳转。上传流不允许重放。
use std::error::Error;
use std::io;

use bytes::Bytes;
use http::{HeaderValue, Method, Uri, header};
use http_body_util::{BodyExt, Full, combinators::UnsyncBoxBody};
use hyper::body::Incoming;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::{
    client::legacy::{self, connect::HttpConnector},
    rt::{TokioExecutor, TokioTimer},
};
use tower::ServiceExt;
use tower_http::decompression::{Decompression, DecompressionBody};
use url::Url;
use zerda_net::tls_provider;

use super::Request;

pub(super) type WireBody = UnsyncBoxBody<Bytes, io::Error>;
type Pool = legacy::Client<HttpsConnector<HttpConnector>, WireBody>;
type Response = http::Response<DecompressionBody<Incoming>>;

/// 可复用的 HTTP(S) 客户端，克隆后共享连接池。
#[derive(Clone)]
pub struct Client(Decompression<Pool>);

/// 创建使用系统证书校验、支持 HTTP/1 和 HTTP/2 的客户端。
pub fn client() -> io::Result<Client> {
    let builder =
        HttpsConnectorBuilder::new().with_provider_and_platform_verifier(tls_provider())?;
    Ok(with_tls(builder))
}

fn with_tls(builder: HttpsConnectorBuilder<hyper_rustls::builderstates::WantsSchemes>) -> Client {
    let mut tcp = HttpConnector::new();
    tcp.enforce_http(false);
    tcp.set_nodelay(true);
    let connector = builder
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(tcp);
    let pool = legacy::Client::builder(TokioExecutor::new())
        .timer(TokioTimer::new())
        .pool_timer(TokioTimer::new())
        .build(connector);
    Client(Decompression::new(pool))
}

impl Client {
    pub(super) async fn send_once(
        &self,
        mut request: http::Request<WireBody>,
    ) -> Result<Response, String> {
        let headers = request.headers_mut();
        headers
            .entry(header::USER_AGENT)
            .or_insert(HeaderValue::from_static(concat!(
                "Zerda/",
                env!("CARGO_PKG_VERSION")
            )));
        headers
            .entry(header::ACCEPT)
            .or_insert(HeaderValue::from_static("*/*"));
        self.0.clone().oneshot(request).await.map_err(|err| {
            let reason = if err.is_connect() {
                "连接失败"
            } else {
                "请求失败"
            };
            let mut cause = &err as &dyn Error;
            while let Some(next) = cause.source() {
                cause = next;
            }
            format!("{reason}：{cause}")
        })
    }

    pub(super) async fn execute(
        &self,
        mut request: Request,
        follow: bool,
    ) -> Result<(Response, usize), String> {
        let mut count = 0;
        loop {
            let retry = follow.then(|| request.clone());
            let response = self
                .send_once(request.map(|body| {
                    Full::new(body.unwrap_or_default())
                        .map_err(|never| match never {})
                        .boxed_unsync()
                }))
                .await?;
            let Some(mut next) = retry else {
                return Ok((response, count));
            };
            let Some(target) = redirect(next.uri(), &response) else {
                return Ok((response, count));
            };
            if count == 5 {
                return Err("已超过 5 次同源重定向".into());
            }
            let code = response.status().as_u16();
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
            *next.uri_mut() = target;
            request = next;
            count += 1;
        }
    }
}

fn redirect(from: &Uri, response: &Response) -> Option<Uri> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = response.headers().get(header::LOCATION)?.to_str().ok()?;
    let base = Url::parse(&from.to_string()).ok()?;
    let mut next = base.join(location).ok()?;
    if next.origin() != base.origin() || !next.username().is_empty() || next.password().is_some() {
        return None;
    }
    next.set_fragment(None);
    next.as_str().parse().ok()
}

/// 按解压后的字节数限制内存。恰好达到上限时，只有收到更多数据才算截断。
pub(super) async fn read_body(
    response: &mut Response,
    limit: usize,
) -> Result<(Vec<u8>, bool), String> {
    let mut data = Vec::new();
    while let Some(frame) = response.body_mut().frame().await {
        let frame = frame.map_err(|e| format!("读取响应失败：{e}"))?;
        let Some(chunk) = frame.data_ref() else {
            continue;
        };
        let remaining = limit - data.len();
        data.extend_from_slice(&chunk[..remaining.min(chunk.len())]);
        if chunk.len() > remaining {
            return Ok((data, true));
        }
    }
    Ok((data, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tokio::net::TcpListener;
    use tokio_rustls::rustls;
    use zerda_model::Draft;

    #[tokio::test]
    async fn https_requires_trust_and_negotiates_http2() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let draft = Draft {
            url: format!(
                "https://{}/test?token=private",
                listener.local_addr().unwrap()
            ),
            timeout: 4,
            ..Default::default()
        };
        let (mut config, cert) = zerda_net::test_server_tls();
        config.alpn_protocols = vec![b"h2".to_vec()];
        let acceptor = tokio_rustls::TlsAcceptor::from(std::sync::Arc::new(config));
        let server = tokio::spawn(async move {
            let (untrusted, _) = listener.accept().await.unwrap();
            assert!(acceptor.accept(untrusted).await.is_err());
            let (socket, _) = listener.accept().await.unwrap();
            let stream = acceptor.accept(socket).await.unwrap();
            assert_eq!(stream.get_ref().1.alpn_protocol(), Some(b"h2".as_slice()));
            let service = service_fn(|req: http::Request<Incoming>| async move {
                assert_eq!(req.version(), http::Version::HTTP_2);
                Ok::<_, io::Error>(http::Response::new(Full::new(Bytes::from_static(b"pong"))))
            });
            let _ = hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });

        let err = crate::http::send(&client().unwrap(), &draft, &[])
            .await
            .err()
            .unwrap();
        assert!(
            err.contains("连接失败") && !err.contains("private"),
            "{err}"
        );
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert).unwrap();
        let tls = rustls::ClientConfig::builder_with_provider(tls_provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let trusted = with_tls(HttpsConnectorBuilder::new().with_tls_config(tls));
        let reply = crate::http::send(&trusted, &draft, &[]).await.unwrap();
        assert_eq!(reply.text, "pong");
        drop(trusted);
        server.await.unwrap();
    }
}
