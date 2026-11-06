use super::{normalize, Domain};
use crate::infrastructure::database::{error, id, Repository};
use numamatsu_storage::{params, OptionalExtension};
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
impl Repository {
    pub fn domains(&self, a: &str) -> Result<Vec<Domain>, String> {
        self.connection.prepare("SELECT host,token,verified_at,checked_at FROM portfolio_domains WHERE account=$1 ORDER BY created,host").map_err(error)?.query_map(params![a],|r|Ok(Domain{host:r.get(0)?,token:r.get(1)?,verified_at:r.get(2)?,checked_at:r.get(3)?})).map_err(error)?.collect::<Result<_,_>>().map_err(error)
    }
    pub fn add_domain(&mut self, a: &str, host: &str) -> Result<(), String> {
        let host = normalize(host)?;
        let tx = self.connection.transaction().map_err(error)?;
        tx.query_row(
            "SELECT id FROM core_accounts WHERE id=$1 FOR UPDATE",
            params![a],
            |r| r.get::<_, String>(0),
        )
        .map_err(error)?;
        let limit:i64=tx.query_row("SELECT v.max_domains FROM core_subscriptions s JOIN core_plan_versions v ON v.plan_key=s.plan_key WHERE s.account_id=$1 AND v.version=(SELECT max(version) FROM core_plan_versions WHERE plan_key=s.plan_key)",params![a],|r|r.get(0)).map_err(error)?;
        let count: i64 = tx
            .query_row(
                "SELECT count(*) FROM portfolio_domains WHERE account=$1",
                params![a],
                |r| r.get(0),
            )
            .map_err(error)?;
        if count >= limit {
            return Err(
                "Seu plano não permite adicionar mais domínios. Consulte os planos disponíveis."
                    .into(),
            );
        }
        tx.execute(
            "INSERT INTO portfolio_domains(host,account,token,created) VALUES($1,$2,$3,$4)",
            params![host, a, format!("numamatsu-{}{}", id(), id()), now()],
        )
        .map_err(|_| {
            "Este domínio já está cadastrado. Remova o vínculo anterior antes de conectá-lo."
                .to_string()
        })?;
        tx.execute("UPDATE core_usage SET domains=(SELECT count(*) FROM portfolio_domains WHERE account=$1) WHERE account_id=$1",params![a]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn remove_domain(&mut self, a: &str, host: &str) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.query_row(
            "SELECT id FROM core_accounts WHERE id=$1 FOR UPDATE",
            params![a],
            |r| r.get::<_, String>(0),
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM portfolio_domains WHERE account=$1 AND host=$2",
            params![a, host],
        )
        .map_err(error)?;
        tx.execute("UPDATE core_usage SET domains=(SELECT count(*) FROM portfolio_domains WHERE account=$1) WHERE account_id=$1",params![a]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn verify_domain(
        &self,
        a: &str,
        host: &str,
        token: &str,
        valid: bool,
    ) -> Result<(), String> {
        self.connection.execute("UPDATE portfolio_domains SET verified_at=CASE WHEN $4::bigint=1 THEN $5::bigint ELSE 0 END,checked_at=$5 WHERE account=$1 AND host=$2 AND token=$3",params![a,host,token,valid,now()]).map_err(error)?;
        Ok(())
    }
    pub fn domain_slug(&self, host: &str) -> Result<Option<(String, String)>, String> {
        self.connection.query_row("SELECT d.account,s.slug FROM portfolio_domains d JOIN settings s ON s.account=d.account JOIN core_accounts a ON a.id=d.account JOIN core_subscriptions sub ON sub.account_id=d.account JOIN core_plan_versions v ON v.plan_key=sub.plan_key WHERE d.host=$1 AND d.verified_at>0 AND d.checked_at>$2 AND a.active=1 AND v.version=(SELECT max(version) FROM core_plan_versions WHERE plan_key=sub.plan_key) AND v.max_domains>0 AND (SELECT count(*) FROM portfolio_domains WHERE account=d.account)<=v.max_domains",params![host,now()-86400],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(error)
    }
    pub fn domain_checks(&self) -> Result<Vec<(String, String, String)>, String> {
        self.connection.prepare("SELECT account,host,token FROM portfolio_domains WHERE verified_at>0 AND checked_at<$1 ORDER BY checked_at LIMIT 30").map_err(error)?.query_map(params![now()-21600],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(error)?.collect::<Result<_,_>>().map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Repository {
        let connection = numamatsu_storage::test_connection("domains").unwrap();
        connection.execute_batch("CREATE TABLE core_accounts(id TEXT PRIMARY KEY,active BIGINT DEFAULT 1);CREATE TABLE core_subscriptions(account_id TEXT,plan_key TEXT);CREATE TABLE core_plan_versions(plan_key TEXT,version BIGINT,max_domains BIGINT);CREATE TABLE core_usage(account_id TEXT,domains BIGINT DEFAULT 0);CREATE TABLE settings(account TEXT,slug TEXT);INSERT INTO core_accounts(id) VALUES('a'),('b');INSERT INTO core_subscriptions VALUES('a','paid'),('b','paid');INSERT INTO core_plan_versions VALUES('paid',1,1);INSERT INTO core_usage(account_id) VALUES('a'),('b');INSERT INTO settings VALUES('a','loja-a'),('b','loja-b');").unwrap();
        connection
            .execute_batch(include_str!(
                "../infrastructure/migrations/postgres/008.sql"
            ))
            .unwrap();
        Repository {
            connection,
            root: std::env::temp_dir(),
        }
    }
    #[test]
    fn domains_are_unique_tenant_scoped_quota_checked_and_verified() {
        let mut r = fixture();
        r.add_domain("a", "www.loja.com.br").unwrap();
        assert!(r.add_domain("a", "outro.loja.com.br").is_err());
        assert!(r.add_domain("b", "www.loja.com.br").is_err());
        assert!(r.domains("b").unwrap().is_empty());
        assert!(r.domain_slug("www.loja.com.br").unwrap().is_none());
        let d = r.domains("a").unwrap().pop().unwrap();
        r.verify_domain("b", &d.host, &d.token, true).unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.verify_domain("a", &d.host, "wrong", true).unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.verify_domain("a", &d.host, &d.token, true).unwrap();
        assert_eq!(
            r.domain_slug(&d.host).unwrap(),
            Some(("a".into(), "loja-a".into()))
        );
        r.connection
            .execute("UPDATE core_accounts SET active=0 WHERE id='a'", params![])
            .unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.connection
            .execute("UPDATE core_accounts SET active=1 WHERE id='a'", params![])
            .unwrap();
        r.connection
            .execute(
                "INSERT INTO core_plan_versions VALUES('paid',2,0)",
                params![],
            )
            .unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.connection
            .execute("DELETE FROM core_plan_versions WHERE version=2", params![])
            .unwrap();
        r.connection
            .execute("UPDATE portfolio_domains SET checked_at=0", params![])
            .unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.verify_domain("a", &d.host, &d.token, false).unwrap();
        assert!(r.domain_slug(&d.host).unwrap().is_none());
        r.remove_domain("b", &d.host).unwrap();
        assert_eq!(r.domains("a").unwrap().len(), 1);
        r.remove_domain("a", &d.host).unwrap();
        assert_eq!(
            r.connection
                .query_row(
                    "SELECT domains FROM core_usage WHERE account_id='a'",
                    params![],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            0
        );
        r.add_domain("b", &d.host).unwrap();
        assert_ne!(r.domains("b").unwrap()[0].token, d.token);
    }
    #[test]
    fn concurrent_requests_cannot_exceed_quota() {
        let r = fixture();
        let schema: String = r
            .connection
            .query_row("SELECT current_schema()", params![], |r| r.get(0))
            .unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|i| {
                let schema = schema.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let mut r = Repository {
                        connection: numamatsu_storage::Connection::in_schema(&schema).unwrap(),
                        root: std::env::temp_dir(),
                    };
                    barrier.wait();
                    r.add_domain("a", &format!("shop{i}.loja.com")).is_ok()
                })
            })
            .collect();
        assert_eq!(
            handles
                .into_iter()
                .map(|h| h.join().unwrap())
                .filter(|ok| *ok)
                .count(),
            1
        );
    }
}
