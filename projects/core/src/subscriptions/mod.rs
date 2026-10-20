use crate::{
    authorization::application::{account, admin},
    identity::domain::Session,
    plans::{domain::Subscription, infrastructure},
    runtime::database::{error, Database},
};
use numamatsu_contracts::access::Permission;
use numamatsu_storage::params;
pub fn get(db: &Database, account: &str) -> Result<Subscription, String> {
    let (key, demo, updated_at): (String, bool, i64) = db
        .connection
        .query_row(
            "SELECT plan_key,demo,updated_at FROM core_subscriptions WHERE account_id=$1",
            numamatsu_storage::params![account],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(error)?;
    Ok(Subscription {
        plan: infrastructure::get(&db.connection, &key, None)?,
        demo,
        updated_at,
    })
}
pub fn select(db: &mut Database, s: &Session, key: &str) -> Result<(), String> {
    let id = account(s, Permission::PlansManage)?;
    if !crate::billing::demo_enabled() {
        return Err(
            "Contratação demonstrativa desativada. Solicite a alteração à administração.".into(),
        );
    }
    assign(db, s, id, key, true)
}
pub fn admin_assign(db: &mut Database, s: &Session, id: &str, key: &str) -> Result<(), String> {
    admin(s)?;
    assign(db, s, id, key, false)
}
fn assign(db: &mut Database, s: &Session, id: &str, key: &str, demo: bool) -> Result<(), String> {
    let tx = db.connection.transaction().map_err(error)?;
    tx.query_row(
        "SELECT id FROM core_accounts WHERE id=$1 FOR UPDATE",
        params![id],
        |r| r.get::<_, String>(0),
    )
    .map_err(error)?;
    assign_in(&tx, s, id, key, demo)?;
    tx.commit().map_err(error)
}
pub(crate) fn assign_in(
    tx: &numamatsu_storage::Transaction<'_>,
    s: &Session,
    id: &str,
    key: &str,
    demo: bool,
) -> Result<(), String> {
    let p = infrastructure::get(tx, key, None)?;
    if !p.enabled {
        return Err("Plano indisponível.".into());
    }
    let (items, domains): (u32, u32) = tx
        .query_row(
            "SELECT items,domains FROM core_usage WHERE account_id=$1",
            numamatsu_storage::params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(error)?;
    let members: u32 = tx
        .query_row(
            "SELECT count(*) FROM core_members WHERE account_id=$1",
            numamatsu_storage::params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if members > p.max_members || items > p.max_items || domains > p.max_domains {
        return Err(
            "Uso atual excede os limites deste plano. Ajuste os recursos antes de mudar.".into(),
        );
    }
    tx.execute("UPDATE core_subscriptions SET plan_key=$1,plan_version=$2,demo=$3,updated_at=(extract(epoch from now())::bigint) WHERE account_id=$4",params![key,p.version,demo,id]).map_err(error)?;
    tx.execute("UPDATE core_account_modules SET enabled=0 WHERE account_id=$1 AND module_key NOT IN(SELECT module_key FROM core_plan_modules WHERE plan_key=$2 AND version=$3)",params![id,key,p.version]).map_err(error)?;
    crate::audit::record(tx, &s.user.id, Some(id), "subscription.changed", key)?;
    Ok(())
}
