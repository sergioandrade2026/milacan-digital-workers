#[cfg(test)]
use crate::{plans::domain::Plan, runtime::database::error};
#[cfg(test)]
use numamatsu_storage::{params, Connection};
// Historical migration assertions only; no production plan lookup.
#[cfg(test)]
pub fn get(db: &Connection, key: &str, version: Option<i64>) -> Result<Plan, String> {
    let mut plan=db.query_row("SELECT p.key,p.name,v.version,p.enabled,v.max_members,v.max_items,v.max_domains FROM core_plans p JOIN core_plan_versions v ON v.plan_key=p.key WHERE p.key=$1 AND v.version=COALESCE($2,(SELECT max(version) FROM core_plan_versions WHERE plan_key=$1))",params![key,version],|r|Ok(Plan{key:r.get(0)?,name:r.get(1)?,version:r.get(2)?,enabled:r.get(3)?,max_members:r.get(4)?,max_items:r.get(5)?,max_domains:r.get(6)?,modules:Vec::new()})).map_err(error)?;
    let mut stmt=db.prepare("SELECT p.module_key FROM core_plan_modules p JOIN core_modules m ON m.key=p.module_key WHERE p.plan_key=$1 AND p.version=$2 AND m.retired=0 AND m.globally_enabled=1 AND m.implemented=1 ORDER BY p.module_key").map_err(error)?;
    plan.modules = stmt
        .query_map(params![key, plan.version], |r| r.get(0))
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(plan)
}
pub mod use_cases;
