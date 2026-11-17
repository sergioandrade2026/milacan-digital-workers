use crate::catalog::domain::{text, valid_id, Category};
use crate::infrastructure::database::{error, id, Repository};
use numamatsu_storage::{params, OptionalExtension};
impl Repository {
    pub fn categories(&self, account: &str) -> Result<Vec<Category>, String> {
        valid_id(account)?;
        let mut q=self.connection.prepare("SELECT id,name,parent FROM categories WHERE account=$1 ORDER BY parent IS NOT NULL,name").map_err(error)?;
        let result = q
            .query_map(numamatsu_storage::params![account], |r| {
                Ok(Category {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    parent_id: r.get(2)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        Ok(result)
    }
    pub fn save_category(&mut self, account: &str, mut c: Category) -> Result<(), String> {
        valid_id(account)?;
        c.name = text(&c.name, 120, "Categoria", true)?;
        let new = c.id.is_empty();
        if new {
            c.id = id();
        }
        valid_id(&c.id)?;
        let tx = self
            .connection
            .try_transaction_scope(&format!("portfolio:{account}"))
            .map_err(crate::infrastructure::database::catalog_write_error)?;
        if !new
            && !tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND id=$2)",
                    params![account, c.id],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(error)?
        {
            return Err("Categoria não encontrada.".into());
        }
        if let Some(parent) = &c.parent_id {
            valid_id(parent)?;
            if parent==&c.id || !tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND id=$2 AND parent IS NULL)",params![account,parent],|r|r.get::<_,bool>(0)).map_err(error)? {return Err("Escolha uma categoria principal válida.".into());}
            let children: i64 = tx
                .query_row(
                    "SELECT count(*) FROM categories WHERE account=$1 AND parent=$2",
                    params![account, c.id],
                    |r| r.get(0),
                )
                .map_err(error)?;
            if children > 0 {
                return Err(
                    "Uma categoria com subcategorias não pode se tornar subcategoria.".into(),
                );
            }
        }
        // Moving a used subcategory would invalidate its products' category pairing.
        let old: Option<Option<String>> = tx
            .query_row(
                "SELECT parent FROM categories WHERE account=$1 AND id=$2",
                params![account, c.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if old.is_some_and(|p| p != c.parent_id) {
            let used:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM items WHERE account=$1 AND ((data::jsonb->>'category_id')=$2 OR (data::jsonb->>'subcategory_id')=$2))",params![account,c.id],|r|r.get(0)).map_err(error)?;
            if used {
                return Err("Reorganize os itens antes de mover esta categoria.".into());
            }
        }
        let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND COALESCE(parent,'')=COALESCE($2,'') AND lower(name)=lower($3) AND id<>$4)",params![account,c.parent_id,c.name,c.id],|r|r.get(0)).map_err(error)?;
        if duplicate {
            return Err("Já existe uma categoria com esse nome neste grupo.".into());
        }
        tx.execute("INSERT INTO categories VALUES($1,$2,$3,$4) ON CONFLICT(account,id) DO UPDATE SET name=excluded.name,parent=excluded.parent",params![account,c.id,c.name,c.parent_id]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn remove_category(&mut self, account: &str, id: &str) -> Result<(), String> {
        valid_id(account)?;
        valid_id(id)?;
        let tx = self
            .connection
            .try_transaction_scope(&format!("portfolio:{account}"))
            .map_err(crate::infrastructure::database::catalog_write_error)?;
        let used:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND parent=$2) OR EXISTS(SELECT 1 FROM items WHERE account=$1 AND ((data::jsonb->>'category_id')=$2 OR (data::jsonb->>'subcategory_id')=$2))",params![account,id],|r|r.get(0)).map_err(error)?;
        if used {
            return Err(
                "Remova ou mova os itens e subcategorias antes de excluir esta categoria.".into(),
            );
        }
        if tx
            .execute(
                "DELETE FROM categories WHERE account=$1 AND id=$2",
                params![account, id],
            )
            .map_err(error)?
            == 0
        {
            return Err("Categoria não encontrada.".into());
        }
        tx.commit().map_err(error)
    }
}
