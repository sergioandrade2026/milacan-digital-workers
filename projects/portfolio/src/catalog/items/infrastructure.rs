use crate::catalog::domain::{valid_id, Item};
use crate::infrastructure::database::{error, id, Repository};
use numamatsu_storage::params;
impl Repository {
    /// Keyset pagination bounds rows before JSON decoding and finance/stock joins.
    /// Authorization filters run in SQL, so an empty page cannot hide a later match.
    pub fn items_page(
        &self,
        account: &str,
        query: &crate::catalog::domain::PageQuery,
        published_only: bool,
        categories: Option<&[String]>,
        excluded: &[String],
    ) -> Result<crate::catalog::domain::ItemPage, String> {
        valid_id(account)?;
        let (sequence, cursor_id) = query.validate()?;
        let category_filter = categories.is_some();
        let categories = serde_json::to_string(categories.unwrap_or_default()).map_err(error)?;
        let excluded = serde_json::to_string(excluded).map_err(error)?;
        let limit = i64::from(query.limit) + 1;
        let mut rows = self.connection.prepare(
            "WITH RECURSIVE selected_categories(id) AS (SELECT id FROM categories WHERE account=$1 AND id=$12 UNION SELECT c.id FROM categories c JOIN selected_categories s ON c.parent=s.id WHERE c.account=$1) \
             SELECT created_at,id,data FROM items WHERE account=$1 AND (created_at,id)<($2,$3) \
             AND ($4=0 OR (data::jsonb->>'active'='true' AND data::jsonb->>'published'='true')) \
             AND ($5=0 OR data::jsonb->>'category_id' IN (SELECT jsonb_array_elements_text($6::text::jsonb))) \
             AND ($12='' OR data::jsonb->>'category_id' IN (SELECT id FROM selected_categories) OR data::jsonb->>'subcategory_id' IN (SELECT id FROM selected_categories)) \
             AND id NOT IN (SELECT jsonb_array_elements_text($7::text::jsonb)) \
             AND ($9<>'' OR $8='' OR strpos(lower(data::jsonb->>'name'),lower($8))>0 OR strpos(lower($8),lower(data::jsonb->>'name'))>0 OR id=$8) \
             AND ($9='' OR id=$9 OR id=(SELECT item_id FROM portfolio_item_aliases WHERE account=$1 AND old_id=$9)) \
             ORDER BY created_at DESC,id DESC LIMIT $10 OFFSET $11"
        ).map_err(error)?.query_map(params![account,sequence,cursor_id,published_only,category_filter,categories,excluded,query.search.trim(),query.id.trim(),limit,i64::from(query.offset),query.category.as_deref().unwrap_or("")],
            |r| Ok((r.get::<_, i64>(0)?,r.get::<_, String>(1)?,r.get::<_, String>(2)?))
        ).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)?;
        let has_more = rows.len() > query.limit as usize;
        rows.truncate(query.limit as usize);
        let next_cursor = if has_more {
            rows.last().map(|(n, id, _)| format!("{n}:{id}"))
        } else {
            None
        };
        let items = rows
            .into_iter()
            .map(|(_, _, data)| {
                let mut item: Item = serde_json::from_str(&data).map_err(error)?;
                item.stock = None;
                item.price = None;
                Ok(item.with_display_id())
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(crate::catalog::domain::ItemPage { items, next_cursor })
    }

    pub fn published_category_ids(
        &self,
        account: &str,
        categories: Option<&[String]>,
        excluded: &[String],
    ) -> Result<Vec<String>, String> {
        valid_id(account)?;
        let filter = categories.is_some();
        let categories = serde_json::to_string(categories.unwrap_or_default()).map_err(error)?;
        let excluded = serde_json::to_string(excluded).map_err(error)?;
        self.connection.prepare("SELECT DISTINCT data::jsonb->>'category_id' FROM items WHERE account=$1 AND data::jsonb->>'active'='true' AND data::jsonb->>'published'='true' AND ($2=0 OR data::jsonb->>'category_id' IN (SELECT jsonb_array_elements_text($3::text::jsonb))) AND id NOT IN (SELECT jsonb_array_elements_text($4::text::jsonb))")
            .map_err(error)?.query_map(params![account,filter,categories,excluded],|r|r.get(0)).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)
    }
    pub fn unsold_summary(
        &self,
        account: &str,
        sold: &[String],
    ) -> Result<(i64, Vec<String>), String> {
        valid_id(account)?;
        let sold = serde_json::to_string(sold).map_err(error)?;
        let (count, names): (i64,String) = self.connection.query_row(
            "WITH unsold AS (SELECT created_at,id,data::jsonb->>'name' AS name FROM items WHERE account=$1 AND data::jsonb->>'active'='true' AND id NOT IN (SELECT jsonb_array_elements_text($2::text::jsonb))) SELECT count(*),COALESCE((SELECT jsonb_agg(name) FROM (SELECT name FROM unsold ORDER BY created_at DESC,id DESC LIMIT 3) sample),'[]'::jsonb)::text FROM unsold",
            params![account,sold], |r|Ok((r.get(0)?,r.get(1)?))
        ).map_err(error)?;
        Ok((count, serde_json::from_str(&names).map_err(error)?))
    }
    /// Compatibility for internal tools/tests. HTTP handlers use items_page.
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
        let tx = self
            .connection
            .try_transaction_scope(&format!("portfolio:{account}"))
            .map_err(crate::infrastructure::database::catalog_write_error)?;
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
        if new && limit < i64::from(i32::MAX) {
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
        }
        if !new
            && !tx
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
        let tx = self
            .connection
            .try_transaction_scope(&format!("portfolio:{account}"))
            .map_err(crate::infrastructure::database::catalog_write_error)?;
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
