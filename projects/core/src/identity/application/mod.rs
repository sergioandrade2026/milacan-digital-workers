use crate::identity::domain::{Registration, Session};
use crate::identity::ports::Repository;
pub use crate::runtime::clock::now;
pub fn register(
    repository: &mut impl Repository,
    input: Registration,
) -> Result<Option<(String, String)>, String> {
    repository.register(input.validate()?)
}
pub fn provision_admin(
    repository: &mut impl Repository,
    email: &str,
    password: &str,
    reset: bool,
) -> Result<(), String> {
    repository.provision_admin(email, password, reset)
}
pub fn login(
    repository: &mut impl Repository,
    email: &str,
    password: &str,
) -> Result<String, String> {
    repository.login(email, password)
}
pub fn session(repository: &impl Repository, token: &str) -> Result<Session, String> {
    repository.session(token)
}
pub fn logout(repository: &mut impl Repository, token: &str) -> Result<(), String> {
    repository.logout(token)
}
pub fn switch_account(
    repository: &mut impl Repository,
    token: &str,
    account: &str,
) -> Result<(), String> {
    repository.switch_account(token, account)
}
pub fn confirm(repository: &mut impl Repository, token: &str) -> Result<(), String> {
    repository.confirm(token)
}
pub fn reset(repository: &mut impl Repository, token: &str, password: &str) -> Result<(), String> {
    repository.reset(token, password)
}
pub fn recovery(
    repository: &mut impl Repository,
    email: &str,
) -> Result<Option<(String, String)>, String> {
    repository.recovery(email)
}
