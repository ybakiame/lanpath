use super::*;
pub(crate) use lanpath_client::rules::builtins::*;
use lanpath_client::rulesets::RuleSetManifest;
fn selected_version(root: &Path) -> LanpathResult<u64> {
    let current = lanpath_client::settings::load_core_settings(root)?.and_then(|s| s.current);
    Ok(current.map_or(2, |v| format_version(&v.version)))
}

pub(crate) fn initialize(root: &Path) -> LanpathResult<(Vec<LocalRule>, RuleSetManifest)> {
    lanpath_client::rules::builtins::initialize(root, selected_version(root)?)
}
impl Rules {
    pub(crate) fn builtin_lists(&self) -> LanpathResult<[String; 3]> {
        let _guard = self.root.business_guard();
        texts(self.root.path())
    }
    pub(crate) fn save_builtins(
        &self,
        original: &[String; 3],
        draft: [String; 3],
    ) -> LanpathResult<Vec<LocalRule>> {
        let _guard = self.root.business_guard();
        self.root.ensure_writable()?;
        let root = self.root.path();
        save(root, selected_version(root)?, original, draft)
    }
    pub(crate) fn insert_rules(
        &self,
        incoming: Vec<LocalRule>,
        first: bool,
    ) -> LanpathResult<(Vec<LocalRule>, bool)> {
        let _guard = self.root.business_guard();
        self.root.ensure_writable()?;
        let root = self.root.path();
        insert(root, selected_version(root)?, incoming, first)
    }
}
