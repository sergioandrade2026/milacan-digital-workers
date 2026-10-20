use crate::{
    authorization::application::admin,
    identity::domain::Session,
    plans::{
        domain::{Plan, PlanDraft},
        infrastructure,
    },
    runtime::database::{error, Database},
};
use numamatsu_storage::params;
pub fn list(db: &Database) -> Result<Vec<Plan>, String> {
    let mut stmt = db
        .connection
        .prepare("SELECT key FROM core_plans WHERE published=1 ORDER BY key")
        .map_err(error)?;
    let keys = stmt
        .query_map(numamatsu_storage::params![], |r| r.get::<_, String>(0))
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    keys.iter()
        .map(|k| infrastructure::get(&db.connection, k, None))
        .collect()
}
pub fn save(db: &mut Database, s: &Session, draft: PlanDraft) -> Result<(), String> {
    admin(s)?;
    let d = draft.validate()?;
    let tx = db.connection.transaction().map_err(error)?;
    for key in &d.modules {
        let n: i64 = tx
            .query_row(
                "SELECT count(*) FROM core_modules WHERE key=$1 AND retired=0 AND globally_enabled=1 AND implemented=1", numamatsu_storage::params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        if n == 0 {
            return Err("O plano só pode incluir módulos implementados e disponíveis.".into());
        }
    }
    let version: i64 = tx
        .query_row(
            "SELECT COALESCE(max(version),0)+1 FROM core_plan_versions WHERE plan_key=$1",
            numamatsu_storage::params![&d.key],
            |r| r.get(0),
        )
        .map_err(error)?;
    if d.key == "basic" && !d.enabled {
        return Err("O plano inicial Basic deve permanecer disponível.".into());
    }
    tx.execute("INSERT INTO core_plans(key,name,enabled,published) VALUES($1,$2,$3,1) ON CONFLICT(key) DO UPDATE SET name=excluded.name,enabled=excluded.enabled,published=1",params![d.key,d.name,d.enabled]).map_err(error)?;
    tx.execute(
        "INSERT INTO core_plan_versions VALUES($1,$2,$3,$4,$5)",
        params![d.key, version, d.max_members, d.max_items, d.max_domains],
    )
    .map_err(error)?;
    // All subscriptions follow the current plan policy; versions retain change history.
    tx.execute(
        "UPDATE core_subscriptions SET plan_version=$2 WHERE plan_key=$1",
        params![d.key, version],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_plan_modules WHERE plan_key=$1",
        numamatsu_storage::params![&d.key],
    )
    .map_err(error)?;
    for key in d.modules {
        tx.execute(
            "INSERT INTO core_plan_modules(plan_key,version,module_key) SELECT plan_key,version,$2 FROM core_plan_versions WHERE plan_key=$1",
            params![d.key, key],
        )
        .map_err(error)?;
    }
    tx.execute("UPDATE core_account_modules SET enabled=0 WHERE account_id IN(SELECT account_id FROM core_subscriptions WHERE plan_key=$1) AND module_key NOT IN(SELECT module_key FROM core_plan_modules WHERE plan_key=$1 AND version=$2)",params![d.key,version]).map_err(error)?;
    crate::audit::record(&tx, &s.user.id, None, "plan.version_created", &d.key)?;
    tx.commit().map_err(error)
}

impl crate::plans::ports::Repository for crate::runtime::database::Database {
    fn list(&self) -> Result<Vec<Plan>, String> {
        list(self)
    }
    fn save(&mut self, s: &Session, draft: PlanDraft) -> Result<(), String> {
        save(self, s, draft)
    }
}
