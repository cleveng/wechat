use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::MiniProgram;
use crate::common::ensure_ok;
use crate::error::Result;

const JSCODE2SESSION_URL: &str = "https://api.weixin.qq.com/sns/jscode2session";
const PHONE_NUMBER_URL: &str = "https://api.weixin.qq.com/wxa/business/getuserphonenumber";

/// [code2session 返回的会话信息](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/user-login/code2Session.html)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Code2SessionResponse {
    #[serde(rename = "openid")]
    pub open_id: String,
    #[serde(rename = "session_key")]
    pub session_key: String,
    #[serde(rename = "unionid")]
    pub union_id: Option<String>,
}

/// 微信实名认证的手机号信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhoneInfo {
    #[serde(rename = "phoneNumber")]
    pub phone_number: String,
    #[serde(rename = "purePhoneNumber")]
    pub pure_phone_number: String,
    #[serde(rename = "countryCode")]
    pub country_code: String,
    pub watermark: Option<Value>,
}

impl MiniProgram {
    /// [登录凭证校验](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/user-login/code2Session.html)
    ///
    /// 用小程序端 `wx.login` 拿到的 `js_code` 换取 `openid` / `session_key`。
    pub async fn code2session(&self, js_code: &str) -> Result<Code2SessionResponse> {
        let mut url = Url::parse(JSCODE2SESSION_URL)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("appid", &self.core.config.appid)
                .append_pair("secret", &self.core.config.app_secret)
                .append_pair("js_code", js_code)
                .append_pair("grant_type", "authorization_code");
        }

        let value: Value = self.core.client.get(url).send().await?.json().await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value(value)?)
    }

    /// [获取用户手机号](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/user-info/phone-number/getPhoneNumber.html)
    ///
    /// `code` 来自小程序端 `button open-type="getPhoneNumber"` 回调中的 `e.detail.code`。
    pub async fn get_phone_number(&self, code: &str) -> Result<PhoneInfo> {
        let token = self.token().await?;

        let mut url = Url::parse(PHONE_NUMBER_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        #[derive(Deserialize)]
        struct Response {
            phone_info: PhoneInfo,
        }

        let value: Value = self
            .core
            .client
            .post(url)
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await?
            .json()
            .await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value::<Response>(value)?.phone_info)
    }
}
