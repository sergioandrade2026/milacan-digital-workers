use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::memberships::domain::{Member, MemberRole};
#[server]
pub async fn members() -> Result<Vec<Member>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::memberships::application::list(&db, &s).map_err(ServerFnError::new)
}
#[server]
pub async fn add_member(
    email: String,
    role: MemberRole,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::add(&mut db, &s, &email, role)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn update_member(
    id: String,
    role: MemberRole,
    permissions: Vec<Permission>,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::update(&mut db, &s, &id, role, permissions)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn remove_member(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::remove(&mut db, &s, &id).map_err(ServerFnError::new)
}

#[server]
pub async fn overview() -> Result<numamatsu_core::memberships::domain::TeamOverview, ServerFnError>
{
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::memberships::application::overview(&db, &s).map_err(ServerFnError::new)
}
#[server]
pub async fn invite(
    user: String,
    role: MemberRole,
    permissions: Vec<Permission>,
    csrf: String,
) -> Result<String, ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::invite(&mut db, &s, &user, role, permissions)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn received(
) -> Result<Vec<numamatsu_core::memberships::domain::Invitation>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::memberships::application::received(&db, &s).map_err(ServerFnError::new)
}
#[server]
pub async fn respond(id: String, accept: bool, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::respond(&mut db, &s, &id, accept)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn cancel(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::memberships::application::cancel(&mut db, &s, &id).map_err(ServerFnError::new)
}
