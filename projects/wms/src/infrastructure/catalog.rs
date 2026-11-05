use super::*;
use numamatsu_catalog::items::StockProduct;
impl Repository {
    /// Maintain a stock projection; only the catalog may create a product identity.
    pub fn sync_catalog(&mut self, account: &str, products: &[StockProduct]) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        let mut rows = Vec::with_capacity(products.len());
        for p in products {
            if p.id.len() != 32
                || !p.id.bytes().all(|b| b.is_ascii_hexdigit())
                || !seen.insert(&p.id)
                || p.name.trim().is_empty()
                || p.name.chars().count() > 200
            {
                return Err("Referência de produto inválida no catálogo.".into());
            }
            let quantity = p
                .stock
                .unwrap_or(0)
                .checked_mul(1000)
                .filter(|v| *v >= 0 && *v <= 1_000_000_000_000)
                .ok_or_else(|| {
                    format!("Confira o saldo cadastrado no catálogo para {}.", p.name)
                })?;
            rows.push(
                serde_json::json!({"id":p.id,"name":p.name,"active":p.active,"quantity":quantity}),
            );
        }
        let json = serde_json::to_string(&rows).map_err(error)?;
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("WITH added AS (INSERT INTO wms_items(account,id,catalog_id,catalog_active,name,unit,quantity,threshold,order_quantity) SELECT $1,p.id,p.id,CASE WHEN p.active THEN 1 ELSE 0 END,p.name,'un',p.quantity,0,1000 FROM jsonb_to_recordset($2::text::jsonb) AS p(id text,name text,active boolean,quantity bigint) ON CONFLICT(account,id) DO NOTHING RETURNING account,id,quantity) INSERT INTO wms_movements(account,id,item_id,actor,delta,balance,reason,created) SELECT account,replace(gen_random_uuid()::text,'-',''),id,'catalog',quantity,quantity,'Saldo inicial do catálogo',$3 FROM added",params![account,json,now()]).map_err(error)?;
        tx.execute("UPDATE wms_items i SET name=p.name,catalog_id=i.id,catalog_active=CASE WHEN p.active THEN 1 ELSE 0 END,active=1,automatic=CASE WHEN p.active THEN i.automatic ELSE 0 END,version=i.version+1 FROM jsonb_to_recordset($2::text::jsonb) AS p(id text,name text,active boolean) WHERE i.account=$1 AND i.id=p.id AND (i.name IS DISTINCT FROM p.name OR i.catalog_id IS DISTINCT FROM i.id OR i.catalog_active IS DISTINCT FROM CASE WHEN p.active THEN 1 ELSE 0 END OR i.active<>1)",params![account,json]).map_err(error)?;
        tx.execute("UPDATE wms_items i SET active=0,catalog_active=0,automatic=0,version=version+1 WHERE i.account=$1 AND i.active=1 AND NOT EXISTS(SELECT 1 FROM jsonb_to_recordset($2::text::jsonb) AS p(id text) WHERE p.id=i.id)",params![account,json]).map_err(error)?;
        tx.execute("UPDATE wms_alerts a SET resolved=$2 WHERE a.account=$1 AND a.resolved IS NULL AND NOT EXISTS(SELECT 1 FROM wms_items i WHERE i.account=a.account AND i.id=a.item_id AND i.active=1 AND i.catalog_active=1 AND i.catalog_id=i.id AND i.quantity<i.threshold)",params![account,now()]).map_err(error)?;
        tx.execute("INSERT INTO wms_alerts(account,id,item_id,created) SELECT account,replace(gen_random_uuid()::text,'-',''),id,$2 FROM wms_items WHERE account=$1 AND active=1 AND catalog_active=1 AND catalog_id=id AND quantity<threshold ON CONFLICT(account,item_id) WHERE resolved IS NULL DO NOTHING",params![account,now()]).map_err(error)?;
        tx.commit().map_err(error)
    }
}
