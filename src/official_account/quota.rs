use serde_json::Value;
use url::Url;

use crate::OfficialAccount;
use crate::common::ensure_ok;
use crate::error::Result;

const CLEAR_QUOTA_URL: &str = "https://api.weixin.qq.com/cgi-bin/clear_quota";

impl OfficialAccount {
    /// [清空api的调用quota](https://developers.weixin.qq.com/doc/offiaccount/openApi/clear_quota.html)
    pub async fn clear_quota(&self) -> Result<()> {
        let token = self.token().await?;

        let mut url = Url::parse(CLEAR_QUOTA_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        let value: Value = self
            .core
            .client
            .post(url)
            .json(&serde_json::json!({ "appid": self.core.config.appid }))
            .send()
            .await?
            .json()
            .await?;
        ensure_ok(&value)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use crate::{Config, OfficialAccount, TokenStore};

    #[tokio::test]
    async fn clear_quota() {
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

        let at = account.clear_quota().await;
        println!("clear_quota: {at:#?}");
    }
}
