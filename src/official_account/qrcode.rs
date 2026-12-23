use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;
use urlencoding::encode;

use crate::OfficialAccount;
use crate::common::ensure_ok;
use crate::error::Result;

pub(crate) const QR_CREATE_URL: &str = "https://api.weixin.qq.com/cgi-bin/qrcode/create";
pub(crate) const QR_IMG_URL: &str = "https://mp.weixin.qq.com/cgi-bin/showqrcode?ticket=";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TicketActionName {
    QrScene,         // => QR_SCENE
    QrStrScene,      // => QR_STR_SCENE
    QrLimitScene,    // => QR_LIMIT_SCENE
    QrLimitStrScene, // => QR_LIMIT_STR_SCENE
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TicketActionInfo {
    pub scene: TicketScene,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TicketScene {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_str: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TicketRequest {
    /// 临时二维码的有效期（秒）；永久二维码不传该字段。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expire_seconds: Option<u64>,
    pub action_name: TicketActionName,
    pub action_info: TicketActionInfo,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TicketResponse {
    pub ticket: String,
    pub expire_seconds: u64,
    pub url: String,
}

impl TicketRequest {
    fn new(action_name: TicketActionName, expire_seconds: Option<u64>, scene: TicketScene) -> Self {
        Self {
            expire_seconds,
            action_name,
            action_info: TicketActionInfo { scene },
        }
    }

    fn str_scene(scene: impl Into<String>) -> TicketScene {
        TicketScene {
            scene_id: None,
            scene_str: Some(scene.into()),
        }
    }

    fn id_scene(scene_id: u32) -> TicketScene {
        TicketScene {
            scene_id: Some(scene_id),
            scene_str: None,
        }
    }

    /// 临时二维码（`QR_STR_SCENE`）：字符串场景值，最长 64 字节。
    /// `expire_seconds` 会被限制在 60~2592000 秒。
    pub fn temporary_str_scene(expire_seconds: u64, scene: impl Into<String>) -> Self {
        Self::new(
            TicketActionName::QrStrScene,
            Some(expire_seconds.clamp(60, 2592000)),
            Self::str_scene(scene),
        )
    }

    /// 临时二维码（`QR_SCENE`）：数字场景值。
    pub fn temporary_scene(expire_seconds: u64, scene_id: u32) -> Self {
        Self::new(
            TicketActionName::QrScene,
            Some(expire_seconds.clamp(60, 2592000)),
            Self::id_scene(scene_id),
        )
    }

    /// 永久二维码（`QR_LIMIT_STR_SCENE`）：字符串场景值，最长 64 字节。
    pub fn forever_str_scene(scene: impl Into<String>) -> Self {
        Self::new(
            TicketActionName::QrLimitStrScene,
            None,
            Self::str_scene(scene),
        )
    }

    /// 永久二维码（`QR_LIMIT_SCENE`）：数字场景值。
    pub fn forever_scene(scene_id: u32) -> Self {
        Self::new(
            TicketActionName::QrLimitScene,
            None,
            Self::id_scene(scene_id),
        )
    }
}

impl TicketResponse {
    /// 生成展示二维码图片的 URL。
    pub fn show_qrcode(&self) -> String {
        let ticket = encode(&self.ticket);
        format!("{}{}", QR_IMG_URL, ticket)
    }
}

impl OfficialAccount {
    /// [Create a QR code ticket for the official account](https://developers.weixin.qq.com/doc/offiaccount/Account_Management/Generating_a_Parametric_QR_Code.html)
    pub async fn get_qr_ticket(&self, req: TicketRequest) -> Result<TicketResponse> {
        let token = self.token().await?;

        let mut url = Url::parse(QR_CREATE_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        let value: Value = self
            .core
            .client
            .post(url)
            .json(&req)
            .send()
            .await?
            .json()
            .await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value(value)?)
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use crate::{Config, OfficialAccount, TokenStore, official_account::qrcode::TicketRequest};
    use std::env;

    #[tokio::test]
    async fn get_qr_ticket() {
        dotenv::dotenv().ok();

        let (Ok(appid), Ok(app_secret), Ok(redis_url)) = (
            env::var("APPID"),
            env::var("APP_SECRET"),
            env::var("REDIS_URL"),
        ) else {
            eprintln!("skip: APPID/APP_SECRET/REDIS_URL not set");
            return;
        };

        let config = Config {
            appid,
            app_secret,
            token: "wechat".to_string(),
            encoding_aes_key: None,
        };
        let account = OfficialAccount::new(config, TokenStore::redis(&redis_url).unwrap());

        let key = format!("login:{}", Uuid::new_v4());
        let params = TicketRequest::temporary_str_scene(200000, key);

        let at = account.get_qr_ticket(params).await;
        println!("get_qr_ticket: {:#?}", at.unwrap().show_qrcode());
    }
}
