use crate::{accounts::domain::Profile, runtime::database::error};
use numamatsu_storage::Connection;
pub fn profile(db: &Connection, account: &str) -> Result<Profile, String> {
    db.query_row("SELECT name,trade_name,document,phone,responsible,country,postal_code,street,number,complement,district,city,region FROM core_accounts WHERE id=$1", numamatsu_storage::params![account],|r|Ok(Profile{name:r.get(0)?,trade_name:r.get(1)?,document:r.get(2)?,phone:r.get(3)?,responsible:r.get(4)?,country:r.get(5)?,postal_code:r.get(6)?,street:r.get(7)?,number:r.get(8)?,complement:r.get(9)?,district:r.get(10)?,city:r.get(11)?,region:r.get(12)?})).map_err(error)
}
pub mod use_cases;
pub fn unique_document(
    db: &numamatsu_storage::Connection,
    document: &str,
    account: &str,
) -> Result<(), String> {
    let taken: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM core_accounts WHERE replace(replace(replace(replace(document,'.',''),'-',''),'/',''),' ','')=$1 AND id<>$2)",
        numamatsu_storage::params![document, account], |r| r.get(0),
    ).map_err(crate::runtime::database::error)?;
    if taken {
        Err("Não foi possível salvar com o CPF/CNPJ informado.".into())
    } else {
        Ok(())
    }
}
