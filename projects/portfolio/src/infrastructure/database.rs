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
pub(crate) fn catalog_write_error(e: numamatsu_storage::Error) -> String {
    match e {
        numamatsu_storage::Error::Busy => e.to_string(),
        e => error(e),
    }
}
pub(crate) fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Portfolio storage: {e}");
    "Não foi possível salvar os dados do Portfólio.".into()
}
pub(crate) fn id() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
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
    pub fn photo_bytes(&self, account: &str, id: &str) -> Result<Vec<u8>, String> {
        super::media::photo_bytes(self, account, id)
    }
}

pub(super) fn migrate(connection: &mut Connection) -> Result<(), String> {
    let tx = connection.transaction().map_err(error)?;
    tx.execute_batch(
        "SELECT pg_advisory_xact_lock(hashtext(current_schema() || 'portfolio_migrations'))",
    )
    .map_err(error)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS portfolio_migrations(version BIGINT PRIMARY KEY, checksum TEXT NOT NULL)").map_err(error)?;
    let latest: i64 = tx
        .query_row(
            "SELECT COALESCE(max(version),0) FROM portfolio_migrations",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .map_err(error)?;
    if latest > 9 {
        return Err("Banco do Portfólio mais recente que esta aplicação.".into());
    }
    use numamatsu_storage::OptionalExtension;
    for (version, sql) in [
        (1_i64, include_str!("migrations/postgres/001.sql")),
        (2_i64, include_str!("migrations/postgres/002.sql")),
        (3_i64, include_str!("migrations/postgres/003.sql")),
        (4_i64, include_str!("migrations/postgres/004.sql")),
        (5_i64, include_str!("migrations/postgres/005.sql")),
        (6_i64, include_str!("migrations/postgres/006.sql")),
        (7_i64, include_str!("migrations/postgres/007.sql")),
        (8_i64, include_str!("migrations/postgres/008.sql")),
        (9_i64, include_str!("migrations/postgres/009.sql")),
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
    crate::templates::defaults::seed(&tx)?;
    tx.commit().map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::domain::{Category, Item};
    use numamatsu_storage::params;
    #[test]
    fn category_pages_filter_before_limit_and_keep_subcategories_and_accounts_separate() {
        use crate::catalog::domain::PageQuery;
        let mut connection = numamatsu_storage::test_connection("category_pages").unwrap();
        migrate(&mut connection).unwrap();
        let repo = Repository {
            connection,
            root: std::env::temp_dir(),
        };
        let account = "a".repeat(32);
        let other = "b".repeat(32);
        let category = "c".repeat(32);
        let child = "d".repeat(32);
        let different = "e".repeat(32);
        let foreign = "f".repeat(32);
        for (owner, id, parent) in [
            (&account, &category, None),
            (&account, &child, Some(&category)),
            (&account, &different, None),
            (&other, &foreign, None),
        ] {
            repo.connection
                .execute(
                    "INSERT INTO categories(account,id,name,parent) VALUES($1,$2,$2,$3)",
                    params![owner, id, parent],
                )
                .unwrap();
        }
        for n in 0..83 {
            let item = Item {
                id: format!("{n:032x}"),
                name: format!("Mesa {n}"),
                category_id: if !(53..81).contains(&n) {
                    category.clone()
                } else {
                    different.clone()
                },
                subcategory_id: if n < 53 && n % 2 == 1 {
                    Some(child.clone())
                } else {
                    None
                },
                kind: if n == 0 {
                    "service".into()
                } else {
                    "product".into()
                },
                published: n != 81,
                active: n != 82,
                ..Item::new()
            };
            repo.connection
                .execute(
                    "INSERT INTO items(account,id,data) VALUES($1,$2,$3)",
                    params![account, item.id, serde_json::to_string(&item).unwrap()],
                )
                .unwrap();
        }
        let alien = Item {
            id: "9".repeat(32),
            name: "Foreign".into(),
            category_id: foreign.clone(),
            ..Item::new()
        };
        repo.connection
            .execute(
                "INSERT INTO items(account,id,data) VALUES($1,$2,$3)",
                params![other, alien.id, serde_json::to_string(&alien).unwrap()],
            )
            .unwrap();
        let mut query = PageQuery {
            category: Some(category.clone()),
            limit: 24,
            ..Default::default()
        };
        let mut counts = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        loop {
            let page = repo.items_page(&account, &query, true, None, &[]).unwrap();
            counts.push(page.items.len());
            for item in page.items {
                assert_eq!(item.category_id, category);
                assert!(item.active && item.published);
                assert!(seen.insert(item.id));
            }
            if let Some(cursor) = page.next_cursor {
                query.cursor = Some(cursor);
            } else {
                break;
            }
        }
        assert_eq!(counts, vec![24, 24, 5]);
        assert_eq!(seen.len(), 53);
        let child_query = PageQuery {
            category: Some(child.clone()),
            limit: 24,
            ..Default::default()
        };
        let page = repo
            .items_page(&account, &child_query, true, None, &[])
            .unwrap();
        assert_eq!(page.items.len(), 24);
        assert!(page
            .items
            .iter()
            .all(|item| item.subcategory_id.as_ref() == Some(&child)));
        assert!(page.next_cursor.is_some());
        let foreign_query = PageQuery {
            category: Some(foreign),
            limit: 24,
            ..Default::default()
        };
        assert!(repo
            .items_page(&account, &foreign_query, true, None, &[])
            .unwrap()
            .items
            .is_empty());
        let intersected = PageQuery {
            category: Some(category),
            limit: 24,
            ..Default::default()
        };
        assert!(repo
            .items_page(&account, &intersected, true, Some(&[different]), &[])
            .unwrap()
            .items
            .is_empty());
    }

    #[test]
    fn keyset_pages_bound_rows_preserve_filters_and_find_old_products() {
        use crate::catalog::domain::PageQuery;
        let mut connection = numamatsu_storage::test_connection("catalog_pages").unwrap();
        migrate(&mut connection).unwrap();
        let repo = Repository {
            connection,
            root: std::env::temp_dir(),
        };
        let account = "a".repeat(32);
        let category = "c".repeat(32);
        for n in 0..125 {
            let item = Item {
                id: format!("{n:032x}"),
                name: format!("Produto {n}"),
                category_id: category.clone(),
                ..Item::new()
            };
            repo.connection
                .execute(
                    "INSERT INTO items(account,id,data) VALUES($1,$2,$3)",
                    params![account, item.id, serde_json::to_string(&item).unwrap()],
                )
                .unwrap();
        }
        let (unsold, examples) = repo
            .unsold_summary(&account, &[format!("{:032x}", 0)])
            .unwrap();
        assert_eq!(unsold, 124);
        assert_eq!(examples.len(), 3);
        let mut query = PageQuery::default();
        let mut seen = std::collections::HashSet::new();
        let mut pages = 0;
        loop {
            let page = repo.items_page(&account, &query, true, None, &[]).unwrap();
            assert!(page.items.len() <= 12);
            for item in page.items {
                assert!(seen.insert(item.id));
            }
            pages += 1;
            match page.next_cursor {
                Some(cursor) => query.cursor = Some(cursor),
                None => break,
            }
        }
        assert_eq!((seen.len(), pages), (125, 11));
        let search = PageQuery {
            search: "Produto 0".into(),
            ..Default::default()
        };
        assert_eq!(
            repo.items_page(&account, &search, true, None, &[])
                .unwrap()
                .items[0]
                .name,
            "Produto 0"
        );
        assert!(repo
            .items_page(&"b".repeat(32), &search, true, None, &[])
            .unwrap()
            .items
            .is_empty());
        let excluded: Vec<_> = (60..125).map(|n| format!("{n:032x}")).collect();
        let page = repo
            .items_page(
                &account,
                &PageQuery::default(),
                true,
                Some(&[category]),
                &excluded,
            )
            .unwrap();
        assert_eq!(page.items.len(), 12);
        assert!(page.items.iter().all(|i| !excluded.contains(&i.id)));
        assert!(page.next_cursor.is_some());
        assert!(repo
            .items_page(&account, &PageQuery::default(), true, Some(&[]), &[])
            .unwrap()
            .items
            .is_empty());
        for invalid in [
            PageQuery {
                limit: 101,
                ..Default::default()
            },
            PageQuery {
                cursor: Some("invalid".into()),
                ..Default::default()
            },
        ] {
            assert!(repo
                .items_page(&account, &invalid, false, None, &[])
                .is_err());
        }
    }

    #[test]
    fn uuid_reset_preserves_aliases_images_and_tenant_exclusions_once() {
        let connection = numamatsu_storage::test_connection("uuid_reset").unwrap();
        connection
            .execute_batch(include_str!("migrations/postgres/001.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("migrations/postgres/002.sql"))
            .unwrap();
        connection.execute_batch("CREATE TABLE portfolio_migrations(version BIGINT PRIMARY KEY,checksum TEXT NOT NULL); CREATE TABLE attendant_settings(account TEXT PRIMARY KEY,data TEXT NOT NULL)").unwrap();
        for (version, sql) in [
            (1_i64, include_str!("migrations/postgres/001.sql")),
            (2_i64, include_str!("migrations/postgres/002.sql")),
        ] {
            connection
                .execute(
                    "INSERT INTO portfolio_migrations VALUES($1,$2)",
                    params![version, numamatsu_storage::checksum(sql)],
                )
                .unwrap();
        }
        let account = "a".repeat(32);
        let other = "b".repeat(32);
        let old = "c".repeat(32);
        let foreign = "d".repeat(32);
        for (owner, key) in [(&account, &old), (&other, &foreign)] {
            let item = Item {
                id: key.clone(),
                sku: "CUSTOM-ID".into(),
                name: "Produto".into(),
                ..Item::new()
            };
            connection
                .execute(
                    "INSERT INTO items(account,id,data) VALUES($1,$2,$3)",
                    params![owner, key, serde_json::to_string(&item).unwrap()],
                )
                .unwrap();
            connection.execute("INSERT INTO images(account,id,item,path,mime) VALUES($1,$2,$2,'untouched.png','image/png')",params![owner,key]).unwrap();
        }
        connection
            .execute(
                "INSERT INTO attendant_settings VALUES($1,$2)",
                params![
                    account,
                    serde_json::json!({"excluded_items":[old,foreign],"enabled":true}).to_string()
                ],
            )
            .unwrap();
        let mut repo = Repository {
            connection,
            root: std::env::temp_dir(),
        };
        migrate(&mut repo.connection).unwrap();
        let item = repo.item(&account, &old).unwrap();
        assert_ne!(item.id, old);
        assert_eq!(item.sku, item.id);
        assert_eq!(&item.id[12..13], "4");
        assert!(repo.item(&other, &old).is_err());
        assert_eq!(
            repo.account_by_item_uuid(&old).unwrap(),
            (account.clone(), item.id.clone())
        );
        let image_item: String = repo
            .connection
            .query_row(
                "SELECT item FROM images WHERE account=$1",
                params![account],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(image_item, item.id);
        let settings: String = repo
            .connection
            .query_row(
                "SELECT data FROM attendant_settings WHERE account=$1",
                params![account],
                |r| r.get(0),
            )
            .unwrap();
        let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
        assert_eq!(
            settings["excluded_items"],
            serde_json::json!([item.id, foreign])
        );
        assert_eq!(settings["enabled"], true);
        migrate(&mut repo.connection).unwrap();
        assert_eq!(repo.item(&account, &old).unwrap().id, item.id);
        repo.connection
            .execute("DELETE FROM items WHERE account=$1", params![account])
            .unwrap();
        assert!(repo.account_by_item_uuid(&old).is_err());
    }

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
        let original_id = repo.items(&account).unwrap()[0].id.clone();
        repo.save_item(
            &account,
            Item {
                id: original_id.clone(),
                ..item(&image_ids[0], "FORGED-ID")
            },
            10,
        )
        .unwrap();
        assert_eq!(repo.item(&account, &original_id).unwrap().sku, original_id);
        assert!(repo
            .save_item(
                &account,
                Item {
                    id: "f".repeat(32),
                    ..item(&image_ids[1], "FORGED-ID")
                },
                10
            )
            .is_err());
        assert!(repo
            .save_item(&other, item(&image_ids[2], "SKU2"), 10)
            .is_err());
        assert_eq!(repo.count(&account).unwrap(), 1);
        assert_eq!(repo.count(&other).unwrap(), 0);
        let stored = repo.items(&account).unwrap();
        assert_eq!(stored[0].sku, stored[0].id);
        assert_eq!(&stored[0].id[12..13], "4");
        assert!(matches!(&stored[0].id[16..17], "8" | "9" | "a" | "b"));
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
        let generated = repo
            .save_item(&account, item(&image_ids[1], &legacy.id), 10)
            .unwrap();
        assert_ne!(generated, legacy.id);
        assert_eq!(repo.item(&account, &generated).unwrap().sku, generated);

        repo.connection
            .execute(
                "UPDATE portfolio_migrations SET checksum='tampered'",
                params![],
            )
            .unwrap();
        assert!(migrate(&mut repo.connection).is_err());
    }
}
