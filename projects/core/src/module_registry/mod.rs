use crate::runtime::database::{error, Database};
use numamatsu_contracts::modules::ModuleManifest;
use numamatsu_storage::params;
pub fn register(db: &mut Database, modules: &[ModuleManifest]) -> Result<(), String> {
    let tx = db.connection.transaction().map_err(error)?;
    for m in modules {
        tx.execute("INSERT INTO core_modules(key,name,description,version,implemented) VALUES($1,$2,$3,$4,$5) ON CONFLICT(key) DO UPDATE SET name=excluded.name,description=excluded.description,version=excluded.version,implemented=excluded.implemented",params![m.key,m.name,m.description,m.version,m.available]).map_err(error)?;
    }
    tx.commit().map_err(error)
}
pub fn report_items(db: &mut Database, account: &str, count: i64) -> Result<(), String> {
    if count < 0 {
        return Err("Contagem inválida.".into());
    }
    db.connection
        .execute(
            "UPDATE core_usage SET items=$1 WHERE account_id=$2",
            params![count, account],
        )
        .map_err(error)?;
    Ok(())
}
pub fn catalog_mutation<T>(
    db: &mut Database,
    session: &crate::identity::domain::Session,
    operation: impl FnOnce(&str, u32, &numamatsu_storage::Transaction<'_>) -> Result<(T, i64), String>,
) -> Result<T, String> {
    let account = crate::authorization::application::account(
        session,
        numamatsu_contracts::access::Permission::PortfolioUse,
    )?;
    let tx = db
        .connection
        .try_transaction_scope(&format!("portfolio:{account}"))
        .map_err(|e| match e {
            numamatsu_storage::Error::Busy => e.to_string(),
            e => error(e),
        })?;
    if !crate::module_access::infrastructure::list(&tx, Some(account))?
        .iter()
        .any(|m| m.manifest.key == "portfolio" && m.usable())
    {
        return Err("Módulo indisponível.".into());
    }
    // Keep the access rows stable until commit without the global core lock.
    use numamatsu_storage::OptionalExtension;
    let active = tx.query_row("SELECT u.id FROM core_users u JOIN core_members m ON m.user_id=u.id JOIN core_accounts a ON a.id=m.account_id WHERE u.id=$1 AND a.id=$2 AND u.active=1 AND u.verified=1 AND a.active=1 FOR SHARE OF u,m,a", params![session.user.id,account], |r|r.get::<_,String>(0)).optional().map_err(error)?.is_some();
    let module = tx.query_row("SELECT am.account_id FROM core_account_modules am JOIN core_modules cm ON cm.key=am.module_key WHERE am.account_id=$1 AND am.module_key='portfolio' AND am.enabled=1 AND cm.globally_enabled=1 AND cm.retired=0 AND cm.implemented=1 FOR SHARE OF am,cm", params![account], |r|r.get::<_,String>(0)).optional().map_err(error)?.is_some();
    if !active || !module {
        return Err("Conta indisponível.".into());
    }
    let limit: u32 = i32::MAX as u32;
    let (result, delta) = operation(account, limit, &tx)?;
    if !(-1..=1).contains(&delta) {
        return Err("Variação inválida de itens.".into());
    }
    if delta != 0 {
        tx.execute(
            "UPDATE core_usage SET items=GREATEST(0,items+$1) WHERE account_id=$2",
            params![delta, account],
        )
        .map_err(error)?;
    }
    crate::audit::record(
        &tx,
        &session.user.id,
        Some(account),
        "portfolio.catalog_updated",
        account,
    )?;
    tx.commit().map_err(error)?;
    Ok(result)
}
pub fn public_access(db: &Database, account: &str, key: &str) -> Result<(), String> {
    let active:bool=db.connection.query_row("SELECT EXISTS(SELECT 1 FROM core_accounts a JOIN core_account_modules am ON am.account_id=a.id JOIN core_modules m ON m.key=am.module_key WHERE a.id=$1 AND a.active=1 AND m.key=$2 AND m.retired=0 AND m.implemented=1 AND m.globally_enabled=1 AND am.enabled=1 AND EXISTS(SELECT 1 FROM core_members cm JOIN core_users u ON u.id=cm.user_id WHERE cm.account_id=a.id AND cm.role='owner' AND u.active=1 AND u.verified=1))",params![account,key],|r|r.get(0)).map_err(error)?;
    if active {
        Ok(())
    } else {
        Err("Portfólio indisponível.".into())
    }
}

pub fn remove(
    db: &mut Database,
    session: &crate::identity::domain::Session,
    key: &str,
) -> Result<(), String> {
    crate::authorization::application::admin(session)?;
    let tx = db.connection.transaction().map_err(error)?;
    if tx
        .execute(
            "UPDATE core_modules SET retired=1,globally_enabled=0 WHERE key=$1 AND retired=0",
            numamatsu_storage::params![key],
        )
        .map_err(error)?
        == 0
    {
        return Err("Módulo desconhecido.".into());
    }
    tx.execute(
        "DELETE FROM core_account_modules WHERE module_key=$1",
        numamatsu_storage::params![key],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_plan_modules WHERE module_key=$1",
        numamatsu_storage::params![key],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &session.user.id, None, "module.removed", key)?;
    tx.commit().map_err(error)
}
