use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ProfileWrite,
    PlansManage,
    ModulesManage,
    TeamManage,
    PortfolioUse,
    WmsUse,
    FinanceUse,
}
impl Permission {
    pub const ALL: [Self; 7] = [
        Self::ProfileWrite,
        Self::PlansManage,
        Self::ModulesManage,
        Self::TeamManage,
        Self::PortfolioUse,
        Self::WmsUse,
        Self::FinanceUse,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::ProfileWrite => "profile.write",
            Self::PlansManage => "plans.manage",
            Self::ModulesManage => "modules.manage",
            Self::TeamManage => "team.manage",
            Self::PortfolioUse => "portfolio.use",
            Self::WmsUse => "wms.use",
            Self::FinanceUse => "finance.use",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ProfileWrite => "Editar perfil",
            Self::PlansManage => "Gerenciar plano",
            Self::ModulesManage => "Ativar módulos",
            Self::TeamManage => "Gerenciar equipe",
            Self::PortfolioUse => "Usar Portfólio",
            Self::WmsUse => "Usar Gestão de estoques",
            Self::FinanceUse => "Usar Financeiro",
        }
    }
}
