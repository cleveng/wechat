use crate::common::Core;

pub mod login;
pub mod message;
pub mod qrcode;
pub mod token;

/// 微信小程序客户端。
///
/// 通过 [`crate::MiniProgram::new`] / [`crate::MiniProgram::with_redis`]
/// 构造，token 等数据通过可插拔的 [`crate::TokenStorage`] 存储。
#[derive(Clone)]
pub struct MiniProgram {
    pub(crate) core: Core,
}
