//! Overview preview reads persisted source unless an associated script or customized sing-box slices require composition.
use super::*;

#[derive(Clone, PartialEq)]
pub(crate) struct SelectedPreview {
    pub nodes: Option<usize>,
    pub rules: Option<usize>,
    pub content: String,
    pub language: String,
    pub generated: bool,
    pub warnings: Vec<String>,
}

impl ConfigComposer {
    pub(crate) async fn selected_preview(&self) -> LanpathResult<SelectedPreview> {
        let _activity = self.root.activity().read().await;
        let (config, selected, source, slices_customized) = {
            let _guard = self.root.business_guard();
            let config = load_request_config(self.root.path())?;
            let selected = self
                .store()
                .load()?
                .into_iter()
                .find(|s| Some(s.id) == config.active_subscription_id && s.enabled)
                .ok_or_else(|| LanpathError::Validation("请先选择一个启用的订阅".into()))?;
            let source = self.store().load_source(selected.id)?;
            let bundle =
                SingboxOverwriteStore::new(self.root.path().to_path_buf()).load_bundle_resilient();
            let customized = bundle.is_customized();
            (config, selected, source, customized)
        };
        if selected.profile_id.is_none() && !slices_customized {
            let source = source.ok_or_else(|| {
                LanpathError::Validation("所选订阅尚无已保存原文，请先刷新订阅".into())
            })?;
            let (language, rules) = match source.format {
                lanpath_client::SubFormat::ClashYaml => (
                    "yaml",
                    serde_yaml::from_str::<serde_yaml::Value>(&source.content)
                        .ok()
                        .map(|v| v["rules"].as_sequence().map_or(0, Vec::len)),
                ),
                lanpath_client::SubFormat::SingBoxJson => (
                    "json",
                    serde_json::from_str::<Value>(&source.content)
                        .ok()
                        .map(|v| route_count(&v)),
                ),
                lanpath_client::SubFormat::ShareLinks => ("text", None),
            };
            let nodes = if selected.node_count > 0 {
                Some(selected.node_count as usize)
            } else {
                lanpath_client::parse_subscription_body(&source.content, None)
                    .ok()
                    .map(|body| body.singbox_nodes.len())
            };
            return Ok(SelectedPreview {
                nodes,
                rules,
                content: source.content,
                language: language.into(),
                generated: false,
                warnings: Vec::new(),
            });
        }
        self.root.ensure_writable()?;
        let preview = self.compose_with_config(&config).await?;
        let mut displayed: Value = serde_json::from_str(preview.content())?;
        if let Some(secret) = displayed.pointer_mut("/experimental/clash_api/secret") {
            *secret = Value::String("••••••••".into());
        }
        Ok(SelectedPreview {
            nodes: Some(preview.node_count()),
            rules: Some(route_count(&displayed)),
            content: serde_json::to_string_pretty(&displayed)?,
            language: "json".into(),
            generated: true,
            warnings: preview.warnings().to_vec(),
        })
    }
}

fn route_count(config: &Value) -> usize {
    config
        .pointer("/route/rules")
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}
