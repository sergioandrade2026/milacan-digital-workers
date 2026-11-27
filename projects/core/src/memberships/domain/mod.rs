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
        if p == Permission::PlansManage {
            return false;
        }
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    pub id: String,
    pub account_id: String,
    pub company: String,
    pub inviter: String,
    pub recipient_id: String,
    pub recipient: String,
    pub role: MemberRole,
    pub permissions: Vec<Permission>,
    pub expires_at: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamOverview {
    pub members: Vec<Member>,
    pub invitations: Vec<Invitation>,
    pub max_members: u32,
}
