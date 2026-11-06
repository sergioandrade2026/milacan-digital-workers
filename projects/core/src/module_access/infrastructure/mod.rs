use crate::{module_access::domain::ModuleAccess, runtime::database::error};
use numamatsu_contracts::modules::ModuleManifest;
use numamatsu_storage::Connection;
pub fn list(db: &Connection, account: Option<&str>) -> Result<Vec<ModuleAccess>, String> {
    let mut stmt=db.prepare("SELECT m.key,m.name,m.description,m.version,m.implemented,m.globally_enabled,EXISTS(SELECT 1 FROM core_subscriptions s JOIN core_plan_modules p ON p.plan_key=s.plan_key AND p.version=(SELECT max(current.version) FROM core_plan_versions current WHERE current.plan_key=s.plan_key) WHERE s.account_id=$1 AND p.module_key=m.key),COALESCE((SELECT enabled FROM core_account_modules WHERE account_id=$1 AND module_key=m.key),0) FROM core_modules m WHERE m.retired=0 AND m.implemented=1 ORDER BY m.name").map_err(error)?;
    let rows = stmt
        .query_map(numamatsu_storage::params![account], |r| {
            Ok(ModuleAccess {
                manifest: ModuleManifest {
                    key: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    version: r.get(3)?,
                    available: r.get(4)?,
                },
                globally_enabled: r.get(5)?,
                entitled: r.get(6)?,
                enabled: r.get(7)?,
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(rows)
}
pub mod use_cases;
