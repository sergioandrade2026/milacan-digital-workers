//! A separate, one-time second factor for bank administration. Never a login bypass.
use super::{cipher, repository::hash, Error};
use numamatsu_storage::{params, Connection, OptionalExtension};
use rand::RngCore;
use totp_rs::{Builder, Secret, Totp};
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
pub struct Setup {
    pub secret: String,
    pub qr: String,
}
pub struct Repository {
    connection: Connection,
}
fn totp(secret: &str, actor: &str) -> Result<Totp, Error> {
    Builder::new()
        .with_secret(Secret::try_from_base32(secret).map_err(|_| Error::Storage)?)
        .with_account_name(actor.to_owned())
        .with_issuer(Some("Numamatsu Financeiro"))
        .build()
        .map_err(|_| Error::Storage)
}
impl Repository {
    pub fn configured() -> Result<Self, Error> {
        super::repository::Repository::configured()?;
        Ok(Self {
            connection: Connection::configured_for("finance").map_err(|_| Error::Storage)?,
        })
    }
    pub fn enabled(&self, actor: &str) -> Result<bool, Error> {
        self.connection
            .query_row(
                "SELECT enabled FROM finance_admin_mfa WHERE actor=$1",
                params![actor],
                |r| r.get(0),
            )
            .optional()
            .map(|x| x.unwrap_or(false))
            .map_err(|_| Error::Storage)
    }
    fn attempt(&self, actor: &str) -> Result<(), Error> {
        let count:i64=self.connection.query_row("INSERT INTO finance_admin_mfa_attempts(actor,started,count) VALUES($1,$2,1) ON CONFLICT(actor) DO UPDATE SET started=CASE WHEN finance_admin_mfa_attempts.started<=$2-900 THEN $2 ELSE finance_admin_mfa_attempts.started END,count=CASE WHEN finance_admin_mfa_attempts.started<=$2-900 THEN 1 ELSE finance_admin_mfa_attempts.count+1 END RETURNING count",params![actor,crate::infrastructure::now()],|r|r.get(0)).map_err(|_|Error::Storage)?;
        if count > 10 {
            Err(Error::RateLimited)
        } else {
            Ok(())
        }
    }
    pub fn begin(&mut self, actor: &str) -> Result<Setup, Error> {
        self.attempt(actor)?;
        let mut bytes = [0u8; 20];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let secret = Secret::new_stack(bytes).to_base32();
        let t = totp(&secret, actor)?;
        let tx = self.connection.transaction().map_err(|_| Error::Storage)?;
        tx.lock_scope("inter:key-bootstrap")
            .map_err(|_| Error::Storage)?;
        let count:i64=tx.query_row("SELECT (SELECT count(*) FROM finance_admin_mfa)+(SELECT count(*) FROM finance_inter_connections)+(SELECT count(*) FROM finance_inter_connection_versions)",params![],|r|r.get(0)).map_err(|_|Error::Storage)?;
        let encrypted = cipher::seal(&format!("inter:mfa:{actor}"), &secret, count == 0)
            .map_err(|_| Error::Storage)?;
        let inserted=tx.execute("INSERT INTO finance_admin_mfa(actor,ciphertext,expires) VALUES($1,$2,$3) ON CONFLICT(actor) DO UPDATE SET ciphertext=EXCLUDED.ciphertext,expires=EXCLUDED.expires,last_step=-1 WHERE finance_admin_mfa.enabled=0",params![actor,encrypted,crate::infrastructure::now()+600]).map_err(|_|Error::Storage)?;
        if inserted != 1 {
            return Err(Error::Conflict);
        }
        tx.commit().map_err(|_| Error::Storage)?;
        Ok(Setup {
            secret,
            qr: super::service::qr_code(&t.to_url().map_err(|_| Error::Storage)?)?,
        })
    }
    pub fn enable(&mut self, actor: &str, code: &str) -> Result<Vec<String>, Error> {
        self.verify(actor, code, true)
    }
    pub fn authorize(&mut self, actor: &str, code: &str) -> Result<(), Error> {
        self.verify(actor, code, false).map(|_| ())
    }
    fn verify(&mut self, actor: &str, code: &str, enrollment: bool) -> Result<Vec<String>, Error> {
        self.attempt(actor)?;
        let tx = self.connection.transaction().map_err(|_| Error::Storage)?;
        let row:Option<(String,bool,i64,i64)>=tx.query_row("SELECT ciphertext,enabled,expires,last_step FROM finance_admin_mfa WHERE actor=$1 FOR UPDATE",params![actor],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|_|Error::Storage)?;
        let (ciphertext, enabled, expires, last_step) = row.ok_or(Error::Unauthorized)?;
        if enabled == enrollment || (enrollment && expires <= crate::infrastructure::now()) {
            return Err(Error::Unauthorized);
        }
        if !enrollment && code.len() == 32 && code.bytes().all(|b| b.is_ascii_hexdigit()) {
            let removed = tx
                .execute(
                    "DELETE FROM finance_admin_mfa_recovery WHERE actor=$1 AND digest=$2",
                    params![actor, hash(code)],
                )
                .map_err(|_| Error::Storage)?;
            if removed != 1 {
                return Err(Error::Unauthorized);
            }
            tx.execute("INSERT INTO finance_audit(account,actor,action,entity) VALUES('platform',$1,'inter.mfa.recovery_used',$1)",params![actor]).map_err(|_|Error::Storage)?;
        } else {
            if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Error::Unauthorized);
            }
            let secret = cipher::open(&format!("inter:mfa:{actor}"), &ciphertext)
                .map_err(|_| Error::Storage)?;
            let step = totp(&secret, actor)?
                .check(code, crate::infrastructure::now() as u64)
                .ok_or(Error::Unauthorized)? as i64;
            if step <= last_step {
                return Err(Error::Unauthorized);
            }
            tx.execute(
                "UPDATE finance_admin_mfa SET last_step=$2,enabled=1 WHERE actor=$1",
                params![actor, step],
            )
            .map_err(|_| Error::Storage)?;
        }
        let codes = if enrollment {
            let codes: Vec<_> = (0..8).map(|_| crate::infrastructure::id()).collect();
            tx.execute(
                "DELETE FROM finance_admin_mfa_recovery WHERE actor=$1",
                params![actor],
            )
            .map_err(|_| Error::Storage)?;
            for code in &codes {
                tx.execute(
                    "INSERT INTO finance_admin_mfa_recovery(actor,digest) VALUES($1,$2)",
                    params![actor, hash(code)],
                )
                .map_err(|_| Error::Storage)?;
            }
            tx.execute("INSERT INTO finance_audit(account,actor,action,entity) VALUES('platform',$1,'inter.mfa.enabled',$1)",params![actor]).map_err(|_|Error::Storage)?;
            codes
        } else {
            Vec::new()
        };
        // Successful attempts don't accumulate toward the failure limit.
        tx.execute(
            "DELETE FROM finance_admin_mfa_attempts WHERE actor=$1",
            params![actor],
        )
        .map_err(|_| Error::Storage)?;
        tx.commit().map_err(|_| Error::Storage)?;
        Ok(codes)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enrollment_codes_and_recovery_codes_are_actor_scoped_single_use_and_sealed() {
        let bank = super::super::repository::Repository::test_repository();
        let schema: String = bank
            .test_connection()
            .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
            .unwrap();
        let mut repo = Repository {
            connection: Connection::in_schema(&schema).unwrap(),
        };
        let setup = repo.begin("admin-a").unwrap();
        assert!(!repo.enabled("admin-a").unwrap());
        let code = totp(&setup.secret, "admin-a")
            .unwrap()
            .generate_current()
            .to_string();
        assert!(repo.authorize("admin-a", &code).is_err());
        let backups = repo.enable("admin-a", &code).unwrap();
        assert_eq!(backups.len(), 8);
        assert!(repo.enabled("admin-a").unwrap());
        assert!(!repo.enabled("admin-b").unwrap());
        assert!(repo.begin("admin-a").is_err());
        assert!(repo.authorize("admin-a", &code).is_err());
        assert!(repo.authorize("admin-b", &backups[0]).is_err());
        assert!(repo.authorize("admin-a", &backups[0]).is_ok());
        assert!(repo.authorize("admin-a", &backups[0]).is_err());
        let stored: String = repo
            .connection
            .query_row(
                "SELECT ciphertext FROM finance_admin_mfa WHERE actor='admin-a'",
                params![],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!stored.contains(&setup.secret));
        assert!(cipher::open("inter:mfa:admin-b", &stored).is_err());
    }
}
