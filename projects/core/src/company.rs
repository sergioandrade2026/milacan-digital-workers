//! The one business served by this installation. Legacy accounts are preserved.
use crate::{
    identity::domain::Session,
    runtime::database::{error, Database},
};
use numamatsu_storage::{params, OptionalExtension};
pub fn selected(db: &Database) -> Result<Option<String>, String> {
    db.connection
        .query_row(
            "SELECT account_id FROM core_company WHERE singleton=1",
            params![],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)
}
pub fn require(db: &Database, account: &str) -> Result<(), String> {
    if selected(db)?.as_deref() == Some(account) {
        Ok(())
    } else {
        Err("A operação está disponível somente para a empresa Milacan configurada pelo administrador.".into())
    }
}
pub fn bind(db: &mut Database, session: &Session, account: &str) -> Result<(), String> {
    crate::authorization::application::admin(session)?;
    let tx = db.connection.transaction().map_err(error)?;
    tx.lock_scope("milacan-company").map_err(error)?;
    let active: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_accounts WHERE id=$1 AND active=1)",
            params![account],
            |r| r.get(0),
        )
        .map_err(error)?;
    if !active {
        return Err("Selecione a conta ativa da Milacan.".into());
    }
    let current: Option<String> = tx
        .query_row(
            "SELECT account_id FROM core_company WHERE singleton=1",
            params![],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    if current.as_deref().is_some_and(|id| id != account) {
        return Err("A empresa desta instalação já foi definida. A troca exige uma migração administrativa dos dados.".into());
    }
    tx.execute("INSERT INTO core_company(singleton,account_id) VALUES(1,$1) ON CONFLICT(singleton) DO NOTHING",params![account]).map_err(error)?;
    crate::audit::record(
        &tx,
        &session.user.id,
        Some(account),
        "company.bound",
        account,
    )?;
    tx.commit().map_err(error)
}
