use numamatsu_contracts::access::Permission;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    Owner,
    Manager,
    Editor,
    Viewer,
}
impl MemberRole {
    pub fn key(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Manager => "manager",
            Self::Editor => "editor",
            Self::Viewer => "viewer",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Proprietário",
            Self::Manager => "Gestor",
            Self::Editor => "Editor",
            Self::Viewer => "Consulta",
        }
    }
    pub fn permits(self, p: Permission) -> bool {
        match self {
            Self::Owner => true,
            Self::Manager => p != Permission::TeamManage,
            Self::Editor => matches!(p, Permission::PortfolioUse | Permission::WmsUse),
            Self::Viewer => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: MemberRole,
    pub permissions: Vec<Permission>,
}
