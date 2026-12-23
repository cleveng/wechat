use serde_json::Value;
use url::Url;

use crate::MiniProgram;
use crate::TokenResponse;
use crate::common::{Core, ensure_ok};
use crate::error::Result;

const STABLE_TOKEN_URL: &str = "https://api.weixin.qq.com/cgi-bin/stable_token";

fn stable_token_key(core: &Core) -> String {
    core.cache_key("mini_program:stable_token")
}

impl MiniProgram {
    /// [获取接口调用凭据 access_token](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/mp-access-token/getAccessToken.html)
    ///
    /// token 会按 appid 缓存在存储后端中，过期前自动刷新。
    pub async fn token(&self) -> Result<String> {
        self.core.access_token("mini_program").await
    }

    /// [获取 stable access_token](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/mp-access-token/getStableAccessToken.html)
    ///
    /// stable_token 在 `force_refresh = false` 时保持不变，适合多实例共享；
    /// 传 `true` 会强制微信侧签发新 token（旧 token 立即失效，需谨慎使用）。
    pub async fn stable_token(&self, force_refresh: bool) -> Result<String> {
        let key = stable_token_key(&self.core);
        if !force_refresh && let Some(token) = self.core.cached_token(&key).await? {
            return Ok(token.access_token);
        }

        let value: Value = self
            .core
            .client
            .post(Url::parse(STABLE_TOKEN_URL)?)
            .json(&serde_json::json!({
                "grant_type": "client_credential",
                "appid": self.core.config.appid,
                "secret": self.core.config.app_secret,
                "force_refresh": force_refresh,
            }))
            .send()
            .await?
            .json()
            .await?;
        ensure_ok(&value)?;
        let token: TokenResponse = serde_json::from_value(value)?;
        self.core.store_token(&key, &token).await?;
        Ok(token.access_token)
    }
}
