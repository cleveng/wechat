use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use url::Url;

use crate::OfficialAccount;
use crate::common::ensure_ok;
use crate::constants::keys;
use crate::error::{Result, WechatError};

const OAUTH2_AUTHORIZE_URL: &str = "https://open.weixin.qq.com/connect/oauth2/authorize";
const OAUTH2_TOKEN_URL: &str = "https://api.weixin.qq.com/sns/oauth2/access_token";
const USERINFO_URL: &str = "https://api.weixin.qq.com/sns/userinfo";

/// oauth2 access_token 距离过期的提前刷新缓冲（秒）。
const OAUTH2_TOKEN_REFRESH_BUFFER_SECS: u64 = 300;

/// [网页授权 access_token 响应](https://developers.weixin.qq.com/doc/offiaccount/OA_Web_Apps/Wechat_webpage_authorization.html)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AccessTokenResponse {
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: String,
    #[serde(rename = "openid")]
    pub open_id: String,
    pub scope: String,
    #[serde(rename = "unionid")]
    pub union_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BasicResponse {
    pub errcode: i64,
    pub errmsg: String,
}

#[derive(Debug, Deserialize)]
pub struct UserInfoResponse {
    #[serde(rename = "openid")]
    pub open_id: String,
    pub nickname: Option<String>,
    pub sex: Option<i64>,
    pub province: Option<String>,
    pub city: Option<String>,
    pub country: Option<String>,
    #[serde(rename = "headimgurl")]
    pub profile_url: Option<String>,
    pub privilege: Option<Vec<String>>,
    #[serde(rename = "unionid")]
    pub union_id: Option<String>,
}

fn oauth2_cache_key(open_id: &str) -> String {
    format!("{}:oauth2:{open_id}", keys::PREFIX)
}

impl OfficialAccount {
    /// [获取跳转的url地址](https://developers.weixin.qq.com/doc/offiaccount/OA_Web_Apps/Wechat_webpage_authorization.html)
    pub fn get_redirect_url(
        &self,
        redirect_uri: String,
        scope: String,
        state: Option<String>,
    ) -> String {
        let mut url = Url::parse(OAUTH2_AUTHORIZE_URL).expect("invalid const url");
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("appid", &self.core.config.appid)
                .append_pair("redirect_uri", &redirect_uri)
                .append_pair("response_type", "code")
                .append_pair("scope", &scope)
                .append_pair("state", state.as_deref().unwrap_or(""));
        }
        format!("{}#wechat_redirect", url)
    }

    /// [Exchanges the given authorization code for an access token using the WeChat API](https://developers.weixin.qq.com/doc/offiaccount/Basic_Information/get_oauth2_token.html)
    ///
    /// 成功后会把 `AccessTokenResponse` 按 `openid` 缓存到存储后端，
    /// 供 [`Self::get_userinfo`] 复用。
    pub async fn get_oauth2_token(&self, code: &str) -> Result<AccessTokenResponse> {
        let mut url = Url::parse(OAUTH2_TOKEN_URL)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("appid", &self.core.config.appid)
                .append_pair("secret", &self.core.config.app_secret)
                .append_pair("code", code)
                .append_pair("grant_type", "authorization_code");
        }

        let value: Value = self.core.client.get(url).send().await?.json().await?;
        ensure_ok(&value)?;
        let token: AccessTokenResponse = serde_json::from_value(value)?;

        let ttl = token
            .expires_in
            .saturating_sub(OAUTH2_TOKEN_REFRESH_BUFFER_SECS)
            .max(60);
        self.core
            .store
            .set(
                &oauth2_cache_key(&token.open_id),
                &serde_json::to_string(&token)?,
                Duration::from_secs(ttl),
            )
            .await?;

        Ok(token)
    }

    /// Retrieves user information from WeChat API using the provided `openid`.
    ///
    /// 需要先通过 [`Self::get_oauth2_token`] 完成网页授权，
    /// 其返回的 access_token 会按 openid 缓存。
    pub async fn get_userinfo(&self, openid: &str) -> Result<UserInfoResponse> {
        let key = oauth2_cache_key(openid);
        let raw = self
            .core
            .store
            .get(&key)
            .await?
            .ok_or(WechatError::TokenNotFound)?;
        let token: AccessTokenResponse = serde_json::from_str(&raw)?;

        let mut url = Url::parse(USERINFO_URL)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("access_token", &token.access_token)
                .append_pair("openid", openid)
                .append_pair("lang", "zh_CN");
        }

        let value: Value = self.core.client.get(url).send().await?.json().await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value(value)?)
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use crate::{Config, OfficialAccount, TokenStore};

    #[test]
    fn get_redirect_url() {
        dotenv::dotenv().ok();

        let (Ok(appid), Ok(app_secret), Ok(redis_url), Ok(redirect_uri)) = (
            env::var("APPID"),
            env::var("APP_SECRET"),
            env::var("REDIS_URL"),
            env::var("REDIRECT_URI"),
        ) else {
            eprintln!("skip: APPID/APP_SECRET/REDIS_URL/REDIRECT_URI not set");
            return;
        };

        let config = Config {
            appid,
            app_secret,
            token: "wechat".to_string(),
            encoding_aes_key: None,
        };
        let account = OfficialAccount::new(config, TokenStore::redis(&redis_url).unwrap());

        let url = account.get_redirect_url(redirect_uri, "snsapi_userinfo".to_string(), None);
        println!("url: {:#?}", url);
    }
}
