use super::{cipher, Configuration, Error};
use numamatsu_storage::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
pub fn hash(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
pub fn identity(c: &Configuration) -> String {
    hash(&serde_json::json!([c.environment, c.client_id, c.pix_key, c.bank_account]).to_string())
}
pub struct Repository {
    connection: Connection,
}
pub struct Reservation {
    pub item_id: String,
    pub txid: String,
    pub identity_hash: String,
    pub request_hash: String,
    pub payload: String,
    pub amount: i64,
    pub expires: i64,
}
impl Repository {
    pub fn configured() -> Result<Self, Error> {
        crate::infrastructure::Repository::configured().map_err(|_| Error::Storage)?;
        Ok(Self {
            connection: Connection::configured_for("finance").map_err(|_| Error::Storage)?,
        })
    }
    pub fn configuration(&self, account: &str) -> Result<Option<(Configuration, i64)>, Error> {
        let row: Option<(String, i64)> = self
            .connection
            .query_row(
                "SELECT ciphertext,updated FROM finance_inter_connections WHERE account=$1",
                params![account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| Error::Storage)?;
        row.map(|(encrypted, updated)| {
            let clear = cipher::open(&format!("inter:configuration:{account}"), &encrypted)
                .map_err(|_| Error::Storage)?;
            Ok((
                serde_json::from_str(&clear).map_err(|_| Error::Storage)?,
                updated,
            ))
        })
        .transpose()
    }
    pub fn save_configuration(&mut self, account: &str, mut c: Configuration) -> Result<(), Error> {
        let tx = self.connection.transaction().map_err(|_| Error::Storage)?;
        tx.lock_scope(&format!("inter:{account}"))
            .map_err(|_| Error::Storage)?;
        let old: Option<String> = tx
            .query_row(
                "SELECT ciphertext FROM finance_inter_connections WHERE account=$1",
                params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| Error::Storage)?;
        if let Some(old) = old {
            let old: Configuration = serde_json::from_str(
                &cipher::open(&format!("inter:configuration:{account}"), &old)
                    .map_err(|_| Error::Storage)?,
            )
            .map_err(|_| Error::Storage)?;
            if c.client_secret.is_empty() {
                c.client_secret = old.client_secret.clone();
            }
            if c.certificate_pem.is_empty() {
                c.certificate_pem = old.certificate_pem.clone();
            }
            if c.private_key_pem.is_empty() {
                c.private_key_pem = old.private_key_pem.clone();
            }
            let count: i64 = tx
                .query_row(
                    "SELECT count(*) FROM finance_inter_charges WHERE account=$1",
                    params![account],
                    |r| r.get(0),
                )
                .map_err(|_| Error::Storage)?;
            if count > 0 && identity(&old) != identity(&c) {
                return Err(Error::Conflict);
            }
        }
        super::client::InterClient::new(c.clone())?;
        let count: i64 = tx
            .query_row(
                "SELECT count(*) FROM finance_inter_connections",
                params![],
                |r| r.get(0),
            )
            .map_err(|_| Error::Storage)?;
        let encrypted = cipher::seal(
            &format!("inter:configuration:{account}"),
            &serde_json::to_string(&c).map_err(|_| Error::Configuration)?,
            count == 0,
        )
        .map_err(|_| Error::Storage)?;
        tx.execute("INSERT INTO finance_inter_connections(account,ciphertext,updated) VALUES($1,$2,$3) ON CONFLICT(account) DO UPDATE SET ciphertext=EXCLUDED.ciphertext,updated=EXCLUDED.updated",params![account,encrypted,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        tx.commit().map_err(|_| Error::Storage)
    }
    pub fn reserve(&mut self, a: &str, id: &str, r: &Reservation) -> Result<Reservation, Error> {
        let tx = self.connection.transaction().map_err(|_| Error::Storage)?;
        tx.lock_scope(&format!("inter:{a}"))
            .map_err(|_| Error::Storage)?;
        // Configuration changes and reservation use the same tenant lock.
        let encrypted: String = tx
            .query_row(
                "SELECT ciphertext FROM finance_inter_connections WHERE account=$1",
                params![a],
                |r| r.get(0),
            )
            .map_err(|_| Error::Configuration)?;
        let c: Configuration = serde_json::from_str(
            &cipher::open(&format!("inter:configuration:{a}"), &encrypted)
                .map_err(|_| Error::Storage)?,
        )
        .map_err(|_| Error::Storage)?;
        if identity(&c) != r.identity_hash {
            return Err(Error::Conflict);
        }
        let payload = cipher::seal(&format!("inter:request:{a}:{id}"), &r.payload, false)
            .map_err(|_| Error::Storage)?;
        tx.execute("INSERT INTO finance_inter_charges(account,id,item_id,txid,identity_hash,request_hash,request_ciphertext,amount,expires,created) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT(account,id) DO NOTHING",params![a,id,r.item_id,r.txid,r.identity_hash,r.request_hash,payload,r.amount,r.expires,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        tx.commit().map_err(|_| Error::Storage)?;
        let stored = self.reservation(a, id)?;
        if stored.request_hash != r.request_hash || stored.identity_hash != r.identity_hash {
            return Err(Error::Conflict);
        }
        Ok(stored)
    }
    pub fn reservation(&self, a: &str, id: &str) -> Result<Reservation, Error> {
        let mut row=self.connection.query_row("SELECT item_id,txid,identity_hash,request_hash,request_ciphertext,amount,expires FROM finance_inter_charges WHERE account=$1 AND id=$2",params![a,id],|r|Ok(Reservation{item_id:r.get(0)?,txid:r.get(1)?,identity_hash:r.get(2)?,request_hash:r.get(3)?,payload:r.get(4)?,amount:r.get(5)?,expires:r.get(6)?})).optional().map_err(|_|Error::Storage)?.ok_or(Error::NotFound)?;
        row.payload = cipher::open(&format!("inter:request:{a}:{id}"), &row.payload)
            .map_err(|_| Error::Storage)?;
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_credentials_and_immutable_reservations_are_tenant_scoped() {
        let connection = numamatsu_storage::test_connection("inter").unwrap();
        connection
            .execute_batch(include_str!("../002.sql"))
            .unwrap();
        let mut repo = Repository { connection };
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let config = Configuration {
            client_id: "test-client".into(),
            client_secret: "NEVER-PLAINTEXT".into(),
            certificate_pem: cert.pem(),
            private_key_pem: key.serialize_pem(),
            pix_key: "pix-key".into(),
            ..Default::default()
        };
        repo.save_configuration("company-a", config.clone())
            .unwrap();
        assert!(repo.configuration("company-b").unwrap().is_none());
        let ciphertext: String = repo
            .connection
            .query_row(
                "SELECT ciphertext FROM finance_inter_connections",
                params![],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!ciphertext.contains("NEVER-PLAINTEXT"));
        assert!(cipher::open("inter:configuration:company-b", &ciphertext).is_err());
        let mut r = Reservation {
            item_id: "item-a".into(),
            txid: "NM01234567890123456789012345678901".into(),
            identity_hash: identity(&config),
            request_hash: "same-buyer-and-item".into(),
            payload: "{\"cpf\":\"secret-cpf\"}".into(),
            amount: 1000,
            expires: 1234,
        };
        repo.reserve("company-a", "request-a", &r).unwrap();
        r.amount = 2000;
        r.payload = "{\"new-price\":true}".into();
        let retry = repo.reserve("company-a", "request-a", &r).unwrap();
        assert_eq!(retry.amount, 1000);
        assert!(retry.payload.contains("secret-cpf"));
        assert!(matches!(
            repo.reservation("company-b", "request-a"),
            Err(Error::NotFound)
        ));
        r.request_hash = "another-buyer".into();
        assert!(matches!(
            repo.reserve("company-a", "request-a", &r),
            Err(Error::Conflict)
        ));
        let mut changed = config.clone();
        changed.pix_key = "another-key".into();
        assert!(matches!(
            repo.save_configuration("company-a", changed),
            Err(Error::Conflict)
        ));
        let mut rotation = config;
        rotation.client_secret = "NEW-SECRET".into();
        repo.save_configuration("company-a", rotation).unwrap();
        assert_eq!(
            repo.configuration("company-a")
                .unwrap()
                .unwrap()
                .0
                .client_secret,
            "NEW-SECRET"
        );
    }
}
