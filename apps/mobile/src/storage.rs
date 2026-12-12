//! 移动端本地存储初始化与配置读写（与桌面端共用统一 TOML 布局）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use lanpath_client::singbox_overwrite::SingboxOverwriteStore;
use lanpath_client::{ClientConfig, RequestProxyMode, resource_storage, settings};
use lanpath_common::{CoreType, LanpathResult};

pub const DEFAULT_MIXED_PORT: u16 = 17899;
pub const DEFAULT_CLASH_API_PORT: u16 = 19090;

static STORAGE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    STORAGE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// 初始化移动端数据根目录（Android `filesDir`）：
/// 1. 建齐子目录（`logs/`、`runtime/db/`）；
/// 2. 应用待恢复备份（若有 `.backup-pending`）；
/// 3. 确保 `app.toml`、`subscriptions.toml` 与 sing-box 切片默认结构存在。
pub fn ensure_initialized(root: &Path) -> LanpathResult<PathBuf> {
    let _guard = lock();
    fs::create_dir_all(root)?;
    fs::create_dir_all(root.join("logs"))?;
    fs::create_dir_all(root.join("runtime/db"))?;
    lanpath_client::backup::apply_pending_at_startup(root)?;

    if !settings::ensure_clash_secret(root)? {
        let mut config = ClientConfig::new(
            root.to_path_buf(),
            String::new(),
            String::new(),
            PathBuf::new(),
        );
        config.core_type = CoreType::SingBox;
        config.request_proxy_mode = RequestProxyMode::None;
        config.mitm_enabled = false;
        config.mixed_port = DEFAULT_MIXED_PORT;
        config.clash_api_port = DEFAULT_CLASH_API_PORT;
        config.clash_api_enabled = true;
        config.clash_api_secret = settings::generate_clash_secret();
        config.tun_enabled = true;
        config.tun_stack = "go".to_owned();
        config.tun_auto_route = true;
        settings::persist_client(
            &settings::app_settings_path(root),
            &serde_json::to_value(&config)?,
        )?;
    }
    if !root.join(resource_storage::SUBSCRIPTIONS_FILE).is_file() {
        resource_storage::persist_subscriptions(root, &[])?;
    }
    SingboxOverwriteStore::new(root.to_path_buf()).ensure_initialized()?;
    Ok(root.to_path_buf())
}

pub fn load_config(root: &Path) -> LanpathResult<ClientConfig> {
    let mut cfg = ClientConfig::load(root)?;
    // 移动端固定仅支持 sing-box，无 MITM。
    cfg.core_type = CoreType::SingBox;
    cfg.mitm_enabled = false;
    if cfg.mixed_port == 0 {
        cfg.mixed_port = DEFAULT_MIXED_PORT;
    }
    if cfg.clash_api_port == 0 {
        cfg.clash_api_port = DEFAULT_CLASH_API_PORT;
    }
    cfg.clash_api_enabled = true;
    cfg.tun_enabled = true;
    Ok(cfg)
}

pub fn save_config(cfg: &ClientConfig) -> LanpathResult<()> {
    let _guard = lock();
    if cfg.clash_api_secret.trim().is_empty() {
        return Err(lanpath_common::LanpathError::Validation(
            "Clash API 密钥不能为空".into(),
        ));
    }
    cfg.save()
}
