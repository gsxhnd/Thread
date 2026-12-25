pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("未找到：{0}")]
    NotFound(String),
    #[error("参数错误：{0}")]
    Validation(String),
    #[error("网络错误：{0}")]
    Network(String),
    #[error("TLS：{0}")]
    Tls(String),
    #[error("请求超时：{0}")]
    Timeout(String),
    #[error("内部错误：{0}")]
    Internal(String),
    #[error("Protobuf：{0}")]
    Proto(String),
    #[error("已取消")]
    Cancelled,
}
