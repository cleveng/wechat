use thiserror::Error;

/// 错误类型，库内部统一使用，公开 API 通过 `anyhow::Error` 向上传递，
/// 调用方仍可通过 `downcast_ref::<WechatError>()` 获取结构化错误。
#[derive(Debug, Error)]
pub enum WechatError {
    #[error("http request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("redis command failed: {0}")]
    Redis(#[from] redis::RedisError),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("xml deserialize error: {0}")]
    Xml(#[from] quick_xml::DeError),

    #[error("xml serialize error: {0}")]
    XmlSerialize(#[from] quick_xml::SeError),

    #[error("invalid url: {0}")]
    Url(#[from] url::ParseError),

    /// 微信接口返回的业务错误（errcode != 0）
    #[error("wechat api error: errcode={errcode}, errmsg={errmsg}")]
    Api { errcode: i64, errmsg: String },

    #[error("wechat api error: {0}")]
    ApiError(String),

    #[error("access token not found in storage")]
    TokenNotFound,

    #[error("invalid request signature")]
    InvalidSignature,

    #[error("storage error: {0}")]
    Store(String),

    #[error("invalid configuration: {0}")]
    Config(String),
}

/// 公开 API 的统一返回类型。
pub type Result<T> = anyhow::Result<T>;

/// 库内部结构化错误的返回类型。
pub type WechatResult<T> = std::result::Result<T, WechatError>;
