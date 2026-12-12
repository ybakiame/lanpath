use super::*;
use nsh_core::storage::StorageBackend;

#[test]
fn fresh_preferences_use_product_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let storage = AppStorage::open(dir.path()).unwrap();
    let entries = storage.load().unwrap();
    assert_eq!(entries.get("style").map(String::as_str), Some("lanpath"));
    assert_eq!(entries.get("theme").map(String::as_str), Some("auto"));
    assert_eq!(entries.get("language").map(String::as_str), Some("system"));
    assert_eq!(
        entries.get("appearance").map(String::as_str),
        Some("system")
    );
}

#[test]
fn writes_preserve_client_settings_and_do_not_create_json_or_default_directory() {
    let dir = tempfile::tempdir().unwrap();
    let storage = AppStorage::open(dir.path()).unwrap();
    let before: serde_json::Value = settings::load_app_section(dir.path(), "client")
        .unwrap()
        .unwrap();
    storage
        .write(StorageChange::Set("appearance".into(), "dark".into()))
        .unwrap();
    storage
        .write(StorageChange::Set(
            "window-placement".into(),
            "native-state".into(),
        ))
        .unwrap();
    storage.flush().unwrap();
    let ui: UiDocument = settings::load_app_section(dir.path(), "ui")
        .unwrap()
        .unwrap();
    assert_eq!(ui.appearance, "dark");
    assert_eq!(
        ui.runtime.get("window-placement").map(String::as_str),
        Some("native-state")
    );
    let after: serde_json::Value = settings::load_app_section(dir.path(), "client")
        .unwrap()
        .unwrap();
    assert_eq!(before, after);
    assert!(!dir.path().join("storage.json").exists());
    assert!(!dir.path().join("default").exists());
}

#[test]
fn normal_drop_drains_accepted_writes() {
    let dir = tempfile::tempdir().unwrap();
    {
        let storage = AppStorage::open(dir.path()).unwrap();
        storage
            .write(StorageChange::Set("language".into(), "zh-CN".into()))
            .unwrap();
    }
    let ui: UiDocument = settings::load_app_section(dir.path(), "ui")
        .unwrap()
        .unwrap();
    assert_eq!(ui.language, "zh-CN");
}

#[test]
fn changing_style_preserves_existing_palette_and_extra_preferences() {
    let dir = tempfile::tempdir().unwrap();
    drop(AppStorage::open(dir.path()).unwrap());
    settings::persist_app_section(
        dir.path(),
        "ui",
        &serde_json::json!({"theme":"teal","extra":17}),
    )
    .unwrap();
    let storage = AppStorage::open(dir.path()).unwrap();
    assert_eq!(storage.load().unwrap()["style"], "lanpath");
    storage
        .write(StorageChange::Set("style".into(), "minimal".into()))
        .unwrap();
    storage.flush().unwrap();
    let saved: serde_json::Value = settings::load_app_section(dir.path(), "ui")
        .unwrap()
        .unwrap();
    assert_eq!(saved["theme"], "teal");
    assert_eq!(saved["style"], "minimal");
    assert_eq!(saved["extra"], 17);
}
