use crate::catalog::domain::Photo;
use numamatsu_storage::Connection;
use std::path::PathBuf;
pub struct Repository {
    pub(crate) connection: Connection,
    pub(crate) root: PathBuf,
}
pub fn root() -> PathBuf {
    std::env::var_os("NUMAMATSU_PORTFOLIO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"))
}
pub(crate) fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Portfolio storage: {e}");
    "Não foi possível salvar os dados do Portfólio.".into()
}
pub(crate) fn id() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
impl Repository {
    pub fn configured() -> Result<Self, String> {
        let root = root();
        std::fs::create_dir_all(&root).map_err(error)?;
        let mut connection = Connection::configured_for("portfolio").map_err(error)?;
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
        Ok(Self { connection, root })
    }
    pub fn photo(&self, account: &str, id: &str) -> Result<Photo, String> {
        super::media::photo(self, account, id)
    }
}

fn migrate(connection: &mut Connection) -> Result<(), String> {
    let tx = connection.transaction().map_err(error)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS portfolio_migrations(version BIGINT PRIMARY KEY, checksum TEXT NOT NULL)").map_err(error)?;
    let latest: i64 = tx
        .query_row(
            "SELECT COALESCE(max(version),0) FROM portfolio_migrations",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .map_err(error)?;
    if latest > 2 {
        return Err("Banco do Portfólio mais recente que esta aplicação.".into());
    }
    use numamatsu_storage::OptionalExtension;
    for (version, sql) in [
        (1_i64, include_str!("migrations/postgres/001.sql")),
        (2_i64, include_str!("migrations/postgres/002.sql")),
    ] {
        let checksum = numamatsu_storage::checksum(sql);
        let stored: Option<String> = tx
            .query_row(
                "SELECT checksum FROM portfolio_migrations WHERE version=$1",
                numamatsu_storage::params![version],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if let Some(stored) = stored {
            if stored != checksum {
                return Err("Migração do Portfólio alterada após aplicação.".into());
            }
        } else {
            tx.execute_batch(sql).map_err(error)?;
            tx.execute(
                "INSERT INTO portfolio_migrations VALUES($1,$2)",
                numamatsu_storage::params![version, checksum],
            )
            .map_err(error)?;
        }
    }
    tx.commit().map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::domain::{Category, Item};
    use numamatsu_storage::params;

    #[test]
    fn postgres_catalog_preserves_isolation_uniqueness_quota_and_rollback() {
        let mut connection = numamatsu_storage::test_connection("portfolio").unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();
        let mut repo = Repository {
            connection,
            root: std::env::temp_dir(),
        };
        let account = "a".repeat(32);
        let other = "b".repeat(32);
        repo.save_category(
            &account,
            Category {
                name: "Produtos".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(repo
            .save_category(
                &account,
                Category {
                    name: "produtos".into(),
                    ..Default::default()
                }
            )
            .is_err());
        repo.save_category(
            &other,
            Category {
                name: "Produtos".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let category = repo.categories(&account).unwrap().remove(0).id;
        let mut image_ids = Vec::new();
        for _ in 0..3 {
            let image = id();
            repo.connection
                .execute(
                    "INSERT INTO images(account,id,path,mime) VALUES($1,$2,$3,'image/png')",
                    params![account, image, format!("{account}/{image}.png")],
                )
                .unwrap();
            image_ids.push(image);
        }
        let item = |image: &str, sku: &str| Item {
            name: "Produto".into(),
            description: "Descrição".into(),
            category_id: category.clone(),
            sku: sku.into(),
            images: vec![image.into()],
            ..Item::new()
        };
        repo.save_item(&account, item(&image_ids[0], "SKU1"), 1)
            .unwrap();
        assert!(repo
            .save_item(&account, item(&image_ids[1], "SKU2"), 1)
            .is_err());
        assert!(repo
            .save_item(&account, item(&image_ids[1], "SKU1"), 10)
            .is_err());
        assert!(repo
            .save_item(&other, item(&image_ids[2], "SKU2"), 10)
            .is_err());
        assert_eq!(repo.count(&account).unwrap(), 1);
        assert_eq!(repo.count(&other).unwrap(), 0);
        let stored = repo.items(&account).unwrap();
        assert_eq!(stored[0].sku, "SKU1");
        assert_eq!(repo.account_by_item_uuid(&stored[0].id).unwrap().0, account);
        let raw = &stored[0].id;
        let dashed = format!(
            "{}-{}-{}-{}-{}",
            &raw[..8],
            &raw[8..12],
            &raw[12..16],
            &raw[16..20],
            &raw[20..]
        );
        assert_eq!(repo.account_by_item_uuid(&dashed).unwrap().1, *raw);
        assert!(repo.account_by_item_uuid("SKU1").is_err());
        let index: String=repo.connection.query_row("SELECT indexdef FROM pg_indexes WHERE schemaname=current_schema() AND indexname='portfolio_items_uuid'",params![],|row|row.get(0)).unwrap();
        assert!(index.contains("UNIQUE INDEX"));
        assert!(repo
            .connection
            .execute(
                "INSERT INTO items(account,id,data) VALUES($1,$2,$3)",
                params![
                    other,
                    stored[0].id,
                    serde_json::to_string(&stored[0]).unwrap()
                ]
            )
            .is_err());

        assert_eq!(repo.item(&account, &stored[0].id).unwrap(), stored[0]);
        assert!(repo.item(&other, &stored[0].id).is_err());
        assert!(repo.item(&account, "invalid-id").is_err());
        assert_eq!(stored[0].images, vec![image_ids[0].clone()]);
        repo.connection.execute(
            "UPDATE items SET data=jsonb_set(data::jsonb,'{sku}','\"\"')::text WHERE account=$1 AND id=$2",
            params![account, stored[0].id],
        ).unwrap();
        let legacy = repo.item(&account, &stored[0].id).unwrap();
        assert_eq!(legacy.sku, legacy.id);
        assert_eq!(repo.items(&account).unwrap()[0].sku, legacy.id);
        assert!(repo
            .save_item(&account, item(&image_ids[1], &legacy.id), 10)
            .is_err());

        repo.connection
            .execute(
                "UPDATE portfolio_migrations SET checksum='tampered'",
                params![],
            )
            .unwrap();
        assert!(migrate(&mut repo.connection).is_err());
    }
}
