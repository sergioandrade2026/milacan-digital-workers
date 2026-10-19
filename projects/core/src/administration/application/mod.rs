use crate::administration::ports::Repository;
use crate::{
    accounts::domain::{AccountKind, AccountType},
    administration::domain::AccountOverview,
    identity::domain::{Session, User},
};
pub fn users(
    repository: &impl Repository,
    s: &Session,
    search: &str,
    page: u32,
) -> Result<Vec<User>, String> {
    crate::authorization::application::admin(s)?;
    repository.users(s, search, page)
}
pub fn accounts(
    repository: &impl Repository,
    s: &Session,
    page: u32,
) -> Result<Vec<AccountOverview>, String> {
    crate::authorization::application::admin(s)?;
    repository.accounts(s, page)
}
pub fn user_state(
    repository: &mut impl Repository,
    s: &Session,
    id: &str,
    active: bool,
    verified: bool,
) -> Result<(), String> {
    crate::authorization::application::admin(s)?;
    repository.user_state(s, id, active, verified)
}
pub fn account_state(
    repository: &mut impl Repository,
    s: &Session,
    id: &str,
    active: bool,
) -> Result<(), String> {
    crate::authorization::application::admin(s)?;
    repository.account_state(s, id, active)
}
pub fn types(repository: &impl Repository) -> Result<Vec<AccountType>, String> {
    repository.types()
}
pub fn save_type(
    repository: &mut impl Repository,
    s: &Session,
    kind: AccountKind,
    label: &str,
    enabled: bool,
) -> Result<(), String> {
    crate::authorization::application::admin(s)?;
    repository.save_type(s, kind, label, enabled)
}
