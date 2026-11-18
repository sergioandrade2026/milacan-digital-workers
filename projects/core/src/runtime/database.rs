use numamatsu_storage::{Connection, OptionalExtension};
use std::path::PathBuf;
pub struct Database {
    pub(crate) connection: Connection,
}
pub fn error(error: impl std::fmt::Display) -> String {
    eprintln!("Core storage: {error}");
    "Não foi possível concluir a operação. Tente novamente.".into()
}
impl Database {
    pub fn configured() -> Result<Self, String> {
        let mut connection = Connection::configured().map_err(error)?;
        static MIGRATED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            std::sync::OnceLock::new();
        let schema =
            std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap_or_else(|_| "numamatsu".into());
        let mut migrated = MIGRATED
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "Falha no controle de migrações.")?;
        if !migrated.contains(&schema) {
            migrate(&mut connection)?;
            migrated.insert(schema);
        }
        Ok(Self { connection })
    }
    #[cfg(test)]
    pub(crate) fn open(schema: &str) -> Result<Self, String> {
        let mut connection = Connection::in_schema(schema).map_err(error)?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }
    #[cfg(test)]
    pub(crate) fn memory() -> Self {
        let mut connection = numamatsu_storage::test_connection("core").unwrap();
        migrate(&mut connection).unwrap();
        Self { connection }
    }
}
pub fn directory() -> PathBuf {
    std::env::var_os("NUMAMATSU_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data"))
}
fn migrate(connection: &mut Connection) -> Result<(), String> {
    let tx = connection.transaction().map_err(error)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS core_migrations(feature TEXT NOT NULL,version BIGINT NOT NULL,checksum TEXT NOT NULL,PRIMARY KEY(feature,version));").map_err(error)?;
    let migrations = [
        (
            "identity",
            include_str!("../identity/infrastructure/migrations/postgres/001.sql"),
        ),
        (
            "accounts",
            include_str!("../accounts/infrastructure/migrations/postgres/001.sql"),
        ),
        (
            "plans",
            include_str!("../plans/infrastructure/migrations/postgres/001.sql"),
        ),
        (
            "modules",
            include_str!("../module_access/infrastructure/migrations/postgres/001.sql"),
        ),
    ];
    let mut migrations: Vec<(&str, i64, &str)> =
        migrations.into_iter().map(|(f, s)| (f, 1, s)).collect();
    migrations.push((
        "accounts",
        2,
        include_str!("../accounts/infrastructure/migrations/postgres/002.sql"),
    ));
    migrations.push((
        "modules",
        2,
        include_str!("../module_access/infrastructure/migrations/postgres/002.sql"),
    ));
    migrations.push((
        "plans",
        2,
        include_str!("../plans/infrastructure/migrations/postgres/002.sql"),
    ));
    migrations.push((
        "plans",
        3,
        include_str!("../plans/infrastructure/migrations/postgres/003.sql"),
    ));
    migrations.push((
        "identity",
        2,
        include_str!("../identity/infrastructure/migrations/postgres/002.sql"),
    ));
    migrations.push((
        "memberships",
        1,
        include_str!("../memberships/infrastructure/migrations/postgres/001.sql"),
    ));
    migrations.push((
        "memberships",
        2,
        include_str!("../memberships/infrastructure/migrations/postgres/002.sql"),
    ));
    migrations.push((
        "accounts",
        3,
        include_str!("../accounts/infrastructure/migrations/postgres/003.sql"),
    ));
    migrations.push((
        "accounts",
        4,
        include_str!("../accounts/infrastructure/migrations/postgres/004.sql"),
    ));
    migrations.push((
        "identity",
        3,
        include_str!("../identity/infrastructure/migrations/postgres/003.sql"),
    ));
    for (feature, version, sql) in &migrations {
        let checksum = numamatsu_storage::checksum(sql);
        let latest: i64 = tx
            .query_row(
                "SELECT COALESCE(max(version),0) FROM core_migrations WHERE feature=$1",
                numamatsu_storage::params![*feature],
                |r| r.get(0),
            )
            .map_err(error)?;
        let supported = migrations
            .iter()
            .filter(|m| m.0 == *feature)
            .map(|m| m.1)
            .max()
            .unwrap_or(0);
        if latest > supported {
            return Err("Banco do core mais recente que esta aplicação.".into());
        }
        let stored: Option<String> = tx
            .query_row(
                "SELECT checksum FROM core_migrations WHERE feature=$1 AND version=$2",
                numamatsu_storage::params![feature, version],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if stored.is_none() {
            tx.execute_batch(sql).map_err(error)?;
            tx.execute(
                "INSERT INTO core_migrations VALUES($1,$2,$3)",
                numamatsu_storage::params![feature, version, checksum],
            )
            .map_err(error)?;
        } else {
            if stored.as_deref() != Some(checksum.as_str()) {
                return Err("Uma migração já aplicada foi alterada. Restaure o arquivo e crie uma nova versão.".into());
            }
        }
    }
    tx.commit().map_err(error)
}
