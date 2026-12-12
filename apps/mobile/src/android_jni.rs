//! Android JNI 桥接：注册 NSH Rust 应用入口并与 Kotlin `LanpathBridge` 双向通信。

use std::path::PathBuf;
use std::sync::Arc;

use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::jboolean;
use jni::{JNIEnv, JavaVM};
use lanpath_common::{LanpathError, LanpathResult};

use crate::platform::{
    InstalledApp, MobilePlatform, PickedBackupFile, StartVpnOutcome, VpnStatus, install_platform,
    record_backup_pick_result, record_vpn_permission_result,
};

// 导出 `Java_com_longbridge_nsh_Native_runRust`，供 `NshView.runRustApp("nsh")` 拉起本应用。
nsh_android::main!(crate::root());

struct AndroidBridge {
    vm: JavaVM,
    bridge: GlobalRef,
    data_dir: PathBuf,
}

impl AndroidBridge {
    fn with_env<T>(
        &self,
        action: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> LanpathResult<T>,
    ) -> LanpathResult<T> {
        let mut env = self
            .vm
            .attach_current_thread()
            .map_err(|err| LanpathError::Client(format!("JNI attach 失败: {err}")))?;
        let obj = self.bridge.as_obj();
        action(&mut env, obj)
    }

    fn take_java_exception(env: &mut JNIEnv<'_>) -> Option<String> {
        if !env.exception_check().unwrap_or(false) {
            return None;
        }
        let message = env
            .exception_occurred()
            .ok()
            .and_then(|exc| {
                let _ = env.exception_clear();
                let text = env
                    .call_method(exc, "getMessage", "()Ljava/lang/String;", &[])
                    .ok()?
                    .l()
                    .ok()?;
                if text.is_null() {
                    return None;
                }
                let jstr = JString::from(text);
                env.get_string(&jstr).ok().map(String::from)
            })
            .unwrap_or_else(|| "Android 宿主调用异常".into());
        Some(message)
    }

    fn jstring_to_option(env: &mut JNIEnv<'_>, value: JObject<'_>) -> Option<String> {
        if value.is_null() {
            return None;
        }
        let jstr = JString::from(value);
        env.get_string(&jstr).ok().map(String::from)
    }
}

impl MobilePlatform for AndroidBridge {
    fn data_dir(&self) -> PathBuf {
        self.data_dir.clone()
    }

    fn match_rule_set(&self, data: &[u8], binary: bool, target: &str) -> Option<bool> {
        self.with_env(|env, bridge| {
            let result = env.with_local_frame(4, |env| -> jni::errors::Result<i32> {
                let bytes = env.byte_array_from_slice(data)?;
                let name = env.new_string(target)?;
                env.call_method(
                    bridge,
                    "matchRuleSet",
                    "([BZLjava/lang/String;)I",
                    &[
                        JValue::Object(&bytes),
                        JValue::Bool(binary.into()),
                        JValue::Object(&name),
                    ],
                )?
                .i()
            });
            let _ = Self::take_java_exception(env);
            Ok(match result {
                Ok(1) => Some(true),
                Ok(0) => Some(false),
                _ => None,
            })
        })
        .ok()
        .flatten()
    }

    fn vpn_status(&self) -> VpnStatus {
        self.with_env(|env, bridge| {
            let running = env
                .call_method(bridge, "isVpnRunning", "()Z", &[])
                .ok()
                .and_then(|v| v.z().ok())
                .unwrap_or(false);
            let last_error = env
                .call_method(bridge, "lastVpnError", "()Ljava/lang/String;", &[])
                .ok()
                .and_then(|v| v.l().ok())
                .and_then(|obj| Self::jstring_to_option(env, obj))
                .filter(|s| !s.is_empty());
            let core_version = env
                .call_method(bridge, "coreVersion", "()Ljava/lang/String;", &[])
                .ok()
                .and_then(|v| v.l().ok())
                .and_then(|obj| Self::jstring_to_option(env, obj))
                .unwrap_or_else(|| "unknown".into());
            let notification_granted = env
                .call_method(bridge, "isNotificationGranted", "()Z", &[])
                .ok()
                .and_then(|v| v.z().ok())
                .unwrap_or(true);
            let _ = Self::take_java_exception(env);
            Ok(VpnStatus {
                running,
                last_error,
                core_version,
                notification_granted,
            })
        })
        .unwrap_or_default()
    }

    fn request_vpn_start(
        &self,
        config_json: &str,
        show_selection: bool,
        subscription_name: Option<&str>,
    ) -> LanpathResult<StartVpnOutcome> {
        self.with_env(|env, bridge| {
            let j_config = env
                .new_string(config_json)
                .map_err(|err| LanpathError::Client(format!("JNI 字符串分配失败: {err}")))?;
            let j_sub = env
                .new_string(subscription_name.unwrap_or(""))
                .map_err(|err| LanpathError::Client(format!("JNI 字符串分配失败: {err}")))?;
            let result = env.call_method(
                bridge,
                "requestVpnStart",
                "(Ljava/lang/String;ZLjava/lang/String;)I",
                &[
                    JValue::Object(&j_config),
                    JValue::Bool(u8::from(show_selection)),
                    JValue::Object(&j_sub),
                ],
            );
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            let code = result
                .and_then(|v| v.i())
                .map_err(|err| LanpathError::Client(format!("调用 VPN 启动失败: {err}")))?;
            match code {
                0 => Ok(StartVpnOutcome::Started),
                1 => Ok(StartVpnOutcome::PermissionRequested),
                _ => Err(LanpathError::Client("启动 VPN 失败".into())),
            }
        })
    }

    fn stop_vpn(&self) -> LanpathResult<()> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "stopVpn", "()V", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            result
                .map(|_| ())
                .map_err(|err| LanpathError::Client(format!("停止 VPN 失败: {err}")))
        })
    }

    fn update_vpn_notification(
        &self,
        show_selection: bool,
        subscription_name: Option<&str>,
    ) -> LanpathResult<()> {
        self.with_env(|env, bridge| {
            let j_sub = env
                .new_string(subscription_name.unwrap_or(""))
                .map_err(|err| LanpathError::Client(format!("JNI 字符串分配失败: {err}")))?;
            let result = env.call_method(
                bridge,
                "updateNotification",
                "(ZLjava/lang/String;)V",
                &[
                    JValue::Bool(u8::from(show_selection)),
                    JValue::Object(&j_sub),
                ],
            );
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            result
                .map(|_| ())
                .map_err(|err| LanpathError::Client(format!("更新 VPN 通知失败: {err}")))
        })
    }

    fn request_notification_permission(&self) -> LanpathResult<()> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "requestNotificationPermission", "()V", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            result
                .map(|_| ())
                .map_err(|err| LanpathError::Client(format!("请求通知权限失败: {err}")))
        })
    }

    fn export_logs(&self) -> LanpathResult<String> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "exportLogs", "()Ljava/lang/String;", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            let obj = result
                .and_then(|v| v.l())
                .map_err(|err| LanpathError::Client(format!("导出日志失败: {err}")))?;
            Self::jstring_to_option(env, obj)
                .ok_or_else(|| LanpathError::Client("导出日志未返回路径".into()))
        })
    }

    fn export_backup(&self, filename: &str, bytes: &[u8]) -> LanpathResult<String> {
        self.with_env(|env, bridge| {
            let j_name = env
                .new_string(filename)
                .map_err(|err| LanpathError::Client(format!("JNI 字符串分配失败: {err}")))?;
            let j_bytes = env
                .byte_array_from_slice(bytes)
                .map_err(|err| LanpathError::Client(format!("JNI 字节数组分配失败: {err}")))?;
            let result = env.call_method(
                bridge,
                "exportBackup",
                "(Ljava/lang/String;[B)Ljava/lang/String;",
                &[JValue::Object(&j_name), JValue::Object(&j_bytes)],
            );
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            let obj = result
                .and_then(|v| v.l())
                .map_err(|err| LanpathError::Client(format!("导出备份失败: {err}")))?;
            Self::jstring_to_option(env, obj)
                .ok_or_else(|| LanpathError::Client("导出备份未返回路径".into()))
        })
    }

    fn request_pick_backup(&self) -> LanpathResult<()> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "requestPickBackup", "()V", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            result
                .map(|_| ())
                .map_err(|err| LanpathError::Client(format!("打开文件选择器失败: {err}")))
        })
    }

    fn installed_apps(&self) -> LanpathResult<Vec<InstalledApp>> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "listInstalledApps", "()Ljava/lang/String;", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            let obj = result
                .and_then(|v| v.l())
                .map_err(|err| LanpathError::Client(format!("读取已安装应用列表失败: {err}")))?;
            let raw = Self::jstring_to_option(env, obj).unwrap_or_else(|| "[]".to_owned());
            serde_json::from_str::<Vec<InstalledApp>>(&raw)
                .map_err(|err| LanpathError::Client(format!("解析应用列表失败: {err}")))
        })
    }

    fn request_installed_apps_permission(&self) -> LanpathResult<()> {
        self.with_env(|env, bridge| {
            let result = env.call_method(bridge, "requestInstalledAppsPermission", "()V", &[]);
            if let Some(exc) = Self::take_java_exception(env) {
                return Err(LanpathError::Client(exc));
            }
            result
                .map(|_| ())
                .map_err(|err| LanpathError::Client(format!("请求应用列表权限失败: {err}")))
        })
    }
}

/// 由 `MainActivity.onCreate` 在 `NshView.runRustApp("nsh")` 之前调用。
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ybakiame_lanpath_LanpathBridge_nativeAttach(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    bridge: JObject<'_>,
    data_dir: JString<'_>,
) {
    let Ok(vm) = env.get_java_vm() else {
        return;
    };
    let Ok(global_bridge) = env.new_global_ref(bridge) else {
        return;
    };
    let Ok(dir) = env.get_string(&data_dir) else {
        return;
    };
    install_platform(Arc::new(AndroidBridge {
        vm,
        bridge: global_bridge,
        data_dir: PathBuf::from(String::from(dir)),
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ybakiame_lanpath_LanpathBridge_nativeOnVpnPermissionResult(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    granted: jboolean,
) {
    record_vpn_permission_result(granted != 0);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ybakiame_lanpath_LanpathBridge_nativeOnBackupPicked(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    name: JString<'_>,
    bytes: JByteArray<'_>,
    error: JString<'_>,
) {
    if !error.is_null() {
        let message = env
            .get_string(&error)
            .map(String::from)
            .unwrap_or_else(|_| "读取备份文件失败".into());
        record_backup_pick_result(None, Some(message));
        return;
    }
    if bytes.is_null() {
        record_backup_pick_result(None, None);
        return;
    }
    let file_name = if name.is_null() {
        "backup.zip.age".into()
    } else {
        env.get_string(&name)
            .map(String::from)
            .unwrap_or_else(|_| "backup.zip.age".into())
    };
    match env.convert_byte_array(&bytes) {
        Ok(data) => record_backup_pick_result(
            Some(PickedBackupFile {
                name: file_name,
                bytes: data,
            }),
            None,
        ),
        Err(err) => record_backup_pick_result(None, Some(format!("读取备份字节失败: {err}"))),
    }
}
