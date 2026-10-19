use dioxus::prelude::*;
use numamatsu_core::module_access::domain::ModuleAccess;
#[server]
pub async fn list() -> Result<Vec<ModuleAccess>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::module_access::application::list(&db, &s).map_err(ServerFnError::new)
}
#[server]
pub async fn toggle(key: String, enabled: bool, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::module_access::application::toggle(&mut db, &s, &key, enabled)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn global_toggle(key: String, enabled: bool, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::module_access::application::global_toggle(&mut db, &s, &key, enabled)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn remove(key: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::module_registry::remove(&mut db, &s, &key).map_err(ServerFnError::new)
}
