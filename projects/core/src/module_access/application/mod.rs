use crate::module_access::ports::Repository;
use crate::{identity::domain::Session, module_access::domain::ModuleAccess};
pub fn list(repository: &impl Repository, s: &Session) -> Result<Vec<ModuleAccess>, String> {
    repository.list(s)
}
pub fn toggle(
    repository: &mut impl Repository,
    s: &Session,
    key: &str,
    enabled: bool,
) -> Result<(), String> {
    repository.toggle(s, key, enabled)
}
pub fn global_toggle(
    repository: &mut impl Repository,
    s: &Session,
    key: &str,
    enabled: bool,
) -> Result<(), String> {
    crate::authorization::application::admin(s)?;
    repository.global_toggle(s, key, enabled)
}
pub fn require(repository: &impl Repository, s: &Session, key: &str) -> Result<String, String> {
    repository.require(s, key)
}
