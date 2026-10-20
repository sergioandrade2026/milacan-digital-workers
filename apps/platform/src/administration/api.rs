use dioxus::prelude::*;
use numamatsu_core::{
    accounts::domain::{AccountKind, AccountType},
    administration::domain::AccountOverview,
    identity::domain::User,
};
#[server]
pub async fn users(search: String, page: u32) -> Result<Vec<User>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::administration::application::users(&db, &s, &search, page)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn accounts(page: u32) -> Result<Vec<AccountOverview>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::administration::application::accounts(&db, &s, page).map_err(ServerFnError::new)
}
#[server]
pub async fn user_state(
    id: String,
    active: bool,
    verified: bool,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::administration::application::user_state(&mut db, &s, &id, active, verified)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn account_state(id: String, active: bool, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::administration::application::account_state(&mut db, &s, &id, active)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn assign_plan(id: String, key: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::subscriptions::admin_assign(&mut db, &s, &id, &key).map_err(ServerFnError::new)
}
#[server]
pub async fn types() -> Result<Vec<AccountType>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    numamatsu_core::administration::application::types(&db).map_err(ServerFnError::new)
}
#[server]
pub async fn save_type(
    kind: AccountKind,
    label: String,
    enabled: bool,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::administration::application::save_type(&mut db, &s, kind, &label, enabled)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn client(
    id: String,
) -> Result<(numamatsu_core::accounts::domain::Profile, User), ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::administration::infrastructure::use_cases::client(&db, &s, &id)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn save_client(
    id: String,
    profile: numamatsu_core::accounts::domain::Profile,
    name: String,
    email: String,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::administration::infrastructure::use_cases::save_client(
        &mut db, &s, &id, profile, &name, &email,
    )
    .map_err(ServerFnError::new)
}

#[server]
pub async fn save_account_settings(
    id: String,
    plan: String,
    active: bool,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::administration::infrastructure::use_cases::save_account_settings(
        &mut db, &s, &id, &plan, active,
    )
    .map_err(ServerFnError::new)
}
