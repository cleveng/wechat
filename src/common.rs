use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde_json::Value;
use url::Url;

use crate::constants::keys;
use crate::error::{Result, WechatError, WechatResult};
use crate::storage::TokenStorage;
use crate::{Config, TokenResponse};

const TOKEN_URL: &str = "https://api.weixin.qq.com/cgi-bin/token";

/// access_token 缓存时预留的提前刷新时间，避免边界过期。
const TOKEN_REFRESH_BUFFER_SECS: u64 = 300;

/// 生成存储键：`async-wechat:{appid}:{suffix}`
pub(crate) fn cache_key(appid: &str, suffix: &str) -> String {
    format!("{}:{}:{}", keys::PREFIX, appid, suffix)
}

/// 公众号 / 小程序共享的内部核心：配置、HTTP 客户端与 token 存储。
#[derive(Clone)]
pub(crate) struct Core<C = Config> {
    pub config: C,
    pub store: Arc<dyn TokenStorage>,
    pub client: Client,
}

impl<C> Core<C> {
    pub fn new(config: C, store: impl TokenStorage + 'static) -> Self {
        Self {
            config,
            store: Arc::new(store),
            client: Client::new(),
        }
    }

    /// 读取缓存的 [`TokenResponse`]，内容损坏时删除并返回 `None`。
    pub(crate) async fn cached_token(&self, key: &str) -> Result<Option<TokenResponse>> {
        let Some(raw) = self.store.get(key).await? else {
            return Ok(None);
        };
        match serde_json::from_str::<TokenResponse>(&raw) {
            Ok(token) => Ok(Some(token)),
            Err(_) => {
                self.store.delete(key).await?;
                Ok(None)
            }
        }
    }

    /// 按 `expires_in - 300s` 的 TTL 写入 token 缓存。
    pub(crate) async fn store_token(&self, key: &str, token: &TokenResponse) -> Result<()> {
        let ttl = token
            .expires_in
            .saturating_sub(TOKEN_REFRESH_BUFFER_SECS)
            .max(60);
        self.store
            .set(
                key,
                &serde_json::to_string(token)?,
                Duration::from_secs(ttl),
            )
            .await?;
        Ok(())
    }
}

impl Core<Config> {
    pub(crate) fn cache_key(&self, suffix: &str) -> String {
        cache_key(&self.config.appid, suffix)
    }

    /// 获取（必要时刷新并缓存）客户端凭证 access_token。
    ///
    /// `kind` 用于隔离缓存命名空间，例如 `"official"` / `"mini_program"`。
    pub(crate) async fn access_token(&self, kind: &str) -> Result<String> {
        let key = self.cache_key(&format!("{kind}:access_token"));
        if let Some(token) = self.cached_token(&key).await? {
            return Ok(token.access_token);
        }

        let token = self.request_token().await?;
        self.store_token(&key, &token).await?;
        Ok(token.access_token)
    }

    async fn request_token(&self) -> Result<TokenResponse> {
        let mut url = Url::parse(TOKEN_URL)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("grant_type", "client_credential")
                .append_pair("appid", &self.config.appid)
                .append_pair("secret", &self.config.app_secret);
        }

        let value: Value = self.client.get(url).send().await?.json().await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value(value)?)
    }
}

/// 检查微信接口响应中的 `errcode`，非 0 时返回 [`WechatError::Api`]。
///
/// 微信多数接口在成功时返回 `errcode: 0` 或不返回该字段，
/// 失败时返回 `errcode` + `errmsg`。
pub(crate) fn ensure_ok(value: &Value) -> WechatResult<()> {
    if let Some(errcode) = value.get("errcode").and_then(Value::as_i64)
        && errcode != 0
    {
        let errmsg = value
            .get("errmsg")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        return Err(WechatError::Api { errcode, errmsg });
    }
    Ok(())
}
