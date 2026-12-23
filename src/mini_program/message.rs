use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::MiniProgram;
use crate::common::ensure_ok;
use crate::error::Result;

const SUBSCRIBE_MESSAGE_URL: &str = "https://api.weixin.qq.com/cgi-bin/message/subscribe/send";

/// 订阅消息模板中的一个数据项，`value` 为展示内容。
#[derive(Debug, Clone, Serialize)]
pub struct SubscribeMessageData {
    pub value: String,
}

/// [发送订阅消息](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/mp-message/subscribe-message/sendMessage.html)
#[derive(Debug, Serialize)]
pub struct SubscribeMessageRequest {
    /// 接收者 openid
    pub touser: String,
    /// 订阅模板 ID
    pub template_id: String,
    /// 点击模板卡片后跳转的小程序页面路径
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// 进入小程序的版本：`formal` / `trial` / `developer`，默认 `formal`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub miniprogram_state: Option<String>,
    /// 语言类型：`zh_CN` / `zh_HK` / `zh_TW` / `en_US`，默认 `zh_CN`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// 模板数据，key 为模板字段名（如 `thing1`、`time2`）
    pub data: HashMap<String, SubscribeMessageData>,
}

impl MiniProgram {
    /// 发送订阅消息给指定用户。
    pub async fn send_subscribe_message(&self, req: &SubscribeMessageRequest) -> Result<()> {
        let token = self.token().await?;

        let mut url = Url::parse(SUBSCRIBE_MESSAGE_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        let value: Value = self
            .core
            .client
            .post(url)
            .json(req)
            .send()
            .await?
            .json()
            .await?;
        ensure_ok(&value)?;
        Ok(())
    }
}
