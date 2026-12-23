mod common;
mod constants;
mod error;
mod storage;

pub mod mini_program;
pub mod official_account;

pub use error::{Result, WechatError, WechatResult};
pub use storage::{FileStore, MemoryStore, RedisStore, TokenStorage, TokenStore};

use common::Core;
use mini_program::MiniProgram;
use official_account::OfficialAccount;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 微信应用（公众号 / 小程序）共用的配置。
#[derive(Clone, Debug)]
pub struct Config {
    pub appid: String,
    pub app_secret: String,
    /// 公众号的消息校验 token；小程序可留空。
    pub token: String,
    /// 公众号消息加解密 key；小程序可为 `None`。
    pub encoding_aes_key: Option<String>,
}

/// `cgi-bin/token` 接口返回的客户端凭证。
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TokenResponse {
    pub access_token: String,
    pub expires_in: u64,
}

impl OfficialAccount {
    /// 创建公众号实例。
    ///
    /// `store` 可以是 [`TokenStore`] 枚举，也可以是任意实现了
    /// [`TokenStorage`] 的自定义存储（Redis / 内存 / 文件等）。
    pub fn new(config: Config, store: impl TokenStorage + 'static) -> Self {
        Self {
            core: Core::new(config, store),
        }
    }

    /// 使用 Redis URL 创建公众号实例的便捷方法。
    pub fn with_redis(config: Config, redis_url: &str) -> Result<Self> {
        Ok(Self::new(config, TokenStore::redis(redis_url)?))
    }

    pub fn config(&self) -> &Config {
        &self.core.config
    }
}

impl MiniProgram {
    /// 创建小程序实例，参数含义同 [`OfficialAccount::new`]。
    pub fn new(config: Config, store: impl TokenStorage + 'static) -> Self {
        Self {
            core: Core::new(config, store),
        }
    }

    /// 使用 Redis URL 创建小程序实例的便捷方法。
    pub fn with_redis(config: Config, redis_url: &str) -> Result<Self> {
        Ok(Self::new(config, TokenStore::redis(redis_url)?))
    }

    pub fn config(&self) -> &Config {
        &self.core.config
    }
}

/// 对公众号 / 小程序的统一封装。
///
/// - 显式调用：通过 [`Wechat::official_account`] / [`Wechat::mini_program`] 构造；
/// - 自适应调用：通过 [`Wechat::detect`] 自动探测 appid 对应的账号类型。
#[derive(Clone)]
pub enum Wechat {
    OfficialAccount(OfficialAccount),
    MiniProgram(MiniProgram),
}

impl Wechat {
    pub fn official_account(config: Config, store: impl TokenStorage + 'static) -> Self {
        Self::OfficialAccount(OfficialAccount::new(config, store))
    }

    pub fn mini_program(config: Config, store: impl TokenStorage + 'static) -> Self {
        Self::MiniProgram(MiniProgram::new(config, store))
    }

    /// 通过调用小程序专属的 `stable_token` 接口探测账号类型。
    ///
    /// 注意：探测会真实请求微信接口（对小程序会签发一个 stable access_token，
    /// 该 token 可复用，不会造成额外配额消耗）。
    pub async fn detect(config: Config, store: impl TokenStorage + 'static) -> Result<Self> {
        #[derive(Serialize)]
        struct Probe<'a> {
            grant_type: &'a str,
            appid: &'a str,
            secret: &'a str,
            force_refresh: bool,
        }

        let value: Value = reqwest::Client::new()
            .post("https://api.weixin.qq.com/cgi-bin/stable_token")
            .json(&Probe {
                grant_type: "client_credential",
                appid: &config.appid,
                secret: &config.app_secret,
                force_refresh: false,
            })
            .send()
            .await?
            .json()
            .await
            .unwrap_or(Value::Null);

        if value.get("access_token").is_some() {
            Ok(Self::mini_program(config, store))
        } else {
            Ok(Self::official_account(config, store))
        }
    }

    /// 当前账号的 appid。
    pub fn appid(&self) -> &str {
        match self {
            Self::OfficialAccount(a) => &a.core.config.appid,
            Self::MiniProgram(m) => &m.core.config.appid,
        }
    }

    /// 账号类型标识：`"official_account"` 或 `"mini_program"`。
    pub fn kind(&self) -> &'static str {
        match self {
            Self::OfficialAccount(_) => "official_account",
            Self::MiniProgram(_) => "mini_program",
        }
    }

    /// 获取当前账号的 access_token（内部带缓存）。
    pub async fn token(&self) -> Result<String> {
        match self {
            Self::OfficialAccount(a) => a.token().await,
            Self::MiniProgram(m) => m.token().await,
        }
    }
}

impl From<OfficialAccount> for Wechat {
    fn from(account: OfficialAccount) -> Self {
        Self::OfficialAccount(account)
    }
}

impl From<MiniProgram> for Wechat {
    fn from(mini: MiniProgram) -> Self {
        Self::MiniProgram(mini)
    }
}
