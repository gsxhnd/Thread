//! 各网络协议共用的错误类型、会话标识、时间戳、锁辅助函数和按需启用的 TLS 配置。
//! 本 crate 不包含任何协议实现，协议库直接依赖它。
#![deny(missing_docs)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(feature = "tls")]
use tokio_rustls::rustls;

pub mod error;

/// 对会话、事件和描述符短暂加锁。任务异常退出后仍需清理登记项。
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// 所有协议共用同一个递增序列，避免连接和流的标识重复。
pub fn new_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

/// 返回事件的 Unix 时间戳（毫秒）。
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// 为 HTTP 和 MQTT 客户端显式选择同一个 TLS 加密后端。
#[cfg(feature = "tls")]
pub fn tls_provider() -> std::sync::Arc<rustls::crypto::CryptoProvider> {
    std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// 仅用于本机回环测试。每个服务生成独立证书，客户端显式信任该证书。
#[cfg(feature = "test-tls")]
pub fn test_server_tls() -> (
    rustls::ServerConfig,
    rustls::pki_types::CertificateDer<'static>,
) {
    use rustls::{ServerConfig, pki_types::PrivatePkcs8KeyDer};

    let identity = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let cert = identity.cert.der().clone();
    let key = PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der());
    let config = ServerConfig::builder_with_provider(tls_provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key.into())
        .unwrap();
    (config, cert)
}
