use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "subscription_templates")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub name: String,
    pub format: String,
    pub base_config: Option<String>,
    pub filter_rules: Option<Json>,
    pub custom_headers: Option<Json>,
    pub is_builtin: bool,
    pub is_enabled: bool,
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
}

impl Model {
    /// Built-in sing-box content ships with the Hub. The database retains
    /// metadata and the user-selected enabled state.
    pub fn effective_base_config(&self) -> Option<&str> {
        if self.is_builtin && self.format == "sing-box" {
            return Some(include_str!("../templates/singbox_builtin.json"));
        }
        self.base_config.as_deref()
    }
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
