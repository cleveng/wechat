use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::OfficialAccount;

#[cfg(test)]
mod tests {
    use crate::official_account::signature;

    #[tokio::test]
    async fn request_validate() {
        let sha1 = "3baae9808b7f85925be470f303cc7b5d035a1c1c".to_string();
        let sha2 = signature::signature("wechat", "1744100071", "952645420");

        println!("签名: {}", sha1 == sha2);
    }
}

/// 公众号消息推送 / URL 验证的查询参数。
#[derive(Debug, Serialize, Deserialize)]
pub struct WechatQuery {
    pub timestamp: String,
    pub nonce: String,
    pub signature: String,
    /// 验证时才需要
    pub echostr: Option<String>,
}

impl OfficialAccount {
    /// 校验微信请求签名，确保请求来自微信服务器。
    pub async fn request_validate(&self, query: WechatQuery) -> bool {
        let sha1 = signature(&self.core.config.token, &query.timestamp, &query.nonce);
        sha1 == query.signature
    }
}

/// [消息签名](https://developers.weixin.qq.com/doc/offiaccount/Message_Management/Message_encryption_and_decryption_instructions.html)
pub fn signature(token: &str, timestamp: &str, nonce: &str) -> String {
    let mut params = [token.to_string(), timestamp.to_string(), nonce.to_string()];
    params.sort();

    let combined = params.join("");

    let mut hasher = Sha1::new();
    hasher.update(combined.as_bytes());
    let result = hasher.finalize();

    format!("{:x}", result)
}
