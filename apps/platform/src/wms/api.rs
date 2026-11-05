use dioxus::prelude::*;
use numamatsu_wms::domain::{Alert, Draft, Overview};
#[cfg(feature = "server")]
fn access(csrf: Option<&str>) -> Result<(String, String), ServerFnError> {
    let (db, s) = match csrf {
        Some(token) => crate::transport::security::write(token)?,
        None => crate::transport::security::read()?,
    };
    let account = numamatsu_core::module_access::application::require(&db, &s, "wms")
        .map_err(ServerFnError::new)?;
    super::catalog::sync(&account).map_err(ServerFnError::new)?;
    Ok((account, s.user.id))
}
#[server]
pub async fn overview(search: String) -> Result<Overview, ServerFnError> {
    let (account, user) = access(None)?;
    if search.len() > 200 {
        return Err(ServerFnError::new(
            "A pesquisa deve ter até 200 caracteres.",
        ));
    }
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|r| r.overview(&account, &user, &search))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn edit(id: String) -> Result<Draft, ServerFnError> {
    let (a, _) = access(None)?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|r| r.edit(&a, &id))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn save(draft: Draft, csrf: String) -> Result<String, ServerFnError> {
    let (a, u) = access(Some(&csrf))?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|mut r| r.save(&a, &u, draft))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn adjust(
    id: String,
    amount: String,
    withdraw: bool,
    reason: String,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (a, u) = access(Some(&csrf))?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|mut r| r.adjust(&a, &u, &id, &amount, withdraw, &reason))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn remove(_id: String, csrf: String) -> Result<(), ServerFnError> {
    access(Some(&csrf))?;
    Err(ServerFnError::new(
        "Exclua o produto no catálogo. O histórico de estoque será preservado.",
    ))
}
#[server]
pub async fn automation(id: String, enabled: bool, csrf: String) -> Result<(), ServerFnError> {
    let (a, _) = access(Some(&csrf))?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|mut r| r.automation(&a, &id, enabled))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn request_purchase(id: String, csrf: String) -> Result<String, ServerFnError> {
    let (a, _) = access(Some(&csrf))?;
    let job = numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|mut r| r.claim(&a, &id, false))
        .map_err(ServerFnError::new)?;
    super::worker::dispatch(job)
        .await
        .map_err(ServerFnError::new)
}
#[server]
pub async fn alerts() -> Result<Vec<Alert>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    if !s
        .permissions
        .contains(&numamatsu_contracts::access::Permission::WmsUse)
    {
        return Ok(Vec::new());
    }
    let Ok(a) = numamatsu_core::module_access::application::require(&db, &s, "wms") else {
        return Ok(Vec::new());
    };
    super::catalog::sync(&a).map_err(ServerFnError::new)?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|r| r.alerts(&a, &s.user.id))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn read_alert(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (a, u) = access(Some(&csrf))?;
    numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|r| r.read_alert(&a, &u, &id))
        .map_err(ServerFnError::new)
}
