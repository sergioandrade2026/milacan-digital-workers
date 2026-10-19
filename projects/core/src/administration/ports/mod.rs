use crate::{
    accounts::domain::{AccountKind, AccountType},
    administration::domain::AccountOverview,
    identity::domain::{Session, User},
};
pub trait Repository {
    fn users(&self, s: &Session, search: &str, page: u32) -> Result<Vec<User>, String>;
    fn accounts(&self, s: &Session, page: u32) -> Result<Vec<AccountOverview>, String>;
    fn user_state(
        &mut self,
        s: &Session,
        id: &str,
        active: bool,
        verified: bool,
    ) -> Result<(), String>;
    fn account_state(&mut self, s: &Session, id: &str, active: bool) -> Result<(), String>;
    fn types(&self) -> Result<Vec<AccountType>, String>;
    fn save_type(
        &mut self,
        s: &Session,
        kind: AccountKind,
        label: &str,
        enabled: bool,
    ) -> Result<(), String>;
}
