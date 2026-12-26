//! 各协议客户端共用的错误类型。

/// 会话操作或协议调用的结果。
pub type AppResult<T> = Result<T, AppError>;

/// 各协议客户端返回的错误类别。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// 会话、描述符池或本地文件不存在。
    #[error("未找到：{0}")]
    NotFound(String),
    /// 输入不符合协议要求。
    #[error("参数错误：{0}")]
    Validation(String),
    /// 连接或消息传输失败。
    #[error("网络错误：{0}")]
    Network(String),
    /// TLS 配置或握手失败。
    #[error("TLS：{0}")]
    Tls(String),
    /// 连接或调用超过时限。
    #[error("请求超时：{0}")]
    Timeout(String),
    /// 客户端内部错误。
    #[error("内部错误：{0}")]
    Internal(String),
    /// Protobuf 定义、反射或消息转换错误。
    #[error("Protobuf：{0}")]
    Proto(String),
    /// 调用已取消。
    #[error("已取消")]
    Cancelled,
}
