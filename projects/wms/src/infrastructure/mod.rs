mod catalog;
mod cipher;
use crate::domain::*;
use numamatsu_storage::{params, Connection, OptionalExtension};
use rand::RngCore;
pub struct Repository {
    connection: Connection,
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn id() -> String {
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Stock storage: {e}");
    "Não foi possível concluir a operação de estoque.".into()
}
const ITEM:&str="SELECT i.id,i.name,i.unit,i.quantity,i.threshold,i.order_quantity,i.automatic,i.interval_minutes,i.version,(i.supplier<>''),COALESCE((SELECT r.status FROM wms_requests r WHERE r.account=i.account AND r.item_id=i.id ORDER BY r.created DESC,r.id DESC LIMIT 1),''),i.catalog_active FROM wms_items i";
fn item(r: &numamatsu_storage::Row) -> numamatsu_storage::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        name: r.get(1)?,
        unit: r.get(2)?,
        quantity: r.get(3)?,
        threshold: r.get(4)?,
        order_quantity: r.get(5)?,
        automatic: r.get(6)?,
        interval_minutes: r.get(7)?,
        version: r.get(8)?,
        configured: r.get(9)?,
        last_status: r.get(10)?,
        catalog_active: r.get(11)?,
    })
}
fn sync_alert(
    tx: &numamatsu_storage::Transaction<'_>,
    account: &str,
    item: &str,
) -> Result<(), String> {
    tx.execute("UPDATE wms_alerts SET resolved=$3 WHERE account=$1 AND item_id=$2 AND resolved IS NULL AND NOT EXISTS(SELECT 1 FROM wms_items WHERE account=$1 AND id=$2 AND active=1 AND catalog_active=1 AND catalog_id=id AND quantity<threshold)",params![account,item,now()]).map_err(error)?;
    tx.execute("INSERT INTO wms_alerts(account,id,item_id,created) SELECT $1,$2,$3,$4 WHERE EXISTS(SELECT 1 FROM wms_items WHERE account=$1 AND id=$3 AND active=1 AND catalog_active=1 AND catalog_id=id AND quantity<threshold) ON CONFLICT(account,item_id) WHERE resolved IS NULL DO NOTHING",params![account,id(),item,now()]).map_err(error)?;
    Ok(())
}
fn not_sending(
    tx: &numamatsu_storage::Transaction<'_>,
    account: &str,
    item: &str,
) -> Result<(), String> {
    let sending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM wms_requests WHERE account=$1 AND item_id=$2 AND status='sending')",params![account,item],|r|r.get(0)).map_err(error)?;
    if sending {
        return Err("Há um envio em andamento para este item. Aguarde a conclusão.".into());
    }
    Ok(())
}
impl Repository {
    pub fn configured() -> Result<Self, String> {
        let connection = Connection::configured_for("wms").map_err(error)?;
        static MIGRATED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            std::sync::OnceLock::new();
        let schema =
            std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap_or_else(|_| "numamatsu".into());
        let mut migrated = MIGRATED
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "Falha no controle de migrações de estoque.".to_owned())?;
        if migrated.contains(&schema) {
            return Ok(Self { connection });
        }
        let repo = Self::open(connection)?;
        migrated.insert(schema);
        Ok(repo)
    }
    fn open(mut connection: Connection) -> Result<Self, String> {
        let tx = connection.transaction().map_err(error)?;
        tx.execute_batch("SELECT pg_advisory_xact_lock(hashtext(current_schema() || 'wms_migrations')); CREATE TABLE IF NOT EXISTS wms_migrations(version BIGINT PRIMARY KEY,checksum TEXT NOT NULL)").map_err(error)?;
        let latest: i64 = tx
            .query_row(
                "SELECT COALESCE(max(version),0) FROM wms_migrations",
                params![],
                |r| r.get(0),
            )
            .map_err(error)?;
        if latest > 4 {
            return Err("Banco mais recente que esta aplicação. Atualize o servidor.".into());
        }
        for (version, sql) in [
            (1_i64, include_str!("001.sql")),
            (2_i64, include_str!("002.sql")),
            (3_i64, include_str!("003.sql")),
            (4_i64, include_str!("004.sql")),
        ] {
            let checksum = numamatsu_storage::checksum(sql);
            let stored: Option<String> = tx
                .query_row(
                    "SELECT checksum FROM wms_migrations WHERE version=$1",
                    params![version],
                    |r| r.get(0),
                )
                .optional()
                .map_err(error)?;
            if let Some(stored) = stored {
                if stored != checksum {
                    return Err("Migração de estoque incompatível.".into());
                }
            } else {
                tx.execute_batch(sql).map_err(error)?;
                tx.execute(
                    "INSERT INTO wms_migrations VALUES($1,$2)",
                    params![version, checksum],
                )
                .map_err(error)?;
            }
        }
        tx.commit().map_err(error)?;
        Ok(Self { connection })
    }
    pub fn overview(&self, account: &str, user: &str, search: &str) -> Result<Overview, String> {
        let mut stmt=self.connection.prepare(&format!("{ITEM} WHERE i.account=$1 AND i.active=1 AND position(lower($2) in lower(i.name))>0 ORDER BY lower(i.name),i.id LIMIT 500")).map_err(error)?;
        let items = stmt
            .query_map(params![account, search.trim()], item)
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let mut stmt=self.connection.prepare("SELECT r.id,i.name,r.status,r.automatic,r.created,r.http_status FROM wms_requests r JOIN wms_items i ON i.account=r.account AND i.id=r.item_id WHERE r.account=$1 ORDER BY r.created DESC,r.id DESC LIMIT 50").map_err(error)?;
        let attempts = stmt
            .query_map(params![account], |r| {
                Ok(Attempt {
                    id: r.get(0)?,
                    item_name: r.get(1)?,
                    status: r.get(2)?,
                    automatic: r.get(3)?,
                    created: r.get(4)?,
                    http_status: r.get(5)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let mut stmt=self.connection.prepare("SELECT i.name,m.delta,m.balance,m.reason,m.created FROM wms_movements m JOIN wms_items i ON i.account=m.account AND i.id=m.item_id WHERE m.account=$1 ORDER BY m.created DESC,m.id DESC LIMIT 50").map_err(error)?;
        let movements = stmt
            .query_map(params![account], |r| {
                Ok(Movement {
                    item_name: r.get(0)?,
                    delta: r.get(1)?,
                    balance: r.get(2)?,
                    reason: r.get(3)?,
                    created: r.get(4)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        Ok(Overview {
            items,
            alerts: self.alerts(account, user)?,
            attempts,
            movements,
        })
    }
    pub fn alerts(&self, account: &str, user: &str) -> Result<Vec<Alert>, String> {
        let mut stmt=self.connection.prepare("SELECT a.id,i.id,i.name,i.unit,i.quantity,i.threshold,NOT EXISTS(SELECT 1 FROM wms_alert_reads r WHERE r.account=a.account AND r.alert_id=a.id AND r.user_id=$2) FROM wms_alerts a JOIN wms_items i ON i.account=a.account AND i.id=a.item_id WHERE a.account=$1 AND a.resolved IS NULL AND i.active=1 AND i.catalog_active=1 AND i.catalog_id=i.id AND i.quantity<i.threshold ORDER BY a.created DESC,a.id LIMIT 500").map_err(error)?;
        stmt.query_map(params![account, user], |r| {
            Ok(Alert {
                id: r.get(0)?,
                item_id: r.get(1)?,
                name: r.get(2)?,
                unit: r.get(3)?,
                quantity: r.get(4)?,
                threshold: r.get(5)?,
                unread: r.get(6)?,
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)
    }
    pub fn read_alert(&self, account: &str, user: &str, alert: &str) -> Result<(), String> {
        self.connection.execute("INSERT INTO wms_alert_reads(account,alert_id,user_id) SELECT account,id,$3 FROM wms_alerts WHERE account=$1 AND id=$2 ON CONFLICT DO NOTHING",params![account,alert,user]).map_err(error)?;
        Ok(())
    }
    pub fn edit(&self, account: &str, id: &str) -> Result<Draft, String> {
        self.edit_inner(account, id)
    }
    fn edit_inner(&self, account: &str, id: &str) -> Result<Draft, String> {
        let i = self
            .connection
            .query_row(
                &format!("{ITEM} WHERE i.account=$1 AND i.id=$2 AND i.active=1"),
                params![account, id],
                item,
            )
            .map_err(error)?;
        let encrypted: String = self
            .connection
            .query_row(
                "SELECT supplier FROM wms_items WHERE account=$1 AND id=$2",
                params![account, id],
                |r| r.get(0),
            )
            .map_err(error)?;
        let supplier = if encrypted.is_empty() {
            None
        } else {
            Some(
                serde_json::from_str::<Supplier>(&cipher::open(
                    &format!("{account}:{id}"),
                    &encrypted,
                )?)
                .map_err(error)?,
            )
        };
        let (show_stock, share_stock): (bool, bool) = self
            .connection
            .query_row(
                "SELECT show_stock,share_stock FROM wms_items WHERE account=$1 AND id=$2",
                params![account, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(error)?;
        Ok(Draft {
            show_stock,
            share_stock,
            catalog_active: i.catalog_active,
            id: i.id,
            version: i.version,
            name: i.name,
            unit: i.unit,
            initial_quantity: display_quantity(i.quantity),
            threshold: display_quantity(i.threshold),
            order_quantity: display_quantity(i.order_quantity),
            supplier_url: supplier.as_ref().map(|s| s.url.clone()).unwrap_or_default(),
            headers_json: String::new(),
            body_json: supplier
                .map(|s| serde_json::to_string_pretty(&s.body).unwrap_or_default())
                .unwrap_or_else(|| Draft::default().body_json),
            automatic: i.automatic,
            interval_minutes: i.interval_minutes,
        })
    }
    pub fn save(&mut self, account: &str, _actor: &str, draft: Draft) -> Result<String, String> {
        if draft.id.is_empty() {
            return Err("Cadastre o produto no catálogo. O WMS não cria produtos.".into());
        }
        let id = draft.id.clone();
        let tx = self.connection.transaction().map_err(error)?;
        let (version,previous,name,catalog_active):(i64,String,String,bool)=tx.query_row("SELECT version,supplier,name,catalog_active FROM wms_items WHERE account=$1 AND id=$2 AND active=1 AND catalog_id=id FOR UPDATE",params![account,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(error)?;
        if version != draft.version {
            return Err("Este produto foi alterado. Feche e abra a configuração novamente.".into());
        }
        not_sending(&tx, account, &id)?;
        let mut draft = draft;
        draft.name = name;
        draft.initial_quantity = "0".into();
        let d = draft.validate()?;
        if d.automatic && !catalog_active {
            return Err("Ative o produto no catálogo antes de ligar o envio automático.".into());
        }
        let supplier = if d.supplier_url.is_empty() {
            String::new()
        } else {
            let saved_headers = if d.headers_json.trim().is_empty() && !previous.is_empty() {
                serde_json::from_str::<Supplier>(&cipher::open(
                    &format!("{account}:{id}"),
                    &previous,
                )?)
                .map_err(error)?
                .headers
            } else {
                headers(if d.headers_json.trim().is_empty() {
                    "{}"
                } else {
                    &d.headers_json
                })?
            };
            let supplier = Supplier {
                url: d.supplier_url,
                headers: saved_headers,
                body: serde_json::from_str(&d.body_json).map_err(error)?,
            };
            // Never silently replace a missing key when encrypted configurations already exist.
            let existing: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM wms_items WHERE supplier<>'')",
                    params![],
                    |r| r.get(0),
                )
                .map_err(error)?;
            cipher::seal(
                &format!("{account}:{id}"),
                &serde_json::to_string(&supplier).map_err(error)?,
                !existing,
            )?
        };
        let threshold = quantity(&d.threshold)?;
        let order = quantity(&d.order_quantity)?;
        tx.execute("UPDATE wms_items SET unit=$3,threshold=$4,order_quantity=$5,supplier=$6,automatic=$7,interval_minutes=$8,next_due=$9,version=version+1 WHERE account=$1 AND id=$2",params![account,id,d.unit,threshold,order,supplier,d.automatic,d.interval_minutes,now()+i64::from(d.interval_minutes)*60]).map_err(error)?;
        tx.execute(
            "UPDATE wms_items SET show_stock=$3,share_stock=$4 WHERE account=$1 AND id=$2",
            params![account, id, d.show_stock, d.share_stock],
        )
        .map_err(error)?;
        sync_alert(&tx, account, &id)?;
        tx.commit().map_err(error)?;
        Ok(id)
    }
    pub fn adjust(
        &mut self,
        account: &str,
        actor: &str,
        id: &str,
        amount: &str,
        withdraw: bool,
        reason: &str,
    ) -> Result<(), String> {
        let q = quantity(amount)?;
        let reason = reason.trim();
        if q == 0 || reason.is_empty() || reason.chars().count() > 240 {
            return Err(
                "Informe uma quantidade maior que zero e o motivo (até 240 caracteres).".into(),
            );
        }
        let tx = self.connection.transaction().map_err(error)?;
        let balance: i64 = tx
            .query_row(
                "SELECT quantity FROM wms_items WHERE account=$1 AND id=$2 AND active=1 FOR UPDATE",
                params![account, id],
                |r| r.get(0),
            )
            .map_err(error)?;
        let delta = if withdraw { -q } else { q };
        let next = balance
            .checked_add(delta)
            .filter(|v| *v >= 0 && *v <= 1_000_000_000_000)
            .ok_or("Quantidade insuficiente ou saldo acima do permitido.")?;
        tx.execute(
            "UPDATE wms_items SET quantity=$3,version=version+1 WHERE account=$1 AND id=$2",
            params![account, id, next],
        )
        .map_err(error)?;
        tx.execute(
            "INSERT INTO wms_movements VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
            params![account, self::id(), id, actor, delta, next, reason, now()],
        )
        .map_err(error)?;
        sync_alert(&tx, account, id)?;
        tx.commit().map_err(error)
    }
    pub fn remove(&mut self, _account: &str, _id: &str) -> Result<(), String> {
        Err("Exclua o produto no catálogo. O histórico de estoque será preservado.".into())
    }
    pub fn automation(&mut self, account: &str, id: &str, enabled: bool) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        let (supplier,interval):(String,i64)=tx.query_row("SELECT supplier,interval_minutes,catalog_active FROM wms_items WHERE account=$1 AND id=$2 AND active=1 FOR UPDATE",params![account,id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(error)?;
        if enabled && supplier.is_empty() {
            return Err(
                "Configure o POST do fornecedor antes de ativar o envio automático.".into(),
            );
        }
        tx.execute("UPDATE wms_items SET automatic=$3,next_due=$4,version=version+1 WHERE account=$1 AND id=$2",params![account,id,enabled,now()+interval*60]).map_err(error)?;
        tx.commit().map_err(error)
    }
}

pub struct Dispatch {
    pub account: String,
    pub item: Item,
    pub request_id: String,
    pub supplier: Supplier,
}
impl Repository {
    pub fn due(&self) -> Result<Vec<(String, String)>, String> {
        let mut stmt=self.connection.prepare("SELECT account,id FROM wms_items WHERE active=1 AND catalog_active=1 AND catalog_id=id AND automatic=1 AND quantity<threshold AND next_due<=$1 ORDER BY next_due,account,id LIMIT 100").map_err(error)?;
        stmt.query_map(params![now()], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)
    }
    pub fn defer(&self, account: &str, id: &str) -> Result<(), String> {
        self.connection
            .execute(
                "UPDATE wms_items SET next_due=$3 WHERE account=$1 AND id=$2 AND next_due<=$4",
                params![account, id, now() + 60, now()],
            )
            .map_err(error)?;
        Ok(())
    }
    pub fn claim(&mut self, account: &str, id: &str, automatic: bool) -> Result<Dispatch, String> {
        let tx = self.connection.transaction().map_err(error)?;
        let (supplier,next_due):(String,i64)=tx.query_row("SELECT supplier,next_due FROM wms_items WHERE account=$1 AND id=$2 AND active=1 FOR UPDATE",params![account,id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(error)?;
        let i = tx
            .query_row(
                &format!("{ITEM} WHERE i.account=$1 AND i.id=$2 AND i.active=1"),
                params![account, id],
                item,
            )
            .map_err(error)?;
        if !i.catalog_active || i.quantity >= i.threshold {
            return Err("O item não está abaixo do limite de reposição.".into());
        }
        if automatic && (!i.automatic || next_due > now()) {
            return Err("O próximo envio automático ainda não está disponível.".into());
        }
        if supplier.is_empty() {
            return Err("Configure o POST do fornecedor para solicitar a compra.".into());
        }
        not_sending(&tx, account, id)?;
        let supplier: Supplier =
            serde_json::from_str(&cipher::open(&format!("{account}:{id}"), &supplier)?)
                .map_err(error)?;
        let request_id = self::id();
        tx.execute("INSERT INTO wms_requests(account,id,item_id,automatic,status,created) VALUES($1,$2,$3,$4,'sending',$5)",params![account,request_id,id,automatic,now()]).map_err(error)?;
        tx.execute(
            "UPDATE wms_items SET next_due=$3 WHERE account=$1 AND id=$2",
            params![account, id, now() + i64::from(i.interval_minutes) * 60],
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(Dispatch {
            account: account.into(),
            item: i,
            request_id,
            supplier,
        })
    }
    pub fn balances(
        &self,
        account: &str,
    ) -> Result<std::collections::BTreeMap<String, i64>, String> {
        let mut query=self.connection.prepare("SELECT id,quantity FROM wms_items WHERE account=$1 AND active=1 AND catalog_active=1 AND catalog_id=id").map_err(error)?;
        query
            .query_map(params![account], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(error)?
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()
            .map_err(error)
    }
    pub fn balances_for(
        &self,
        account: &str,
        ids: &[String],
        attendant: bool,
    ) -> Result<std::collections::BTreeMap<String, i64>, String> {
        let ids = serde_json::to_string(ids).map_err(error)?;
        let mut query=self.connection.prepare("SELECT id,quantity FROM wms_items WHERE account=$1 AND active=1 AND catalog_active=1 AND catalog_id=id AND show_stock=1 AND ($3::bigint=0 OR share_stock=1) AND id IN(SELECT jsonb_array_elements_text($2::text::jsonb))").map_err(error)?;
        query
            .query_map(params![account, ids, attendant], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(error)?
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()
            .map_err(error)
    }
    pub fn can_dispatch(
        &self,
        account: &str,
        item_id: &str,
        request: &str,
    ) -> Result<bool, String> {
        self.connection.query_row("SELECT EXISTS(SELECT 1 FROM wms_items i JOIN wms_requests r ON r.account=i.account AND r.item_id=i.id WHERE i.account=$1 AND i.id=$2 AND r.id=$3 AND r.status='sending' AND i.active=1 AND i.catalog_active=1 AND i.catalog_id=i.id AND i.quantity<i.threshold AND (r.automatic=0 OR i.automatic=1))",params![account,item_id,request],|r|r.get(0)).map_err(error)
    }
    pub fn finish(
        &mut self,
        account: &str,
        request: &str,
        status: &str,
        http_status: Option<u16>,
    ) -> Result<(), String> {
        if !["succeeded", "failed", "uncertain", "cancelled"].contains(&status) {
            return Err("Resultado de envio inválido.".into());
        }
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("UPDATE wms_requests SET status=$3,http_status=$4,finished=$5 WHERE account=$1 AND id=$2 AND status='sending'",params![account,request,status,http_status.map(i64::from),now()]).map_err(error)?;
        if status == "uncertain" {
            tx.execute("UPDATE wms_items SET automatic=0,version=version+1 WHERE account=$1 AND id=(SELECT item_id FROM wms_requests WHERE account=$1 AND id=$2)",params![account,request]).map_err(error)?;
        }
        tx.commit().map_err(error)
    }
    pub fn recover_stale(&mut self) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("UPDATE wms_items i SET automatic=0,version=version+1 WHERE EXISTS(SELECT 1 FROM wms_requests r WHERE r.account=i.account AND r.item_id=i.id AND r.status='sending' AND r.created<$1)",params![now()-300]).map_err(error)?;
        tx.execute("UPDATE wms_requests SET status='uncertain',finished=$1 WHERE status='sending' AND created<$2",params![now(),now()-300]).map_err(error)?;
        tx.commit().map_err(error)
    }
}
#[cfg(test)]
mod tests;
