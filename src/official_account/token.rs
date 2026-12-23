use crate::OfficialAccount;
use crate::error::Result;

impl OfficialAccount {
    /// [获取接口调用凭据 access_token](https://developers.weixin.qq.com/doc/offiaccount/Basic_Information/Get_access_token.html)
    ///
    /// token 会按 appid 缓存在存储后端中，过期前自动刷新。
    pub async fn token(&self) -> Result<String> {
        self.core.access_token("official").await
    }
}
