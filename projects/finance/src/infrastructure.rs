use crate::domain::*;
use numamatsu_storage::{params, Connection, OptionalExtension};
use rand::RngCore;
use std::collections::BTreeMap;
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
    let mut b = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b.iter().map(|v| format!("{v:02x}")).collect()
}
fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Finance storage: {e}");
    "Não foi possível concluir a operação financeira.".into()
}
impl Repository {
    pub fn configured() -> Result<Self, String> {
        let connection = Connection::configured_for("finance").map_err(error)?;
        static MIGRATED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            std::sync::OnceLock::new();
        let schema =
            std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap_or_else(|_| "numamatsu".into());
        let mut migrated = MIGRATED
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "Financeiro indisponível.")?;
        let mut repo = Self { connection };
        if !migrated.contains(&schema) {
            repo.migrate()?;
            migrated.insert(schema);
        }
        Ok(repo)
    }
    fn migrate(&mut self) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS finance_migrations(version BIGINT PRIMARY KEY,checksum TEXT NOT NULL)").map_err(error)?;
        let latest: i64 = tx
            .query_row(
                "SELECT COALESCE(max(version),0) FROM finance_migrations",
                params![],
                |r| r.get(0),
            )
            .map_err(error)?;
        if latest > 4 {
            return Err("Banco mais recente que esta aplicação. Atualize o servidor.".into());
        }
        for (version, sql) in [
            (1i64, include_str!("001.sql")),
            (2, include_str!("002.sql")),
            (3, include_str!("003.sql")),
            (4, include_str!("004.sql")),
        ] {
            let checksum = numamatsu_storage::checksum(sql);
            let stored: Option<String> = tx
                .query_row(
                    "SELECT checksum FROM finance_migrations WHERE version=$1",
                    params![version],
                    |r| r.get(0),
                )
                .optional()
                .map_err(error)?;
            match stored {
                None => {
                    tx.execute_batch(sql).map_err(error)?;
                    tx.execute(
                        "INSERT INTO finance_migrations VALUES($1,$2)",
                        params![version, checksum],
                    )
                    .map_err(error)?;
                }
                Some(v) if v != checksum => return Err("Migração financeira alterada.".into()),
                _ => {}
            }
        }
        tx.commit().map_err(error)
    }
    pub fn prices(&self, a: &str) -> Result<BTreeMap<String, Price>, String> {
        let mut q=self.connection.prepare("SELECT item_id,cents,discount_bps,show_price,share_price FROM finance_prices WHERE account=$1").map_err(error)?;
        q.query_map(params![a], |r| {
            let p = Price {
                id: r.get(0)?,
                cents: r.get(1)?,
                discount_bps: r.get(2)?,
                show_price: r.get(3)?,
                share_price: r.get(4)?,
            };
            Ok((p.id.clone(), p))
        })
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)
    }
    pub fn price(&self, a: &str, item: &str) -> Result<Option<Price>, String> {
        self.connection.query_row("SELECT item_id,cents,discount_bps,show_price,share_price FROM finance_prices WHERE account=$1 AND item_id=$2",params![a,item],|r|Ok(Price{id:r.get(0)?,cents:r.get(1)?,discount_bps:r.get(2)?,show_price:r.get(3)?,share_price:r.get(4)?})).optional().map_err(error)
    }
    pub fn prices_for(&self, a: &str, ids: &[String]) -> Result<BTreeMap<String, Price>, String> {
        let ids = serde_json::to_string(ids).map_err(error)?;
        self.connection.prepare("SELECT item_id,cents,discount_bps,show_price,share_price FROM finance_prices WHERE account=$1 AND item_id IN(SELECT jsonb_array_elements_text($2::text::jsonb))").map_err(error)?.query_map(params![a,ids],|r|{let p=Price{id:r.get(0)?,cents:r.get(1)?,discount_bps:r.get(2)?,show_price:r.get(3)?,share_price:r.get(4)?};Ok((p.id.clone(),p))}).map_err(error)?.collect::<Result<_,_>>().map_err(error)
    }
    pub fn save_price(&mut self, a: &str, p: &Price) -> Result<(), String> {
        p.validate()?;
        self.connection.execute("INSERT INTO finance_prices VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(account,item_id) DO UPDATE SET cents=excluded.cents,discount_bps=excluded.discount_bps,show_price=excluded.show_price,share_price=excluded.share_price",params![a,p.id,p.cents,p.discount_bps,p.show_price,p.share_price]).map_err(error)?;
        Ok(())
    }
    /// Price and discount are snapshotted under the same transaction as the order.
    /// A capability token makes retries idempotent; the buyer never supplies an amount.
    pub fn create_order(
        &mut self,
        a: &str,
        token: &str,
        item: &str,
        name: &str,
        kind: &str,
        buyer: &str,
    ) -> Result<Payment, String> {
        if token.len() != 32 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Compra inválida.".into());
        }
        let tx = self.connection.transaction().map_err(error)?;
        tx.lock_scope(&format!("inter:{a}")).map_err(error)?;
        let mode: Option<String> = tx
            .query_row(
                "SELECT checkout_mode FROM finance_inter_connections WHERE account=$1",
                params![a],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        if mode.as_deref() == Some("production") {
            return Err("O modo de pagamento mudou. Recarregue a compra.".into());
        }
        let p=tx.query_row("SELECT cents,discount_bps FROM finance_prices WHERE account=$1 AND item_id=$2 FOR SHARE",params![a,item],|r|Ok(Price{cents:r.get(0)?,discount_bps:r.get(1)?,..Price::default()})).optional().map_err(error)?.ok_or("Preço não cadastrado.")?;
        if p.total() <= 0 {
            return Err("Este item ainda não está disponível para compra.".into());
        }
        let recent: i64 = tx
            .query_row(
                "SELECT count(*) FROM finance_orders WHERE account=$1 AND created>$2",
                params![a, now() - 3600],
                |r| r.get(0),
            )
            .map_err(error)?;
        if recent >= 1000 {
            return Err("Muitas solicitações. Tente novamente mais tarde.".into());
        }
        tx.execute("INSERT INTO finance_orders(account,id,item_id,name,kind,buyer,amount,discount,status,created,expires) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'pending',$9,$10) ON CONFLICT(account,id) DO NOTHING",params![a,token,item,name,kind,buyer,p.total(),p.cents-p.total(),now(),now()+1800]).map_err(error)?;
        let (amount,saved_name,expires,saved_item,saved_buyer,state):(i64,String,i64,String,String,String)=tx.query_row("SELECT amount,name,expires,item_id,buyer,status FROM finance_orders WHERE account=$1 AND id=$2",params![a,token],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(error)?;
        if saved_item != item || saved_buyer != buyer || expires < now() || state != "pending" {
            return Err("Esta compra expirou. Comece novamente.".into());
        }
        let mut result = Simulator.create(token, amount, &saved_name, expires)?;
        result.kind = kind.into();
        tx.commit().map_err(error)?;
        Ok(result)
    }
    pub fn confirm_simulation(&mut self, a: &str, token: &str, item: &str) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM finance_orders WHERE account=$1 AND id=$2 AND item_id=$3 AND payment_mode='test' AND (status='simulated_paid' OR (status='pending' AND expires>$4)))",params![a,token,item,now()],|r|r.get(0)).map_err(error)?;
        if !exists {
            return Err("Esta compra expirou. Comece novamente.".into());
        }
        tx.execute("UPDATE finance_orders SET status='simulated_paid',paid_at=$4 WHERE account=$1 AND id=$2 AND item_id=$3 AND status='pending' AND payment_mode='test'",params![a,token,item,now()]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn report(&self, a: &str, days: u32) -> Result<Report, String> {
        let production = self
            .connection
            .query_row(
                "SELECT checkout_mode='production' FROM finance_inter_connections WHERE account=$1",
                params![a],
                |r| r.get::<_, bool>(0),
            )
            .optional()
            .map_err(error)?
            .unwrap_or(false);
        self.report_dataset(a, days, production)
    }
    pub fn report_dataset(&self, a: &str, days: u32, production: bool) -> Result<Report, String> {
        if ![7, 30, 90, 365].contains(&days) {
            return Err("Período inválido.".into());
        }
        let paid_status = if production { "paid" } else { "simulated_paid" };
        let dataset = if production { "production" } else { "test" };
        let start = now() - i64::from(days) * 86400;
        let (count,revenue,discounts):(i64,i64,i64)=self.connection.query_row(&format!("SELECT count(*),COALESCE(sum(amount),0)::bigint,COALESCE(sum(discount),0)::bigint FROM finance_orders WHERE account=$1 AND status='{paid_status}' AND payment_mode='{dataset}' AND paid_at>=$2"),params![a,start],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(error)?;
        let previous_revenue:i64=self.connection.query_row(&format!("SELECT COALESCE(sum(amount),0)::bigint FROM finance_orders WHERE account=$1 AND status='{paid_status}' AND payment_mode='{dataset}' AND paid_at>=$2 AND paid_at<$3"),params![a,start-i64::from(days)*86400,start],|r|r.get(0)).map_err(error)?;
        let mut q=self.connection.prepare(&format!("SELECT item_id,(array_agg(name ORDER BY paid_at DESC))[1],count(*),sum(amount)::bigint FROM finance_orders WHERE account=$1 AND status='{paid_status}' AND payment_mode='{dataset}' AND paid_at>=$2 GROUP BY item_id ORDER BY count(*) DESC,sum(amount) DESC,item_id")).map_err(error)?;
        let ranking = q
            .query_map(params![a, start], |r| {
                Ok(Metric {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    count: r.get(2)?,
                    revenue: r.get(3)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let mut q=self.connection.prepare(&format!("SELECT to_char(min(to_timestamp(paid_at)) AT TIME ZONE 'America/Sao_Paulo','DD/MM'),count(*),sum(amount)::bigint,min(paid_at) FROM finance_orders WHERE account=$1 AND status='{paid_status}' AND payment_mode='{dataset}' AND paid_at>=$2 GROUP BY (to_timestamp(paid_at) AT TIME ZONE 'America/Sao_Paulo')::date ORDER BY min(paid_at)")).map_err(error)?;
        let daily = q
            .query_map(params![a, start], |r| {
                Ok(Metric {
                    id: r.get(0)?,
                    name: r.get(0)?,
                    count: r.get(1)?,
                    revenue: r.get(2)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let mut q=self.connection.prepare(&format!("SELECT id,item_id,name,kind,buyer,amount,discount,paid_at FROM finance_orders WHERE account=$1 AND status='{paid_status}' AND payment_mode='{dataset}' AND paid_at>=$2 ORDER BY paid_at DESC,id LIMIT 100")).map_err(error)?;
        let sales = q
            .query_map(params![a, start], |r| {
                Ok(Sale {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    name: r.get(2)?,
                    kind: r.get(3)?,
                    buyer: r.get(4)?,
                    amount: r.get(5)?,
                    discount: r.get(6)?,
                    created: r.get(7)?,
                })
            })
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let mut insights = Vec::new();
        if count == 0 {
            insights.push("Você ainda não tem vendas neste período.".into());
        } else {
            if let Some(top) = ranking.first() {
                insights.push(format!(
                    "{} lidera as vendas, com {} compras e {} em receita.",
                    top.name,
                    top.count,
                    money(top.revenue)
                ));
            }
            if let Some(low) = ranking.last().filter(|_| ranking.len() > 1) {
                insights.push(format!("{} teve menos vendas entre os itens vendidos: {}. Revise sua apresentação e divulgação.",low.name,low.count));
            }
            insights.push(format!(
                "O valor médio de cada venda foi {}.",
                money(revenue / count)
            ));
            if previous_revenue > 0 {
                insights.push(format!(
                    "A receita variou {}% em relação ao período anterior.",
                    (revenue - previous_revenue) * 100 / previous_revenue
                ));
            }
            if discounts > 0 {
                insights.push(format!(
                    "Você concedeu {} em descontos neste período.",
                    money(discounts)
                ));
            }
        }
        Ok(Report {
            production,
            count,
            revenue,
            discounts,
            previous_revenue,
            ranking,
            daily,
            sales,
            insights,
        })
    }
}
pub struct Simulator;
impl PaymentGateway for Simulator {
    fn create(
        &self,
        token: &str,
        amount: i64,
        name: &str,
        expires: i64,
    ) -> Result<Payment, String> {
        let code = format!("SIMULACAO-PIX-SEM-VALOR-{token}-{amount}");
        let qr = qrcode::QrCode::new(code.as_bytes())
            .map_err(error)?
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(240, 240)
            .build();
        let uri = format!(
            "data:image/svg+xml,{}",
            qr.bytes().map(|b| format!("%{b:02X}")).collect::<String>()
        );
        Ok(Payment {
            kind: String::new(),
            mode: crate::inter::PaymentMode::Test,
            paid: false,
            state: "active".into(),
            token: token.into(),
            code,
            qr: uri,
            amount,
            name: name.into(),
            expires,
        })
    }
}
#[cfg(test)]
impl Repository {
    pub(crate) fn in_test_schema(schema: &str) -> Self {
        Self {
            connection: numamatsu_storage::Connection::in_schema(schema).unwrap(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_prices_migrate_once_without_overwriting_financial_edits() {
        let mut r = Repository {
            connection: numamatsu_storage::test_connection("finance_legacy").unwrap(),
        };
        r.connection.execute_batch("CREATE TABLE items(account TEXT,id TEXT,data TEXT); CREATE TABLE settings(account TEXT,data TEXT); INSERT INTO settings VALUES('company','{\"hide_price\":false}');").unwrap();
        let item = "b".repeat(32);
        r.connection
            .execute(
                "INSERT INTO items VALUES('company',$1,$2)",
                params![item, r#"{"price":4567,"name":"Produto"}"#],
            )
            .unwrap();
        r.migrate().unwrap();
        assert_eq!(r.prices("company").unwrap()[&item].cents, 4567);
        assert!(r.prices("company").unwrap()[&item].show_price);
        assert!(!r.prices("company").unwrap()[&item].share_price);
        let raw: String = r
            .connection
            .query_row("SELECT data FROM items", params![], |r| r.get(0))
            .unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&raw)
            .unwrap()
            .get("price")
            .is_none());
        r.save_price(
            "company",
            &Price {
                id: item.clone(),
                cents: 999,
                ..Price::default()
            },
        )
        .unwrap();
        r.migrate().unwrap();
        assert_eq!(r.prices("company").unwrap()[&item].cents, 999);
    }
    #[test]
    fn orders_are_isolated_idempotent_and_snapshotted() {
        let mut r = Repository {
            connection: numamatsu_storage::test_connection("finance").unwrap(),
        };
        r.migrate().unwrap();
        let product = "a".repeat(32);
        let token = id();
        r.save_price(
            "tenant-a",
            &Price {
                id: product.clone(),
                cents: 10000,
                discount_bps: 1000,
                show_price: true,
                share_price: false,
            },
        )
        .unwrap();
        assert!(r
            .create_order("tenant-b", &token, &product, "Produto", "product", "Maria")
            .is_err());
        let p = r
            .create_order("tenant-a", &token, &product, "Produto", "product", "Maria")
            .unwrap();
        assert_eq!(p.amount, 9000);
        assert!(p.code.starts_with("SIMULACAO"));
        r.save_price(
            "tenant-a",
            &Price {
                id: product.clone(),
                cents: 20000,
                ..Price::default()
            },
        )
        .unwrap();
        assert_eq!(
            r.create_order("tenant-a", &token, &product, "Produto", "product", "Maria")
                .unwrap()
                .amount,
            9000
        );
        assert_eq!(r.report("tenant-a", 30).unwrap().count, 0);
        assert!(r.confirm_simulation("tenant-b", &token, &product).is_err());
        r.confirm_simulation("tenant-a", &token, &product).unwrap();
        r.confirm_simulation("tenant-a", &token, &product).unwrap();
        let report = r.report("tenant-a", 30).unwrap();
        assert_eq!(
            (report.count, report.revenue, report.discounts),
            (1, 9000, 1000)
        );
        assert_eq!(r.report("tenant-b", 30).unwrap().count, 0);
        let expired = id();
        r.create_order(
            "tenant-a", &expired, &product, "Produto", "product", "Maria",
        )
        .unwrap();
        r.connection
            .execute(
                "UPDATE finance_orders SET expires=0 WHERE id=$1",
                params![expired],
            )
            .unwrap();
        assert!(r
            .confirm_simulation("tenant-a", &expired, &product)
            .is_err());
    }
    #[test]
    fn a_newer_finance_schema_is_rejected() {
        let mut r = Repository {
            connection: numamatsu_storage::test_connection("finance_future").unwrap(),
        };
        r.migrate().unwrap();
        r.connection
            .execute(
                "INSERT INTO finance_migrations VALUES(999,'future')",
                params![],
            )
            .unwrap();
        assert!(r.migrate().is_err());
    }
}
