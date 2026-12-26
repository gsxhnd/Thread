//! 通过本机 HTTP 服务验证内省查询与普通响应预览的边界不同。
use std::convert::Infallible;
use std::time::Duration;

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use zerda_graphql::{GraphqlSchema, INTROSPECTION_QUERY, discover};
use zerda_http::http;
use zerda_model::Draft;

const LIMIT: usize = 8 * 1024 * 1024;

fn schema_bytes(size: usize) -> Bytes {
    // 普通预览读不到 JSON；超限时即使前 8 MiB 已能解析，也必须拒绝。
    let mut body = vec![b' '; http::PREVIEW_LIMIT];
    body.extend_from_slice(br#"{"data":{"__schema":{"queryType":{"name":"Query"}}}}"#);
    body.resize(size, b' ');
    body.into()
}

async fn discover_with(status: StatusCode, body: Bytes) -> Result<GraphqlSchema, String> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut draft = Draft::examples()[2].clone();
    draft.url = format!("http://{}/graphql", listener.local_addr().unwrap());
    draft.follow_redirects = true;
    draft.timeout = 5;
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        drop(listener);
        let service = service_fn(move |request: Request<Incoming>| {
            let body = body.clone();
            async move {
                let bytes = request.into_body().collect().await.unwrap().to_bytes();
                let query: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(query["query"], INTROSPECTION_QUERY);
                let mut response = Response::builder().status(status);
                if status.is_redirection() {
                    response = response.header("location", "/elsewhere");
                }
                Ok::<_, Infallible>(response.body(Full::new(body)).unwrap())
            }
        });
        http1::Builder::new()
            .keep_alive(false)
            .serve_connection(TokioIo::new(socket), service)
            .await
            .unwrap();
    });
    let result = discover(&http::client().unwrap(), draft, &[]).await;
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
    result
}

#[tokio::test]
async fn schema_discovery_can_read_beyond_the_response_preview() {
    let schema = discover_with(StatusCode::OK, schema_bytes(LIMIT))
        .await
        .unwrap();
    assert_eq!(schema.query.as_deref(), Some("Query"));
}

#[tokio::test]
async fn schema_one_byte_over_the_limit_is_rejected_even_with_a_valid_json_prefix() {
    let err = discover_with(StatusCode::OK, schema_bytes(LIMIT + 1))
        .await
        .unwrap_err();
    assert_eq!(err, "Schema 超过 8 MiB");
}

#[tokio::test]
async fn schema_discovery_reports_redirect_status_instead_of_following_it() {
    let err = discover_with(StatusCode::TEMPORARY_REDIRECT, Bytes::new())
        .await
        .unwrap_err();
    assert_eq!(err, "Schema 请求失败：307 Temporary Redirect");
}
