use serde_json::Value;
use url::Url;

use crate::OfficialAccount;
use crate::common::ensure_ok;
use crate::error::Result;

use super::core::UserInfoResponse;

const USER_INFO_URL: &str = "https://api.weixin.qq.com/cgi-bin/user/info";

impl OfficialAccount {
    /// [获取用户基本信息（含UnionID）](https://developers.weixin.qq.com/doc/offiaccount/User_Management/Get_users_basic_information_UnionID.html)
    pub async fn get_user_by_open_id(&self, open_id: &str) -> Result<UserInfoResponse> {
        let token = self.token().await?;

        let mut url = Url::parse(USER_INFO_URL)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("access_token", &token)
                .append_pair("openid", open_id)
                .append_pair("lang", "zh_CN");
        }

        let value: Value = self.core.client.get(url).send().await?.json().await?;
        ensure_ok(&value)?;
        Ok(serde_json::from_value(value)?)
    }
}
