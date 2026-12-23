# async-wechat

Rust 微信 SDK，支持**微信公众号**与**微信小程序**，异步（tokio）、可插拔 token 存储、统一错误处理。

## 特性

- 公众号：网页授权（OAuth2）、用户信息、临时/永久二维码、菜单管理、API quota 清理、消息推送验签（actix-web extractor）
- 小程序：`access_token` / `stable_token`、`code2session` 登录、获取手机号、订阅消息、不限制数量小程序码
- token 缓存自动刷新（`expires_in - 300s`），存储后端可插拔：**Redis / 内存 / JSON 文件**
- `Wechat` 枚举支持显式调用或自动探测账号类型
- 统一错误：`anyhow::Result` 对外，`WechatError`（thiserror）对内可 `downcast`

## 安装

```toml
[dependencies]
async-wechat = { path = "..." }   # 或 git / crates.io
```

## 快速开始

### 基础配置

```rust
use async_wechat::{Config, OfficialAccount, MiniProgram, TokenStore};

let config = Config {
    appid: "wx...".to_string(),
    app_secret: "secret".to_string(),
    token: "wechat".to_string(),          // 公众号消息校验 token，小程序可留空
    encoding_aes_key: None,               // 公众号消息加解密 key，可选
};
```

### 存储后端

```rust
// Redis（生产推荐）
let store = TokenStore::redis("redis://127.0.0.1:6379")?;

// 进程内存（单实例 / 开发调试，重启丢失）
let store = TokenStore::memory();

// JSON 文本文件（无 Redis 的轻量部署）
let store = TokenStore::file("./data/wechat-token.json");
```

也可以直接传具体类型或自定义实现 `TokenStorage` 的存储：

```rust
use async_wechat::{MemoryStore, TokenStorage};

// 实现了 TokenStorage 的类型均可直接传入
let account = OfficialAccount::new(config.clone(), MemoryStore::new());
```

### 公众号

```rust
let account = OfficialAccount::new(config.clone(), TokenStore::memory());
// 或：OfficialAccount::with_redis(config.clone(), "redis://127.0.0.1:6379")?;

// 1. 获取接口调用凭据（内部自动缓存刷新）
let token = account.token().await?;

// 2. 网页授权：生成跳转 URL -> code 换 token -> 拉取用户信息
let url = account.get_redirect_url(
    "https://example.com/callback".into(),
    "snsapi_userinfo".into(),
    Some("state".into()),
);
let oauth = account.get_oauth2_token("CODE_FROM_WECHAT").await?;
let info = account.get_userinfo(&oauth.open_id).await?;
println!("{} {}", info.open_id, info.nickname.unwrap_or_default());

// 3. 二维码（TicketRequest 提供便捷构造器，也可手动组装）
use async_wechat::official_account::qrcode::TicketRequest;

// 临时二维码：字符串场景值（expire_seconds 自动限制在 60~2592000）
let req = TicketRequest::temporary_str_scene(2592000, "scene1");
// 临时二维码：数字场景值 → TicketRequest::temporary_scene(60, 123)
// 永久二维码：字符串/数字场景值 → forever_str_scene / forever_scene

let ticket = account.get_qr_ticket(req).await?;
println!("二维码地址: {}", ticket.show_qrcode());

// 4. 用户信息 / 菜单 / quota
let user = account.get_user_by_open_id("OPENID").await?;
account.delete_menu().await?;
account.clear_quota().await?;
```

### 小程序

```rust
let mini = MiniProgram::new(config.clone(), TokenStore::memory());
// 或：MiniProgram::with_redis(config.clone(), "redis://127.0.0.1:6379")?;

// access_token（缓存）/ stable_token（多实例共享，force_refresh 强制刷新）
let token = mini.token().await?;
let stable = mini.stable_token(false).await?;

// wx.login 的 code 换 openid + session_key
let session = mini.code2session("JS_CODE").await?;
println!("{}", session.open_id);

// getPhoneNumber 回调的 code 换手机号
let phone = mini.get_phone_number("PHONE_CODE").await?;
println!("{}", phone.phone_number);

// 发送订阅消息
use std::collections::HashMap;
use async_wechat::mini_program::message::{
    SubscribeMessageData, SubscribeMessageRequest,
};
let mut data = HashMap::new();
data.insert("thing1".to_string(), SubscribeMessageData { value: "标题".into() });
mini.send_subscribe_message(&SubscribeMessageRequest {
    touser: session.open_id.clone(),
    template_id: "TEMPLATE_ID".into(),
    page: Some("pages/index/index".into()),
    miniprogram_state: Some("formal".into()),
    lang: None,
    data,
}).await?;

// 不限制数量的小程序码（返回 JPEG 字节）
use async_wechat::mini_program::qrcode::WxaCodeUnlimitRequest;
let png = mini.get_wxa_code_unlimit(&WxaCodeUnlimitRequest {
    scene: "scene1".into(),
    page: Some("pages/index/index".into()),
    width: Some(430),
    auto_color: None, line_color: None, is_hyaline: None, env_version: None,
}).await?;
std::fs::write("qrcode.jpg", png)?;
```

### 公众号 / 小程序统一调用

不知道 appid 类型时用 `Wechat::detect` 自动探测（会真实请求一次微信接口）：

```rust
use async_wechat::Wechat;

let wechat = Wechat::detect(config.clone(), TokenStore::memory()).await?;
println!("{} -> {}", wechat.appid(), wechat.kind()); // official_account / mini_program
let token = wechat.token().await?;
```

显式指定类型：

```rust
let wechat = Wechat::official_account(config.clone(), TokenStore::memory());
// let wechat = Wechat::mini_program(config.clone(), TokenStore::memory());
// 也可以从具体客户端转换：Wechat::from(account)
```

### actix-web 消息推送（仅公众号）

`MessageHandler` 作为 extractor 使用，需先把 `OfficialAccount` 注册进 app data：

```rust
use actix_web::{web, App, HttpServer, HttpResponse};
use async_wechat::official_account::message::MessageHandler;

let account = OfficialAccount::new(config, TokenStore::memory());

HttpServer::new(move || {
    App::new()
        .app_data(web::Data::new(account.clone()))
        .route("/wechat", web::post().to(handler))
})
.await?;

async fn handler(msg: MessageHandler) -> HttpResponse {
    let reply = msg.message.plaintext("收到！");
    HttpResponse::Ok().body(reply.to_xml().unwrap())
}
```

> `MessageHandler` 通过 `app_data::<Data<OfficialAccount>>()` 读取消息校验 token，
> 因此必须将 `OfficialAccount` 注册进 actix app data（如上）。

## 错误处理

所有公开 API 返回 `anyhow::Result<T>`。微信业务错误可向下转型：

```rust
match account.token().await {
    Ok(t) => println!("{t}"),
    Err(e) => {
        if let Some(wechat_err) = e.downcast_ref::<async_wechat::WechatError>() {
            // WechatError::Api { errcode, errmsg } 等
        }
    }
}
```

## 缓存键规则

存储键形如 `async_wechat:{appid}:{suffix}`：

| 键                              | 内容                    |
| ------------------------------- | ----------------------- |
| `...:official:access_token`     | 公众号全局 access_token |
| `...:mini_program:access_token` | 小程序 access_token     |
| `...:mini_program:stable_token` | 小程序 stable_token     |
| `async_wechat:oauth2:{openid}`  | 公众号网页授权 token    |

## 注意事项

- access_token 全局唯一，多实例部署时**必须**使用共享存储（Redis），否则会互相顶掉
- reqwest 使用 rustls（不依赖系统 OpenSSL）
- 消息加解密（`encoding_aes_key`）暂未实现，仅支持明文模式验签
