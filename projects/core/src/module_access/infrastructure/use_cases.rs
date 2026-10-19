use crate::{
    authorization::application::{account, admin},
    identity::domain::Session,
    module_access::{domain::ModuleAccess, infrastructure},
    runtime::database::{error, Database},
};
use numamatsu_contracts::access::Permission;
use rusqlite::params;
pub fn list(db: &Database, s: &Session) -> Result<Vec<ModuleAccess>, String> {
    infrastructure::list(&db.connection, s.account_id.as_deref())
}
pub fn toggle(db: &mut Database, s: &Session, key: &str, enabled: bool) -> Result<(), String> {
    let id = account(s, Permission::ModulesManage)?;
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    let modules = infrastructure::list(&tx, Some(id))?;
    let m = modules
        .iter()
        .find(|m| m.manifest.key == key)
        .ok_or("Módulo desconhecido.")?;
    if enabled && (!m.manifest.available || !m.globally_enabled || !m.entitled) {
        return Err("Este módulo não está disponível para sua conta e plano.".into());
    }
    tx.execute("INSERT INTO core_account_modules VALUES(?1,?2,?3) ON CONFLICT(account_id,module_key) DO UPDATE SET enabled=excluded.enabled",params![id,key,enabled]).map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(id), "module.toggled", key)?;
    tx.commit().map_err(error)
}
pub fn global_toggle(
    db: &mut Database,
    s: &Session,
    key: &str,
    enabled: bool,
) -> Result<(), String> {
    admin(s)?;
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    if tx
        .execute(
            "UPDATE core_modules SET globally_enabled=?1 WHERE key=?2 AND retired=0",
            params![enabled, key],
        )
        .map_err(error)?
        == 0
    {
        return Err("Módulo desconhecido.".into());
    }
    if !enabled {
        tx.execute(
            "UPDATE core_account_modules SET enabled=0 WHERE module_key=?1",
            rusqlite::params![key],
        )
        .map_err(error)?;
    }
    crate::audit::record(&tx, &s.user.id, None, "module.global_toggle", key)?;
    tx.commit().map_err(error)
}
pub fn require(db: &Database, s: &Session, key: &str) -> Result<String, String> {
    let permission = match key {
        "portfolio" => Permission::PortfolioUse,
        "wms" => Permission::WmsUse,
        _ => return Err("Módulo desconhecido.".into()),
    };
    let id = account(s, permission)?;
    if !infrastructure::list(&db.connection, Some(id))?
        .iter()
        .any(|m| m.manifest.key == key && m.usable())
    {
        return Err("Módulo indisponível.".into());
    }
    Ok(id.into())
}

impl crate::module_access::ports::Repository for crate::runtime::database::Database {
    fn list(&self, s: &Session) -> Result<Vec<ModuleAccess>, String> {
        list(self, s)
    }
    fn toggle(&mut self, s: &Session, key: &str, enabled: bool) -> Result<(), String> {
        toggle(self, s, key, enabled)
    }
    fn global_toggle(&mut self, s: &Session, key: &str, enabled: bool) -> Result<(), String> {
        global_toggle(self, s, key, enabled)
    }
    fn require(&self, s: &Session, key: &str) -> Result<String, String> {
        require(self, s, key)
    }
}
