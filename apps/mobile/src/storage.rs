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
    lanpath_client::rules::builtins::initialize(root, rule_version())?;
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

pub(crate) fn rule_version() -> u64 {
    let version = crate::platform::current_platform()
        .vpn_status()
        .core_version;
    lanpath_client::rules::builtins::format_version(&version)
}

use lanpath_client::rulesets::{RuleSetEntry, RuleSetSource, RuleSetStore};

/// 下载期间可能有新的本地条件写入。只合并来源未变的远程缓存状态。
pub(crate) fn merge_updates(
    store: &RuleSetStore,
    updated: &[RuleSetEntry],
) -> LanpathResult<Vec<RuleSetEntry>> {
    let _guard = lock();
    let mut latest = store.load_manifest()?;
    for item in &mut latest.items {
        if matches!(item.source, RuleSetSource::Remote { .. })
            && let Some(remote) = updated
                .iter()
                .find(|e| e.id == item.id && e.source == item.source)
        {
            item.remote_state = remote.remote_state.clone();
        }
    }
    store.save_manifest(&latest)?;
    Ok(latest.items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lanpath_client::rules::{builtins, load_rules, persist_rules, syntax::parse_lines};

    #[test]
    fn repair_preserves_old_rules_and_secret_and_only_groups_new_entries() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = parse_lines("domain old.example -> direct").unwrap();
        persist_rules(root, &old).unwrap();
        ensure_initialized(root).unwrap();
        let mut cfg = load_config(root).unwrap();
        assert!(!cfg.clash_api_secret.is_empty());
        cfg.clash_api_secret = "  ".into();
        assert!(save_config(&cfg).is_err());
        cfg.save().unwrap();
        ensure_initialized(root).unwrap();
        cfg = load_config(root).unwrap();
        assert!(!cfg.clash_api_secret.trim().is_empty());
        cfg.clash_api_secret = "custom-value".into();
        save_config(&cfg).unwrap();
        let store = RuleSetStore::new(root.to_owned());
        let initial = store.load().unwrap();
        assert_eq!(initial.len(), 3);
        let path = store.backing_file_path("lanpath-direct", initial[0].file_format());
        let input=parse_lines("suffix kimi.com -> direct\ndomain ads.example -> block\nkeyword cloud -> proxy\nruleset geosite-cn -> direct\ndomain game.example -> games").unwrap();
        builtins::insert(root, rule_version(), input, true).unwrap();
        merge_updates(&store, &initial).unwrap();
        fs::remove_file(&path).unwrap();
        ensure_initialized(root).unwrap();
        assert_eq!(load_config(root).unwrap().clash_api_secret, "custom-value");
        let rules = load_rules(root).unwrap();
        assert_eq!(rules.len(), 6);
        assert_eq!(rules[2].id, old[0].id);
        assert!(fs::read_to_string(path).unwrap().contains("kimi.com"));
        assert_eq!(
            builtins::texts(root).unwrap(),
            ["suffix kimi.com", "keyword cloud", "domain ads.example"]
        );
    }
}
