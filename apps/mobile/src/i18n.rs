//! 编译期嵌入中英文翻译表，与 NSH 运行时 `t!()` 无缝衔接。

use std::collections::HashMap;

use lanpath_common::{LanpathError, LanpathResult};
use nsh_core::i18n::Translations;

const ZH_CN: &str = include_str!("../locales/zh-CN.yml");
const EN: &str = include_str!("../locales/en.yml");

pub fn translations() -> LanpathResult<Translations> {
    let mut map: HashMap<String, HashMap<String, String>> = HashMap::new();
    map.insert("zh-CN".to_owned(), parse_catalog(ZH_CN)?);
    map.insert("en".to_owned(), parse_catalog(EN)?);
    Ok(Translations::from_map(map))
}

fn parse_catalog(yaml: &str) -> LanpathResult<HashMap<String, String>> {
    let value: serde_yaml::Value = serde_yaml::from_str(yaml)
        .map_err(|err| LanpathError::Config(format!("解析移动端翻译文件失败: {err}")))?;
    let mut catalog = HashMap::new();
    flatten("", &value, &mut catalog);
    Ok(catalog)
}

fn flatten(prefix: &str, value: &serde_yaml::Value, out: &mut HashMap<String, String>) {
    match value {
        serde_yaml::Value::Mapping(map) => {
            for (k, v) in map {
                let Some(key) = k.as_str() else { continue };
                let next = if prefix.is_empty() {
                    key.to_owned()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(&next, v, out);
            }
        }
        serde_yaml::Value::String(text) => {
            out.insert(prefix.to_owned(), text.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_locales_have_matching_keys() {
        let zh = parse_catalog(ZH_CN).unwrap();
        let en = parse_catalog(EN).unwrap();
        let mut zh_keys: Vec<_> = zh.keys().cloned().collect();
        let mut en_keys: Vec<_> = en.keys().cloned().collect();
        zh_keys.sort();
        en_keys.sort();
        assert_eq!(zh_keys, en_keys);
        assert!(translations().is_ok());
    }
}
