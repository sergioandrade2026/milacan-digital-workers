use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub key: String,
    pub name: String,
    pub version: i64,
    pub enabled: bool,
    pub max_members: u32,
    pub max_items: u32,
    pub max_domains: u32,
    pub modules: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanDraft {
    pub key: String,
    pub name: String,
    pub enabled: bool,
    pub max_members: u32,
    pub max_items: u32,
    pub max_domains: u32,
    pub modules: Vec<String>,
}
impl Default for PlanDraft {
    fn default() -> Self {
        Self {
            key: String::new(),
            name: String::new(),
            enabled: true,
            max_members: 1,
            max_items: 100,
            max_domains: 0,
            modules: vec!["portfolio".into()],
        }
    }
}
impl PlanDraft {
    pub fn validate(mut self) -> Result<Self, String> {
        self.key = self.key.trim().into();
        self.name = crate::identity::domain::text(&self.name, 60, "Nome do plano")?;
        if self.key.is_empty()
            || self.key.len() > 30
            || !self
                .key
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || self.max_members == 0
            || self.max_members > 10000
            || self.max_items == 0
            || self.max_items > 1_000_000
            || self.max_domains > 1000
        {
            return Err("Identificador e limites do plano inválidos.".into());
        }
        self.modules.sort();
        self.modules.dedup();
        if self.modules.len() > 50 || self.modules.iter().any(|m| m.is_empty() || m.len() > 50) {
            return Err("Módulos do plano inválidos.".into());
        }
        Ok(self)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Subscription {
    pub plan: Plan,
    pub demo: bool,
    pub updated_at: i64,
}
