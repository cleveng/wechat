use serde_json::Value;
use url::Url;

use crate::OfficialAccount;
use crate::common::ensure_ok;
use crate::error::Result;

pub(crate) const DELETE_MENU_URL: &str = "https://api.weixin.qq.com/cgi-bin/menu/delete";

impl OfficialAccount {
    /// [Deletes all custom menus for the official account](https://developers.weixin.qq.com/doc/offiaccount/Custom_Menus/Deleting_Custom-Defined_Menu.html)
    pub async fn delete_menu(&self) -> Result<()> {
        let token = self.token().await?;

        let mut url = Url::parse(DELETE_MENU_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        let value: Value = self.core.client.post(url).send().await?.json().await?;
        ensure_ok(&value)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use crate::{Config, OfficialAccount, TokenStore};

    #[tokio::test]
    async fn delete_menu() {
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
        let result = account.delete_menu().await;
        println!("delete_menu: {result:#?}");
    }
}
