use crate::catalog::domain::{valid_id, Item};
use crate::infrastructure::database::{error, id, Repository};
use numamatsu_storage::params;
impl Repository {
    pub fn items(&self, account: &str) -> Result<Vec<Item>, String> {
        valid_id(account)?;
        let mut q = self
            .connection
            .prepare("SELECT data FROM items WHERE account=$1 ORDER BY created_at DESC,id")
            .map_err(error)?;
        let rows = q
            .query_map(numamatsu_storage::params![account], |r| {
                r.get::<_, String>(0)
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        rows.iter()
            .map(|s| {
                serde_json::from_str::<Item>(s)
                    .map(|mut item| {
                        item.stock = None;
                        item.price = None;
                        item.with_display_id()
                    })
                    .map_err(error)
            })
            .collect()
    }
    pub fn item(&self, account: &str, id: &str) -> Result<Item, String> {
        valid_id(account)?;
        valid_id(id)?;
        use numamatsu_storage::OptionalExtension;
        let data: String = self
            .connection
            .query_row(
                "SELECT data FROM items WHERE account=$1 AND id=COALESCE((SELECT item_id FROM portfolio_item_aliases WHERE account=$1 AND old_id=$2),$2)",
                params![account, id],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?
            .ok_or("Item indisponível.")?;
        serde_json::from_str::<Item>(&data)
            .map(|mut item| {
                item.stock = None;
                item.price = None;
                item.with_display_id()
            })
            .map_err(error)
    }

    pub fn account_by_item_uuid(&self, uuid: &str) -> Result<(String, String), String> {
        let id = normalize_uuid(uuid)?;
        use numamatsu_storage::OptionalExtension;
        let resolved:Option<(String,String)>=self.connection.query_row("SELECT account,id FROM items WHERE id=$1 UNION ALL SELECT account,item_id FROM portfolio_item_aliases WHERE old_id=$1 LIMIT 1",params![id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)?;
        resolved.ok_or_else(|| "Item indisponível.".into())
    }

    pub fn count(&self, account: &str) -> Result<i64, String> {
        valid_id(account)?;
        self.connection
            .query_row(
                "SELECT count(*) FROM items WHERE account=$1",
                numamatsu_storage::params![account],
                |r| r.get(0),
            )
            .map_err(error)
    }
    pub fn save_item(&mut self, account: &str, item: Item, limit: i64) -> Result<String, String> {
        let tx = self.connection.transaction().map_err(error)?;
        let id = Self::save_item_in(&tx, account, item, limit)?;
        tx.commit().map_err(error)?;
        Ok(id)
    }
    pub fn count_in(tx: &numamatsu_storage::Transaction<'_>, account: &str) -> Result<i64, String> {
        valid_id(account)?;
        tx.query_row(
            "SELECT count(*) FROM items WHERE account=$1",
            params![account],
            |r| r.get(0),
        )
        .map_err(error)
    }
    /// Used by the host to update catalog, usage and audit in a single transaction.
    pub fn save_item_in(
        tx: &numamatsu_storage::Transaction<'_>,
        account: &str,
        item: Item,
        limit: i64,
    ) -> Result<String, String> {
        tx.lock_scope("portfolio").map_err(error)?;
        valid_id(account)?;
        let mut item = item;
        item.stock = None;
        item.price = None;
        let new = item.id.is_empty();
        if new {
            item.id = id();
        }
        item.sku = item.id.clone();
        let item = item.validate()?;
        if new {
            let n: i64 = tx
                .query_row(
                    "SELECT count(*) FROM items WHERE account=$1",
                    numamatsu_storage::params![account],
                    |r| r.get(0),
                )
                .map_err(error)?;
            if n >= limit {
                return Err("Limite de itens do plano atingido.".into());
            }
        } else if !tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM items WHERE account=$1 AND id=$2)",
                params![account, item.id],
                |r| r.get::<_, bool>(0),
            )
            .map_err(error)?
        {
            return Err("Item não encontrado.".into());
        }
        let category:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND id=$2 AND parent IS NULL)",params![account,item.category_id],|r|r.get(0)).map_err(error)?;
        if !category {
            return Err("Categoria principal inválida.".into());
        }
        if let Some(sub) = &item.subcategory_id {
            let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND id=$2 AND parent=$3)",params![account,sub,item.category_id],|r|r.get(0)).map_err(error)?;
            if !valid {
                return Err("Subcategoria não pertence à categoria selecionada.".into());
            }
        }
        for image in &item.images {
            let owned:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM images WHERE account=$1 AND id=$2 AND (item IS NULL OR item=$3))",params![account,image,item.id],|r|r.get(0)).map_err(error)?;
            if !owned {
                return Err("Imagem indisponível ou pertencente a outro item.".into());
            }
        }
        tx.execute(
            "UPDATE images SET item=NULL WHERE account=$1 AND item=$2",
            params![account, item.id],
        )
        .map_err(error)?;
        for image in &item.images {
            tx.execute(
                "UPDATE images SET item=$1 WHERE account=$2 AND id=$3",
                params![item.id, account, image],
            )
            .map_err(error)?;
        }
        tx.execute("INSERT INTO items(account,id,data) VALUES($1,$2,$3) ON CONFLICT(account,id) DO UPDATE SET data=excluded.data",params![account,item.id,serde_json::to_string(&item).map_err(error)?]).map_err(error)?;
        Ok(item.id)
    }
    pub fn remove_item(&mut self, account: &str, id: &str) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        let photos = Self::remove_item_in(&tx, account, id)?;
        tx.commit().map_err(error)?;
        self.cleanup_item_files(account, &photos);
        Ok(())
    }
    pub fn remove_item_in(
        tx: &numamatsu_storage::Transaction<'_>,
        account: &str,
        id: &str,
    ) -> Result<Vec<String>, String> {
        valid_id(account)?;
        valid_id(id)?;
        tx.lock_scope("portfolio").map_err(error)?;
        let photos = tx
            .prepare("SELECT id FROM images WHERE account=$1 AND item=$2")
            .map_err(error)?
            .query_map(params![account, id], |r| r.get(0))
            .map_err(error)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(error)?;
        if tx
            .execute(
                "DELETE FROM items WHERE account=$1 AND id=$2",
                params![account, id],
            )
            .map_err(error)?
            == 0
        {
            return Err("Item não encontrado.".into());
        }
        tx.execute(
            "DELETE FROM images WHERE account=$1 AND item=$2",
            params![account, id],
        )
        .map_err(error)?;
        Ok(photos)
    }
    /// Files are removed only after the database transaction has committed.
    pub fn cleanup_item_files(&self, account: &str, photos: &[String]) {
        if valid_id(account).is_err() {
            return;
        }
        for photo in photos {
            if valid_id(photo).is_err() {
                continue;
            }
            for suffix in ["png", "webp", "preview.webp"] {
                let path = self
                    .root
                    .join("images")
                    .join(account)
                    .join(format!("{photo}.{suffix}"));
                if let Err(e) = std::fs::remove_file(path) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        eprintln!("Portfolio media cleanup: {e}");
                    }
                }
            }
        }
    }
}

pub fn normalize_uuid(value: &str) -> Result<String, String> {
    if value.len() == 36 && [8, 13, 18, 23].iter().all(|&i| value.as_bytes()[i] == b'-') {
        let id: String = value.chars().filter(|&c| c != '-').collect();
        valid_id(&id)?;
        Ok(id.to_ascii_lowercase())
    } else {
        valid_id(value)?;
        Ok(value.to_ascii_lowercase())
    }
}

impl Repository {
    /// Stock receives product identity and activity only. Quantities belong to WMS.
    pub fn stock_products(
        &self,
        account: &str,
    ) -> Result<Vec<numamatsu_catalog::items::StockProduct>, String> {
        valid_id(account)?;
        let mut query=self.connection.prepare("SELECT id,data::jsonb->>'name',COALESCE((data::jsonb->>'active')::boolean,false) FROM items WHERE account=$1 AND data::jsonb->>'kind'='product' ORDER BY id").map_err(error)?;
        query
            .query_map(params![account], |r| {
                Ok(numamatsu_catalog::items::StockProduct {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    active: r.get(2)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)
    }
    pub fn stock_product_active(&self, account: &str, id: &str) -> Result<bool, String> {
        valid_id(account)?;
        valid_id(id)?;
        self.connection.query_row("SELECT EXISTS(SELECT 1 FROM items WHERE account=$1 AND id=$2 AND data::jsonb->>'kind'='product' AND (data::jsonb->>'active')::boolean=true)",params![account,id],|r|r.get(0)).map_err(error)
    }
}
