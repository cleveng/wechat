use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::MiniProgram;
use crate::common::ensure_ok;
use crate::error::{Result, WechatError};

const WXA_CODE_UNLIMIT_URL: &str = "https://api.weixin.qq.com/wxa/getwxacodeunlimit";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct LineColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// [获取不限制数量的小程序码](https://developers.weixin.qq.com/miniprogram/dev/OpenApiDoc/qr-code/qr-code/getUnlimitedQRCode.html)
///
/// 成功时直接返回二维码图片二进制内容（`image/jpeg`），
/// 失败时返回 JSON 错误并映射为 [`WechatError::Api`]。
#[derive(Debug, Serialize)]
pub struct WxaCodeUnlimitRequest {
    /// 最大 32 个可见字符，只支持数字、大小写英文以及部分特殊字符
    pub scene: String,
    /// 页面路径，必须是已发布的小程序存在的页面
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    /// 二维码宽度，默认 430
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// 是否自动配置线条颜色，默认 true
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_color: Option<bool>,
    /// 自动配置关闭时使用的线条颜色
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_color: Option<LineColor>,
    /// 是否需要透明底色，默认 false
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_hyaline: Option<bool>,
    /// 要打开的小程序版本：`release` / `trial` / `develop`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_version: Option<String>,
}

impl MiniProgram {
    /// 获取不限制数量的小程序码图片字节。
    pub async fn get_wxa_code_unlimit(&self, req: &WxaCodeUnlimitRequest) -> Result<Vec<u8>> {
        let token = self.token().await?;

        let mut url = Url::parse(WXA_CODE_UNLIMIT_URL)?;
        url.query_pairs_mut().append_pair("access_token", &token);

        let resp = self.core.client.post(url).json(req).send().await?;
        let is_json = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("json"))
            .unwrap_or(false);

        if is_json {
            let value: Value = resp.json().await?;
            ensure_ok(&value)?;
            return Err(WechatError::ApiError(
                "unexpected json response from getwxacodeunlimit".to_string(),
            )
            .into());
        }

        if !resp.status().is_success() {
            return Err(WechatError::ApiError(format!(
                "getwxacodeunlimit http error: {}",
                resp.status()
            ))
            .into());
        }

        Ok(resp.bytes().await?.to_vec())
    }
}
