use crate::{
    accounts::{domain::Profile, infrastructure},
    authorization::application::account,
    identity::domain::Session,
    runtime::database::{error, Database},
};
use numamatsu_contracts::access::Permission;
use rusqlite::params;
pub fn get(db: &Database, s: &Session) -> Result<Profile, String> {
    let id = s.account_id.as_deref().ok_or("Selecione uma conta.")?;
    infrastructure::profile(&db.connection, id)
}
pub fn update(db: &mut Database, s: &Session, profile: Profile) -> Result<(), String> {
    let id = account(s, Permission::ProfileWrite)?;
    let kind = s
        .accounts
        .iter()
        .find(|a| a.id == id)
        .ok_or("Conta indisponível.")?
        .kind;
    let p = profile.validate(kind)?;
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    infrastructure::unique_document(&tx, &p.document, id)?;
    tx.execute("UPDATE core_accounts SET name=?1,trade_name=?2,document=?3,phone=?4,responsible=?5,country=?6,postal_code=?7,street=?8,number=?9,complement=?10,district=?11,city=?12,region=?13 WHERE id=?14",params![p.name,p.trade_name,p.document,p.phone,p.responsible,p.country,p.postal_code,p.street,p.number,p.complement,p.district,p.city,p.region,id]).map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(id), "profile.updated", id)?;
    tx.commit().map_err(error)
}

impl crate::accounts::ports::Repository for crate::runtime::database::Database {
    fn get(&self, s: &Session) -> Result<Profile, String> {
        get(self, s)
    }
    fn update(&mut self, s: &Session, profile: Profile) -> Result<(), String> {
        update(self, s, profile)
    }
}
