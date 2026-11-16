//! Private bank integration. Public checkout uses begin/status; only Test uses confirm.
use dioxus::prelude::*;
use numamatsu_finance::inter::{Charge, Configuration, ConnectionStatus, CreateInput};
#[cfg(feature = "server")]
fn access(csrf: Option<&str>) -> Result<String, ServerFnError> {
    let (db, s) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    let account = numamatsu_core::module_access::application::require(&db, &s, "finance")
        .map_err(ServerFnError::new)?;
    numamatsu_core::company::require(&db, &account).map_err(ServerFnError::new)?;
    if s.role != Some(numamatsu_core::memberships::domain::MemberRole::Owner) {
        return Err(ServerFnError::new(
            "Somente o proprietário pode acessar a integração bancária.",
        ));
    }
    Ok(account)
}
#[server]
pub async fn inter_status() -> Result<ConnectionStatus, ServerFnError> {
    numamatsu_finance::inter::service::status(&access(None)?).map_err(ServerFnError::new)
}
#[server]
pub async fn inter_save_configuration(
    configuration: Configuration,
    csrf: String,
    password: String,
    otp: String,
) -> Result<ConnectionStatus, ServerFnError> {
    let (_, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    let account = access(Some(&csrf))?;
    super::admin::save(account, configuration, csrf, password, otp).await
}
#[server]
pub async fn inter_check_connection(csrf: String) -> Result<bool, ServerFnError> {
    numamatsu_finance::inter::service::check_connection(&access(Some(&csrf))?)
        .await
        .map_err(ServerFnError::new)?;
    Ok(true)
}
#[server]
pub async fn inter_create_charge(
    input: CreateInput,
    csrf: String,
) -> Result<Charge, ServerFnError> {
    let account = access(Some(&csrf))?;
    let item = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .and_then(|r| r.item(&account, &input.item_id))
        .map_err(ServerFnError::new)?;
    if !item.active {
        return Err(ServerFnError::new("Produto indisponível."));
    }
    let price = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.price(&account, &item.id))
        .map_err(ServerFnError::new)?
        .ok_or_else(|| ServerFnError::new("Preço não configurado."))?;
    numamatsu_finance::inter::service::create(
        &account,
        input,
        &item.name,
        price.total(),
        &item.kind,
        price.cents - price.total(),
    )
    .await
    .map_err(ServerFnError::new)
}
#[server]
pub async fn inter_refresh_charge(id: String, csrf: String) -> Result<Charge, ServerFnError> {
    numamatsu_finance::inter::service::refresh(&access(Some(&csrf))?, &id)
        .await
        .map_err(ServerFnError::new)
}
