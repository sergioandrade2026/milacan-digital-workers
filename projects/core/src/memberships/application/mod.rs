use crate::memberships::ports::Repository;
use crate::{
    identity::domain::Session,
    memberships::domain::{Member, MemberRole},
};
use numamatsu_contracts::access::Permission;
pub fn list(repository: &impl Repository, s: &Session) -> Result<Vec<Member>, String> {
    repository.list(s)
}
pub fn add(
    repository: &mut impl Repository,
    s: &Session,
    address: &str,
    role: MemberRole,
) -> Result<(), String> {
    repository.add(s, address, role)
}
pub fn update(
    repository: &mut impl Repository,
    s: &Session,
    user: &str,
    role: MemberRole,
    permissions: Vec<Permission>,
) -> Result<(), String> {
    repository.update(s, user, role, permissions)
}
pub fn remove(repository: &mut impl Repository, s: &Session, user: &str) -> Result<(), String> {
    repository.remove(s, user)
}
