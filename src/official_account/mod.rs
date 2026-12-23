use crate::common::Core;

pub mod core;
pub mod menu;
pub mod message;
pub mod qrcode;
pub mod quota;
pub mod signature;
pub mod token;
pub mod user;

/// 微信公众号客户端。
///
/// 通过 [`crate::OfficialAccount::new`] / [`crate::OfficialAccount::with_redis`]
/// 构造，token 等数据通过可插拔的 [`crate::TokenStorage`] 存储。
#[derive(Clone)]
pub struct OfficialAccount {
    pub(crate) core: Core,
}
