use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};
pub struct Database {
    pub(crate) connection: Connection,
}
pub fn error(error: impl std::fmt::Display) -> String {
    eprintln!("Core storage: {error}");
    "Não foi possível concluir a operação. Tente novamente.".into()
}
impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(error)?;
        }
        let mut connection = Connection::open(path).map_err(error)?;
        connection
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(error)?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
            .map_err(error)?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }
    pub fn configured() -> Result<Self, String> {
        Self::open(directory().join("core.sqlite3"))
    }
    #[cfg(test)]
    pub(crate) fn memory() -> Self {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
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
    let tx = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS core_migrations(feature TEXT NOT NULL,version INTEGER NOT NULL,checksum TEXT NOT NULL,PRIMARY KEY(feature,version));").map_err(error)?;
    let migrations = [
        (
            "identity",
            include_str!("../identity/infrastructure/migrations/001.sql"),
        ),
        (
            "accounts",
            include_str!("../accounts/infrastructure/migrations/001.sql"),
        ),
        (
            "plans",
            include_str!("../plans/infrastructure/migrations/001.sql"),
        ),
        (
            "modules",
            include_str!("../module_access/infrastructure/migrations/001.sql"),
        ),
    ];
    let mut migrations: Vec<(&str, i64, &str)> =
        migrations.into_iter().map(|(f, s)| (f, 1, s)).collect();
    migrations.push((
        "accounts",
        2,
        include_str!("../accounts/infrastructure/migrations/002.sql"),
    ));
    migrations.push((
        "modules",
        2,
        include_str!("../module_access/infrastructure/migrations/002.sql"),
    ));
    migrations.push((
        "plans",
        2,
        include_str!("../plans/infrastructure/migrations/002.sql"),
    ));
    for (feature, version, sql) in &migrations {
        let checksum = crate::identity::infrastructure::secrets::digest(sql);
        let latest: i64 = tx
            .query_row(
                "SELECT COALESCE(max(version),0) FROM core_migrations WHERE feature=?1",
                rusqlite::params![*feature],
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
                "SELECT checksum FROM core_migrations WHERE feature=?1 AND version=?2",
                rusqlite::params![feature, version],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if stored.is_none() {
            tx.execute_batch(sql).map_err(error)?;
            tx.execute(
                "INSERT INTO core_migrations VALUES(?1,?2,?3)",
                rusqlite::params![feature, version, checksum],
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
