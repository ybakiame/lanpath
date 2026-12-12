//! Android 平台桥接抽象：隔离真实 Kotlin/JNI 与 Linux headless 测试桩。

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use lanpath_common::{LanpathError, LanpathResult};
use serde::Deserialize;

/// Android 已安装应用条目（供应用包名分流选择器展示）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct InstalledApp {
    pub package_name: String,
    pub label: String,
    #[serde(default)]
    pub is_system: bool,
}

/// VPN 服务的真实运行快照（来自 `VpnController.status()` 与 `Libbox.version()`）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VpnStatus {
    pub running: bool,
    pub last_error: Option<String>,
    pub core_version: String,
    pub notification_granted: bool,
}

/// 请求启动 VPN 的即时结果：已直接启动或正在等待系统 VPN 授权弹窗。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartVpnOutcome {
    Started,
    PermissionRequested,
}

/// 通过 Android SAF 选取加密备份文件的异步回调结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedBackupFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// 移动端宿主能力契约：Android 由 `LanpathBridge.kt` 经 JNI 实现，测试可注入 mock。
pub trait MobilePlatform: Send + Sync {
    /// 应用数据根目录（Android 为 `context.filesDir`）。
    fn data_dir(&self) -> PathBuf;

    /// 读取当前 VPN 服务真实状态与 libbox 版本。
    fn vpn_status(&self) -> VpnStatus;
    /// None means the local rule set could not be evaluated.
    fn match_rule_set(&self, _data: &[u8], _binary: bool, _target: &str) -> Option<bool> {
        None
    }

    /// 准备并启动 VPN：未授权时触发一次性系统 VPN 授权对话框，不循环弹窗。
    fn request_vpn_start(
        &self,
        config_json: &str,
        show_selection: bool,
        subscription_name: Option<&str>,
    ) -> LanpathResult<StartVpnOutcome>;

    /// 请求有序关闭 VPN 服务。
    fn stop_vpn(&self) -> LanpathResult<()>;

    /// 更新运行中 VPN 通知栏偏好。
    fn update_vpn_notification(
        &self,
        show_selection: bool,
        subscription_name: Option<&str>,
    ) -> LanpathResult<()>;

    /// 请求 Android 13+ 通知权限（低版本或已授权时静默无操作）。
    fn request_notification_permission(&self) -> LanpathResult<()>;

    /// 导出日志压缩包至公共 `Download/Lanpath/`，返回展示路径。
    fn export_logs(&self) -> LanpathResult<String>;

    /// 导出加密备份 `.zip.age` 至公共 `Download/Lanpath/`，返回展示路径。
    fn export_backup(&self, filename: &str, bytes: &[u8]) -> LanpathResult<String>;

    /// 打开系统文件选择器以选取待恢复的 `.age` 备份文件。
    fn request_pick_backup(&self) -> LanpathResult<()>;

    /// 读取设备已安装应用列表（Android 由 `PackageManager` 提供，非 Android 返回空列表）。
    fn installed_apps(&self) -> LanpathResult<Vec<InstalledApp>> {
        Ok(Vec::new())
    }

    /// 请求读取已安装应用列表权限（适配 MIUI / HyperOS 等国产 ROM 动态权限，或打开系统应用权限页）。
    fn request_installed_apps_permission(&self) -> LanpathResult<()> {
        Ok(())
    }
}

/// 最近一次系统 VPN 授权回调事件（单调序号便于 UI 轮询感知变化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VpnPermissionEvent {
    pub seq: u64,
    pub granted: bool,
}

/// 最近一次文件选择器回调事件。
#[derive(Debug, Clone)]
pub struct BackupPickEvent {
    pub seq: u64,
    pub file: Option<PickedBackupFile>,
    pub error: Option<String>,
}

static PLATFORM: OnceLock<RwLock<Arc<dyn MobilePlatform>>> = OnceLock::new();
static VPN_PERMISSION_EVENT: OnceLock<Mutex<Option<VpnPermissionEvent>>> = OnceLock::new();
static BACKUP_PICK_EVENT: OnceLock<Mutex<Option<BackupPickEvent>>> = OnceLock::new();

struct FallbackPlatform;

impl MobilePlatform for FallbackPlatform {
    fn data_dir(&self) -> PathBuf {
        std::env::var_os("LANPATH_MOBILE_DATA_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("lanpath-mobile"))
    }

    fn vpn_status(&self) -> VpnStatus {
        VpnStatus {
            running: false,
            last_error: None,
            core_version: "unavailable".into(),
            notification_granted: true,
        }
    }

    fn request_vpn_start(
        &self,
        _config_json: &str,
        _show_selection: bool,
        _subscription_name: Option<&str>,
    ) -> LanpathResult<StartVpnOutcome> {
        Err(LanpathError::Client(
            "Android VPN 宿主尚未附着，无法启动 VPN 服务".into(),
        ))
    }

    fn stop_vpn(&self) -> LanpathResult<()> {
        Ok(())
    }

    fn update_vpn_notification(
        &self,
        _show_selection: bool,
        _subscription_name: Option<&str>,
    ) -> LanpathResult<()> {
        Ok(())
    }

    fn request_notification_permission(&self) -> LanpathResult<()> {
        Ok(())
    }

    fn export_logs(&self) -> LanpathResult<String> {
        Err(LanpathError::Client("当前环境不支持导出日志".into()))
    }

    fn export_backup(&self, _filename: &str, _bytes: &[u8]) -> LanpathResult<String> {
        Err(LanpathError::Client("当前环境不支持导出备份".into()))
    }

    fn request_pick_backup(&self) -> LanpathResult<()> {
        Err(LanpathError::Client("当前环境不支持选取备份文件".into()))
    }
}

fn slot() -> &'static RwLock<Arc<dyn MobilePlatform>> {
    PLATFORM.get_or_init(|| RwLock::new(Arc::new(FallbackPlatform)))
}

/// 注册当前进程使用的平台桥接实现（Android 启动时或测试初始化时调用）。
pub fn install_platform(platform: Arc<dyn MobilePlatform>) {
    if let Ok(mut guard) = slot().write() {
        *guard = platform;
    }
}

/// 读取当前已安装的平台桥接实现。
pub fn current_platform() -> Arc<dyn MobilePlatform> {
    slot()
        .read()
        .map(|guard| Arc::clone(&*guard))
        .unwrap_or_else(|_| Arc::new(FallbackPlatform))
}

/// 记录一次系统 VPN 授权弹窗回调结果（由 JNI 或测试调用）。
pub fn record_vpn_permission_result(granted: bool) {
    let lock = VPN_PERMISSION_EVENT.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        let seq = guard.map_or(1, |event| event.seq + 1);
        *guard = Some(VpnPermissionEvent { seq, granted });
    }
}

/// 读取最近一次 VPN 授权回调事件。
pub fn latest_vpn_permission_event() -> Option<VpnPermissionEvent> {
    VPN_PERMISSION_EVENT
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|guard| *guard)
}

/// 记录一次备份文件选择器回调结果（取消时 `file` 与 `error` 均为 `None`）。
pub fn record_backup_pick_result(file: Option<PickedBackupFile>, error: Option<String>) {
    let lock = BACKUP_PICK_EVENT.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        let seq = guard.as_ref().map_or(1, |event| event.seq + 1);
        *guard = Some(BackupPickEvent { seq, file, error });
    }
}

/// 读取最近一次备份文件选择器回调事件。
pub fn latest_backup_pick_event() -> Option<BackupPickEvent> {
    BACKUP_PICK_EVENT
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
}
