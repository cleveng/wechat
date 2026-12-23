use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use deadpool_redis::{Pool, Runtime, redis::cmd};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

use crate::error::{WechatError, WechatResult};

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn lock<'a, T>(mutex: &'a Mutex<T>) -> MutexGuard<'a, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// 键值存储后端，用于缓存 access_token 等数据。
///
/// 实现了该 trait 的类型都可以直接传给 `OfficialAccount::new` /
/// `MiniProgram::new` / `Wechat::*` 构造函数，也可以使用内置的
/// [`TokenStore`] 枚举在 Redis / 内存 / 文件之间切换。
#[async_trait]
pub trait TokenStorage: Send + Sync {
    async fn get(&self, key: &str) -> WechatResult<Option<String>>;
    async fn set(&self, key: &str, value: &str, ttl: Duration) -> WechatResult<()>;
    async fn delete(&self, key: &str) -> WechatResult<()>;
}

/// 内置存储后端枚举。
#[derive(Clone)]
pub enum TokenStore {
    Redis(RedisStore),
    Memory(MemoryStore),
    File(FileStore),
}

impl TokenStore {
    /// 使用 Redis URL 创建存储（会立即校验连接池配置）。
    pub fn redis(url: &str) -> WechatResult<Self> {
        Ok(Self::Redis(RedisStore::new(url)?))
    }

    /// 进程内内存存储，适合单实例或开发调试。
    pub fn memory() -> Self {
        Self::Memory(MemoryStore::new())
    }

    /// JSON 文本文件存储，适合无 Redis 的轻量部署。
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File(FileStore::new(path))
    }
}

#[async_trait]
impl TokenStorage for TokenStore {
    async fn get(&self, key: &str) -> WechatResult<Option<String>> {
        match self {
            Self::Redis(s) => s.get(key).await,
            Self::Memory(s) => s.get(key).await,
            Self::File(s) => s.get(key).await,
        }
    }

    async fn set(&self, key: &str, value: &str, ttl: Duration) -> WechatResult<()> {
        match self {
            Self::Redis(s) => s.set(key, value, ttl).await,
            Self::Memory(s) => s.set(key, value, ttl).await,
            Self::File(s) => s.set(key, value, ttl).await,
        }
    }

    async fn delete(&self, key: &str) -> WechatResult<()> {
        match self {
            Self::Redis(s) => s.delete(key).await,
            Self::Memory(s) => s.delete(key).await,
            Self::File(s) => s.delete(key).await,
        }
    }
}

// ---------------------------------------------------------------------------
// Redis
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct RedisStore {
    pool: Pool,
}

impl RedisStore {
    pub fn new(url: &str) -> WechatResult<Self> {
        let config = deadpool_redis::Config::from_url(url);
        let pool = config
            .create_pool(Some(Runtime::Tokio1))
            .map_err(|e| WechatError::Store(format!("failed to create redis pool: {e}")))?;
        Ok(Self { pool })
    }
}

#[async_trait]
impl TokenStorage for RedisStore {
    async fn get(&self, key: &str) -> WechatResult<Option<String>> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| WechatError::Store(format!("redis pool error: {e}")))?;
        Ok(cmd("GET")
            .arg(key)
            .query_async::<Option<String>>(&mut conn)
            .await?)
    }

    async fn set(&self, key: &str, value: &str, ttl: Duration) -> WechatResult<()> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| WechatError::Store(format!("redis pool error: {e}")))?;
        cmd("SETEX")
            .arg(key)
            .arg(ttl.as_secs())
            .arg(value)
            .query_async::<()>(&mut conn)
            .await?;
        Ok(())
    }

    async fn delete(&self, key: &str) -> WechatResult<()> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|e| WechatError::Store(format!("redis pool error: {e}")))?;
        cmd("DEL").arg(key).query_async::<i64>(&mut conn).await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 内存
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MemoryEntry {
    value: String,
    expires_at: u64,
}

/// 进程内存储，进程退出后数据丢失。
#[derive(Clone, Default)]
pub struct MemoryStore {
    entries: Arc<Mutex<HashMap<String, MemoryEntry>>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl TokenStorage for MemoryStore {
    async fn get(&self, key: &str) -> WechatResult<Option<String>> {
        let mut entries = lock(&self.entries);
        match entries.get(key) {
            Some(entry) if entry.expires_at > now_secs() => Ok(Some(entry.value.clone())),
            Some(_) => {
                entries.remove(key);
                Ok(None)
            }
            None => Ok(None),
        }
    }

    async fn set(&self, key: &str, value: &str, ttl: Duration) -> WechatResult<()> {
        lock(&self.entries).insert(
            key.to_string(),
            MemoryEntry {
                value: value.to_string(),
                expires_at: now_secs() + ttl.as_secs(),
            },
        );
        Ok(())
    }

    async fn delete(&self, key: &str) -> WechatResult<()> {
        lock(&self.entries).remove(key);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 文件（JSON 文本）
// ---------------------------------------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
struct FileEntry {
    value: String,
    expires_at: u64,
}

/// 以 JSON 文本文件持久化的键值存储。
///
/// 文件内容形如 `{"async-wechat:xxx:access_token": {"value": "...", "expires_at": 123}}`，
/// 每次写入会整体重写文件，适合 token 这类低频小数据场景。
#[derive(Clone)]
pub struct FileStore {
    path: PathBuf,
    inner: Arc<OnceCell<Mutex<HashMap<String, FileEntry>>>>,
}

impl FileStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            inner: Arc::new(OnceCell::new()),
        }
    }

    async fn entries(&self) -> WechatResult<&Mutex<HashMap<String, FileEntry>>> {
        self.inner
            .get_or_try_init(|| async {
                let mut map = HashMap::new();
                match tokio::fs::read_to_string(&self.path).await {
                    Ok(content) => map = serde_json::from_str(&content)?,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(WechatError::Io(e)),
                }
                Ok(Mutex::new(map))
            })
            .await
    }

    async fn persist(&self, entries: &Mutex<HashMap<String, FileEntry>>) -> WechatResult<()> {
        let snapshot = lock(entries).clone();
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&self.path, serde_json::to_string_pretty(&snapshot)?).await?;
        Ok(())
    }
}

#[async_trait]
impl TokenStorage for FileStore {
    async fn get(&self, key: &str) -> WechatResult<Option<String>> {
        let entries = self.entries().await?;
        let expired = {
            let mut map = lock(entries);
            match map.get(key) {
                Some(entry) if entry.expires_at > now_secs() => {
                    return Ok(Some(entry.value.clone()));
                }
                Some(_) => {
                    map.remove(key);
                    true
                }
                None => return Ok(None),
            }
        };
        if expired {
            self.persist(entries).await?;
        }
        Ok(None)
    }

    async fn set(&self, key: &str, value: &str, ttl: Duration) -> WechatResult<()> {
        let entries = self.entries().await?;
        lock(entries).insert(
            key.to_string(),
            FileEntry {
                value: value.to_string(),
                expires_at: now_secs() + ttl.as_secs(),
            },
        );
        self.persist(entries).await
    }

    async fn delete(&self, key: &str) -> WechatResult<()> {
        let entries = self.entries().await?;
        lock(entries).remove(key);
        self.persist(entries).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_store_roundtrip() {
        let store = MemoryStore::new();
        assert_eq!(store.get("k").await.unwrap(), None);

        store.set("k", "v", Duration::from_secs(60)).await.unwrap();
        assert_eq!(store.get("k").await.unwrap().as_deref(), Some("v"));

        store.set("k", "v2", Duration::from_secs(0)).await.unwrap();
        assert_eq!(store.get("k").await.unwrap(), None);

        store.delete("k").await.unwrap();
        assert_eq!(store.get("k").await.unwrap(), None);
    }

    #[tokio::test]
    async fn file_store_roundtrip() {
        let dir = std::env::temp_dir().join(format!("async-wechat-test-{}", std::process::id()));
        let path = dir.join("token.json");
        let store = FileStore::new(&path);

        store.set("k", "v", Duration::from_secs(60)).await.unwrap();
        assert_eq!(store.get("k").await.unwrap().as_deref(), Some("v"));

        // 新实例从文件加载，应能读到同一份数据
        let store2 = FileStore::new(&path);
        assert_eq!(store2.get("k").await.unwrap().as_deref(), Some("v"));
        assert!(path.exists());

        store2.delete("k").await.unwrap();
        assert_eq!(store2.get("k").await.unwrap(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
