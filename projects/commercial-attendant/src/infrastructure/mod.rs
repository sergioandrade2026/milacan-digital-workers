pub mod context;
pub mod delivery;
pub mod integration;
pub mod meta;
use crate::domain::{Event, Overview, Settings};
use numamatsu_storage::{params, Connection, OptionalExtension};

use sha2::{Digest, Sha256};
pub struct Repository {
    connection: Connection,
}
fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Attendant storage: {e}");
    "Não foi possível concluir a operação do Atendente Comercial.".into()
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
impl Repository {
    pub fn configured() -> Result<Self, String> {
        let connection = Connection::configured_for("commercial-attendant").map_err(error)?;
        static MIGRATED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            std::sync::OnceLock::new();
        let schema =
            std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap_or_else(|_| "numamatsu".into());
        let mut migrated = MIGRATED
            .get_or_init(Default::default)
            .lock()
            .map_err(|_| "Falha no controle de migrações.")?;
        if migrated.contains(&schema) {
            return Ok(Self { connection });
        }
        let repo = Self::open(connection)?;
        migrated.insert(schema);
        Ok(repo)
    }
    fn open(mut connection: Connection) -> Result<Self, String> {
        let tx = connection.transaction().map_err(error)?;
        tx.execute_batch(
            "SELECT pg_advisory_xact_lock(hashtext(current_schema() || 'attendant_migrations'))",
        )
        .map_err(error)?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS attendant_migrations(version BIGINT PRIMARY KEY, checksum TEXT NOT NULL)").map_err(error)?;
        let latest: i64 = tx
            .query_row(
                "SELECT COALESCE(max(version),0) FROM attendant_migrations",
                params![],
                |r| r.get(0),
            )
            .map_err(error)?;
        if latest > 6 {
            return Err("Banco mais recente que esta aplicação. Atualize o servidor.".into());
        }
        for (version, sql) in [
            (1_i64, include_str!("001.sql")),
            (2_i64, include_str!("002.sql")),
            (3_i64, include_str!("003.sql")),
            (4_i64, include_str!("004.sql")),
            (5_i64, include_str!("005.sql")),
            (6_i64, include_str!("006.sql")),
        ] {
            let checksum = numamatsu_storage::checksum(sql);
            let stored: Option<String> = tx
                .query_row(
                    "SELECT checksum FROM attendant_migrations WHERE version=$1",
                    params![version],
                    |r| r.get(0),
                )
                .optional()
                .map_err(error)?;
            if let Some(stored) = stored {
                if stored != checksum {
                    return Err("Migração do Atendente Comercial incompatível.".into());
                }
            } else {
                tx.execute_batch(sql).map_err(error)?;
                tx.execute(
                    "INSERT INTO attendant_migrations VALUES($1,$2)",
                    params![version, checksum],
                )
                .map_err(error)?;
            }
        }
        tx.commit().map_err(error)?;
        Ok(Self { connection })
    }
    pub fn rotate_service(&mut self) -> Result<String, String> {
        use rand::RngCore;
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let token = format!(
            "nms_{}",
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        self.connection.execute("INSERT INTO attendant_service_key VALUES('n8n',$1,$2,$3) ON CONFLICT(id) DO UPDATE SET digest=excluded.digest,created=excluded.created,expires=excluded.expires",params![digest(&token),now(),now()+90*86400]).map_err(error)?;
        Ok(token)
    }
    pub fn service_expiry(&self) -> Result<Option<i64>, String> {
        self.connection
            .query_row(
                "SELECT expires FROM attendant_service_key WHERE id='n8n'",
                params![],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)
    }
    pub fn revoke_service(&mut self) -> Result<(), String> {
        self.connection
            .execute(
                "DELETE FROM attendant_service_key WHERE id='n8n'",
                params![],
            )
            .map_err(error)?;
        Ok(())
    }
    pub fn authenticate_service(&self, token: &str) -> Result<bool, String> {
        if token.len() != 68
            || !token.starts_with("nms_")
            || !token[4..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Ok(false);
        }
        self.connection.query_row("SELECT EXISTS(SELECT 1 FROM attendant_service_key WHERE id='n8n' AND digest=$1 AND expires>$2)",params![digest(token),now()],|r|r.get(0)).map_err(error)
    }
    pub fn settings(&self, account: &str) -> Result<Settings, String> {
        let data: Option<String> = self
            .connection
            .query_row(
                "SELECT data FROM attendant_settings WHERE account=$1",
                params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        data.map(|d| serde_json::from_str(&d).map_err(error))
            .unwrap_or_else(|| Ok(Settings::default()))
    }
    pub fn save(&mut self, account: &str, settings: Settings) -> Result<(), String> {
        let settings = settings.validate()?;
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("INSERT INTO attendant_settings VALUES($1,$2) ON CONFLICT(account) DO UPDATE SET data=excluded.data",params![account,serde_json::to_string(&settings).map_err(error)?]).map_err(error)?;
        tx.execute("INSERT INTO attendant_events(account,operation,outcome,created) VALUES($1,'settings','saved',$2)",params![account,now()]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn rotate(&mut self, account: &str) -> Result<String, String> {
        use rand::RngCore;
        let mut bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let token = format!(
            "nma_{}",
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("INSERT INTO attendant_keys VALUES($1,$2,$3,$4) ON CONFLICT(account) DO UPDATE SET digest=excluded.digest,created=excluded.created,expires=excluded.expires",params![account,digest(&token),now(),now()+90*86400]).map_err(error)?;
        tx.execute("INSERT INTO attendant_events(account,operation,outcome,created) VALUES($1,'key','rotated',$2)",params![account,now()]).map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(token)
    }
    pub fn revoke(&mut self, account: &str) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_keys WHERE account=$1",
            params![account],
        )
        .map_err(error)?;
        tx.execute("INSERT INTO attendant_events(account,operation,outcome,created) VALUES($1,'key','revoked',$2)",params![account,now()]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn authenticate(&self, token: &str) -> Result<String, String> {
        if token.len() != 68
            || !token.starts_with("nma_")
            || !token[4..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Credencial inválida.".into());
        }
        self.connection
            .query_row(
                "SELECT account FROM attendant_keys WHERE digest=$1 AND expires>$2",
                params![digest(token), now()],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?
            .ok_or_else(|| "Credencial inválida ou expirada.".into())
    }
    pub fn take_request(&mut self, account: &str) -> Result<(), String> {
        self.take_request_at(account, now() / 60)
    }
    fn take_request_at(&mut self, account: &str, minute: i64) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        let accepted:Option<i64>=tx.query_row("INSERT INTO attendant_limits VALUES($1,$2,1) ON CONFLICT(account,minute) DO UPDATE SET requests=attendant_limits.requests+1 WHERE attendant_limits.requests<60 RETURNING requests",params![account,minute],|r|r.get(0)).optional().map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_limits WHERE account=$1 AND minute<$2",
            params![account, minute - 2],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_events WHERE account=$1 AND created<$2",
            params![account, now() - 7 * 86400],
        )
        .map_err(error)?;
        tx.commit().map_err(error)?;
        if accepted.is_none() {
            Err("Limite de consultas atingido. Aguarde um minuto.".into())
        } else {
            Ok(())
        }
    }
    pub fn record(&self, account: &str, operation: &str, outcome: &str) -> Result<(), String> {
        self.connection.execute("INSERT INTO attendant_events(account,operation,outcome,created) VALUES($1,$2,$3,$4)",params![account,operation,outcome,now()]).map_err(error)?;
        Ok(())
    }
    pub fn overview(&self, account: &str) -> Result<Overview, String> {
        self.connection
            .execute(
                "DELETE FROM attendant_events WHERE account=$1 AND created<$2",
                params![account, now() - 7 * 86400],
            )
            .map_err(error)?;
        let events=self.connection.prepare("SELECT operation,outcome,created FROM attendant_events WHERE account=$1 AND created>=$2 ORDER BY id DESC LIMIT 50").map_err(error)?.query_map(params![account,now()-7*86400],|r|Ok(Event{operation:r.get(0)?,outcome:r.get(1)?,created:r.get(2)?})).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)?;
        let key_expires = self
            .connection
            .query_row(
                "SELECT expires FROM attendant_keys WHERE account=$1",
                params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        Ok(Overview {
            settings: self.settings(account)?,
            key_expires,
            observed_at: now(),
            events,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_scoped_revocable_hashed_and_limited() {
        let mut r =
            Repository::open(numamatsu_storage::test_connection("attendant").unwrap()).unwrap();
        let a = "a".repeat(32);
        let b = "b".repeat(32);
        let service = r.rotate_service().unwrap();
        assert!(r.authenticate_service(&service).unwrap());
        assert!(r.authenticate(&service).is_err());
        let replacement = r.rotate_service().unwrap();
        assert!(!r.authenticate_service(&service).unwrap());
        assert!(r.authenticate_service(&replacement).unwrap());
        r.revoke_service().unwrap();
        assert!(!r.authenticate_service(&replacement).unwrap());
        let key = r.rotate(&a).unwrap();
        assert_eq!(r.authenticate(&key).unwrap(), a);
        let stored: String = r
            .connection
            .query_row(
                "SELECT digest FROM attendant_keys WHERE account=$1",
                params![a],
                |row| row.get(0),
            )
            .unwrap();
        assert_ne!(stored, key);
        assert_eq!(stored, digest(&key));
        assert!(r.authenticate("wrong").is_err());
        let next = r.rotate(&a).unwrap();
        assert!(r.authenticate(&key).is_err());
        assert_eq!(r.authenticate(&next).unwrap(), a);
        assert!(r.overview(&b).unwrap().key_expires.is_none());
        for _ in 0..60 {
            r.take_request_at(&a, 100).unwrap();
        }
        assert!(r.take_request_at(&a, 100).is_err());
        r.take_request_at(&b, 100).unwrap();
        r.take_request_at(&a, 101).unwrap();
        r.revoke(&a).unwrap();
        assert!(r.authenticate(&next).is_err());
        let token = r.rotate(&a).unwrap();
        r.connection
            .execute(
                "UPDATE attendant_keys SET expires=0 WHERE account=$1",
                params![a],
            )
            .unwrap();
        assert!(r.authenticate(&token).is_err());
    }
    #[test]
    fn a_newer_attendant_schema_is_rejected() {
        let r = Repository::open(numamatsu_storage::test_connection("attendant_future").unwrap())
            .unwrap();
        let schema: String = r
            .connection
            .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
            .unwrap();
        r.connection
            .execute(
                "INSERT INTO attendant_migrations VALUES(999,'future')",
                params![],
            )
            .unwrap();
        assert!(Repository::open(Connection::in_schema(&schema).unwrap()).is_err());
    }
}
