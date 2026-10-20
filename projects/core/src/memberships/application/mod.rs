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

pub fn invite(
    repository: &mut impl Repository,
    s: &Session,
    user: &str,
    role: MemberRole,
    permissions: Vec<Permission>,
) -> Result<String, String> {
    repository.invite(s, user, role, permissions)
}

pub fn received(
    repository: &impl Repository,
    s: &Session,
) -> Result<Vec<crate::memberships::domain::Invitation>, String> {
    repository.received(s)
}

pub fn overview(
    repository: &impl Repository,
    s: &Session,
) -> Result<crate::memberships::domain::TeamOverview, String> {
    repository.overview(s)
}

pub fn respond(
    repository: &mut impl Repository,
    s: &Session,
    id: &str,
    accept: bool,
) -> Result<(), String> {
    repository.respond(s, id, accept)
}

pub fn cancel(repository: &mut impl Repository, s: &Session, id: &str) -> Result<(), String> {
    repository.cancel(s, id)
}
