//! Opt-in loopback HTTP proxy. No system settings, certificates or TLS interception.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::{HeaderMap, Method, Request, Response, StatusCode, header};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo},
};
use tokio::net::TcpListener;
use tokio::task::{AbortHandle, JoinSet};

type Forwarder = Client<HttpConnector, Full<Bytes>>;
type Queue = Arc<Mutex<VecDeque<Entry>>>;

#[derive(Debug)]
pub struct Entry {
    pub status: u16,
    pub method: String,
    pub target: String,
    pub elapsed: Duration,
    pub request_type: String,
    pub response_type: String,
}

pub struct Capture {
    pub port: u16,
    queue: Queue,
    task: Option<AbortHandle>,
}

impl Default for Capture {
    fn default() -> Self {
        Self {
            port: 8888,
            queue: Queue::default(),
            task: None,
        }
    }
}

impl Capture {
    pub fn active(&self) -> bool {
        self.task.as_ref().is_some_and(|t| !t.is_finished())
    }
    pub fn start(&mut self, waker: impl Fn() + Send + Sync + 'static) -> std::io::Result<()> {
        if self.active() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "代理正在运行",
            ));
        }
        let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(waker);
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, self.port))?;
        self.port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let listener = TcpListener::from_std(listener)?;
        let client = Client::builder(TokioExecutor::new()).build_http();
        self.queue = Queue::default();
        let queue = self.queue.clone();
        let listener_task = tokio::spawn(async move {
            let mut tasks = JoinSet::new();
            loop {
                let incoming = tokio::select! {
                    Some(_) = tasks.join_next(), if !tasks.is_empty() => continue,
                    incoming = listener.accept(), if tasks.len() < 64 => incoming,
                };
                let Ok((socket, _)) = incoming else {
                    waker();
                    break;
                };
                let (client, queue, waker) = (client.clone(), queue.clone(), waker.clone());
                tasks.spawn(async move {
                    let serve = hyper::service::service_fn(move |req| {
                        forward(req, client.clone(), queue.clone(), waker.clone())
                    });
                    let conn = hyper::server::conn::http1::Builder::new()
                        .keep_alive(false)
                        .serve_connection(TokioIo::new(socket), serve);
                    let _ = tokio::time::timeout(Duration::from_secs(60), conn).await;
                });
            }
        });
        self.task = Some(listener_task.abort_handle());
        Ok(())
    }
    pub fn stop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
        self.queue = Queue::default();
    }
    pub fn drain(&mut self) -> VecDeque<Entry> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.stop();
    }
}

fn strip_hop_headers(headers: &mut HeaderMap) {
    let names: Vec<_> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|name| name.trim().to_owned())
        .collect();
    for key in names {
        headers.remove(key);
    }
    for key in [
        "connection",
        "proxy-connection",
        "proxy-authorization",
        "proxy-authenticate",
        "upgrade",
        "transfer-encoding",
        "te",
        "trailer",
        "keep-alive",
    ] {
        headers.remove(key);
    }
}

async fn dispatch(
    req: Request<Incoming>,
    client: Forwarder,
) -> Result<Response<Full<Bytes>>, StatusCode> {
    let (mut parts, body) = req.into_parts();
    if parts.method == Method::CONNECT
        || parts.uri.scheme_str() != Some("http")
        || parts.uri.host().is_none()
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    strip_hop_headers(&mut parts.headers);
    parts.headers.remove(header::HOST);
    let bytes = Limited::new(body, 2 * 1024 * 1024)
        .collect()
        .await
        .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?
        .to_bytes();
    let response = client
        .request(Request::from_parts(parts, Full::new(bytes)))
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let (mut parts, body) = response.into_parts();
    strip_hop_headers(&mut parts.headers);
    let bytes = Limited::new(body, 8 * 1024 * 1024)
        .collect()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?
        .to_bytes();
    Ok(Response::from_parts(parts, Full::new(bytes)))
}

async fn forward(
    req: Request<Incoming>,
    client: Forwarder,
    queue: Queue,
    waker: Arc<dyn Fn() + Send + Sync>,
) -> Result<Response<Full<Bytes>>, std::convert::Infallible> {
    let start = Instant::now();
    let uri = req.uri();
    let method = req.method().to_string();
    let target = format!(
        "{}{}",
        uri.authority()
            .map_or("", |a| a.as_str().rsplit('@').next().unwrap_or_default()),
        uri.path()
    );
    let request_type = content_type(req.headers()).to_owned();
    let response = dispatch(req, client).await.unwrap_or_else(|status| {
        let mut response = Response::new(Full::new(Bytes::from(status.to_string())));
        *response.status_mut() = status;
        response
    });
    let entry = Entry {
        status: response.status().as_u16(),
        method,
        target,
        elapsed: start.elapsed(),
        request_type,
        response_type: content_type(response.headers()).to_owned(),
    };
    let mut entries = queue.lock().unwrap_or_else(PoisonError::into_inner);
    if entries.len() == 200 {
        entries.pop_front();
    }
    entries.push_back(entry);
    drop(entries);
    waker();
    Ok(response)
}

fn content_type(headers: &HeaderMap) -> &str {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .unwrap_or("—")
}
