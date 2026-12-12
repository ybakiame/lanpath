use super::{load_app_section, persist_app_section};
/// 与桌面端「随机生成」共用，使用不含分隔符的随机 UUID。
pub fn generate_clash_secret() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// 已有 client 节只修复空密钥，返回是否已有配置。
pub fn ensure_clash_secret(root: &std::path::Path) -> lanpath_common::LanpathResult<bool> {
    if let Some(mut client) =
        load_app_section::<serde_json::Map<String, serde_json::Value>>(root, "client")?
    {
        let blank = match client.get("clash_api_secret") {
            None => true,
            Some(serde_json::Value::String(secret)) => secret.trim().is_empty(),
            Some(_) => {
                return Err(lanpath_common::LanpathError::Validation(
                    "Clash API 密钥必须为字符串".into(),
                ));
            }
        };
        if blank {
            client.insert("clash_api_secret".into(), generate_clash_secret().into());
            persist_app_section(root, "client", &client)?;
        }
        return Ok(true);
    }
    Ok(false)
}
