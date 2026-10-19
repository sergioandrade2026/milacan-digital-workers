use numamatsu_storage::{params, Transaction};
pub(crate) fn record(
    tx: &Transaction<'_>,
    actor: &str,
    account: Option<&str>,
    action: &str,
    entity: &str,
) -> Result<(), String> {
    tx.execute(
        "INSERT INTO core_audit(actor_id,account_id,action,entity_id) VALUES($1,$2,$3,$4)",
        params![actor, account, action, entity],
    )
    .map_err(crate::runtime::database::error)?;
    Ok(())
}
