use dioxus::prelude::*;
use numamatsu_core::plans::domain::{Plan, PlanDraft, Subscription};
#[server]
pub async fn plans() -> Result<Vec<Plan>, ServerFnError> {
    let (db, _) = crate::transport::security::read()?;
    numamatsu_core::plans::application::list(&db).map_err(ServerFnError::new)
}
#[server]
pub async fn subscription() -> Result<Subscription, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::subscriptions::get(
        &db,
        s.account_id
            .as_deref()
            .ok_or_else(|| ServerFnError::new("Selecione uma conta."))?,
    )
    .map_err(ServerFnError::new)
}
#[server]
pub async fn demo() -> Result<bool, ServerFnError> {
    crate::transport::security::read()?;
    Ok(numamatsu_core::billing::demo_enabled())
}
#[server]
pub async fn select_plan(key: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::subscriptions::select(&mut db, &s, &key).map_err(ServerFnError::new)
}
#[server]
pub async fn save_plan(plan: PlanDraft, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::plans::application::save(&mut db, &s, plan).map_err(ServerFnError::new)
}
