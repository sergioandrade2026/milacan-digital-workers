use super::{cipher, Charge, Configuration, Environment, Error, OrderDetails, PaymentMode};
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
    pub fn save_configuration(&mut self, account: &str, c: Configuration) -> Result<(), Error> {
        self.save_configuration_audited(account, c, "system")
    }
    pub fn save_configuration_audited(
        &mut self,
        account: &str,
        mut c: Configuration,
        actor: &str,
    ) -> Result<(), Error> {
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
            Self::archive(&tx, account, &old)?;
        }
        c.validate_settings().map_err(|_| Error::Configuration)?;
        if c.has_credentials() || !c.client_id.is_empty() || c.mode == PaymentMode::Production {
            super::client::InterClient::new(c.clone())?;
        }
        let count: i64 = tx
            .query_row(
                "SELECT (SELECT count(*) FROM finance_inter_connections)+(SELECT count(*) FROM finance_inter_connection_versions)+(SELECT count(*) FROM finance_admin_mfa)",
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
        tx.execute("INSERT INTO finance_inter_connections(account,ciphertext,updated,checkout_mode) VALUES($1,$2,$3,$4) ON CONFLICT(account) DO UPDATE SET ciphertext=EXCLUDED.ciphertext,updated=EXCLUDED.updated,checkout_mode=EXCLUDED.checkout_mode",params![account,encrypted,crate::infrastructure::now(),c.mode.key()]).map_err(|_|Error::Storage)?;
        Self::archive(&tx, account, &c)?;
        tx.execute(
            "INSERT INTO finance_audit(account,actor,action,entity) VALUES($1,$2,$3,$4)",
            params![
                account,
                actor,
                format!("inter.configuration.{}", c.mode.key()),
                identity(&c)
            ],
        )
        .map_err(|_| Error::Storage)?;
        tx.commit().map_err(|_| Error::Storage)
    }
    fn archive(
        tx: &numamatsu_storage::Transaction<'_>,
        a: &str,
        c: &Configuration,
    ) -> Result<(), Error> {
        let hash = identity(c);
        let encrypted = cipher::seal(
            &format!("inter:version:{a}:{hash}"),
            &serde_json::to_string(c).map_err(|_| Error::Storage)?,
            false,
        )
        .map_err(|_| Error::Storage)?;
        tx.execute("INSERT INTO finance_inter_connection_versions(account,identity_hash,ciphertext,created) VALUES($1,$2,$3,$4) ON CONFLICT(account,identity_hash) DO UPDATE SET ciphertext=EXCLUDED.ciphertext",params![a,hash,encrypted,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        Ok(())
    }
    pub fn effective_configuration(
        &self,
        a: &str,
        mut c: Configuration,
    ) -> Result<Configuration, Error> {
        if let Some((old, _)) = self.configuration(a)? {
            if c.client_secret.is_empty() {
                c.client_secret = old.client_secret;
            }
            if c.certificate_pem.is_empty() {
                c.certificate_pem = old.certificate_pem;
            }
            if c.private_key_pem.is_empty() {
                c.private_key_pem = old.private_key_pem;
            }
        }
        Ok(c)
    }
    pub fn checkout_mode(&self, a: &str) -> Result<PaymentMode, Error> {
        let mode: Option<String> = self
            .connection
            .query_row(
                "SELECT checkout_mode FROM finance_inter_connections WHERE account=$1",
                params![a],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| Error::Storage)?;
        Ok(if mode.as_deref() == Some("production") {
            PaymentMode::Production
        } else {
            PaymentMode::Test
        })
    }
    pub fn charge_configuration(&self, a: &str, hash: &str) -> Result<Configuration, Error> {
        // Current certificates win after a rotation of the same bank identity.
        if let Some((c, _)) = self.configuration(a)? {
            if identity(&c) == hash {
                return Ok(c);
            }
        }
        let encrypted:Option<String>=self.connection.query_row("SELECT ciphertext FROM finance_inter_connection_versions WHERE account=$1 AND identity_hash=$2",params![a,hash],|r|r.get(0)).optional().map_err(|_|Error::Storage)?;
        let clear = cipher::open(
            &format!("inter:version:{a}:{hash}"),
            &encrypted.ok_or(Error::Configuration)?,
        )
        .map_err(|_| Error::Storage)?;
        serde_json::from_str(&clear).map_err(|_| Error::Storage)
    }
    pub fn reserve(&mut self, a: &str, id: &str, r: &Reservation) -> Result<Reservation, Error> {
        self.reserve_order(a, id, r, None)
    }
    pub fn reserve_order(
        &mut self,
        a: &str,
        id: &str,
        r: &Reservation,
        order: Option<&OrderDetails>,
    ) -> Result<Reservation, Error> {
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
        if c.environment == Environment::Production && c.mode != PaymentMode::Production {
            return Err(Error::ProductionDisabled);
        }
        let payload = cipher::seal(&format!("inter:request:{a}:{id}"), &r.payload, false)
            .map_err(|_| Error::Storage)?;
        tx.execute("INSERT INTO finance_inter_charges(account,id,item_id,txid,identity_hash,request_hash,request_ciphertext,amount,expires,created,environment) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) ON CONFLICT(account,id) DO NOTHING",params![a,id,r.item_id,r.txid,r.identity_hash,r.request_hash,payload,r.amount,r.expires,crate::infrastructure::now(),c.environment.key()]).map_err(|_|Error::Storage)?;
        let original:(String,String,i64,i64,String)=tx.query_row("SELECT request_hash,identity_hash,amount,expires,item_id FROM finance_inter_charges WHERE account=$1 AND id=$2 FOR UPDATE",params![a,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(|_|Error::Storage)?;
        if original.0 != r.request_hash || original.1 != r.identity_hash || original.4 != r.item_id
        {
            return Err(Error::Conflict);
        }
        if let Some(order) = order {
            let mode = if c.environment == Environment::Production {
                "production"
            } else {
                "sandbox"
            };
            let count: i64 = tx
                .query_row(
                    "SELECT count(*) FROM finance_orders WHERE account=$1 AND created>$2",
                    params![a, crate::infrastructure::now() - 3600],
                    |r| r.get(0),
                )
                .map_err(|_| Error::Storage)?;
            let existing: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM finance_orders WHERE account=$1 AND id=$2)",
                    params![a, id],
                    |r| r.get(0),
                )
                .map_err(|_| Error::Storage)?;
            if count >= 1000 && !existing {
                return Err(Error::RateLimited);
            }
            tx.execute("INSERT INTO finance_orders(account,id,item_id,name,kind,buyer,amount,discount,status,created,expires,payment_mode) VALUES($1,$2,$3,$4,$5,$6,$7,$8,'pending',$9,$10,$11) ON CONFLICT(account,id) DO NOTHING",params![a,id,r.item_id,order.name,order.kind,order.buyer,original.2,order.discount,crate::infrastructure::now(),original.3,mode]).map_err(|_|Error::Storage)?;
            let stored: (String, String) = tx
                .query_row(
                    "SELECT item_id,payment_mode FROM finance_orders WHERE account=$1 AND id=$2",
                    params![a, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| Error::Storage)?;
            if stored.0 != r.item_id || stored.1 != mode {
                return Err(Error::Conflict);
            }
        }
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
            .execute_batch(include_str!("../001.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../002.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../003.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../004.sql"))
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
        repo.save_configuration("company-a", changed).unwrap();
        assert_eq!(
            repo.charge_configuration("company-a", &identity(&config))
                .unwrap()
                .pix_key,
            "pix-key"
        );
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

impl Repository {
    pub fn can_issue(&self, a: &str, id: &str) -> Result<bool, Error> {
        self.connection.query_row("SELECT state='pending' AND pix_code='' FROM finance_inter_charges WHERE account=$1 AND id=$2",params![a,id],|r|r.get(0)).map_err(|_|Error::Storage)
    }
    pub fn saved_code(&self, a: &str, id: &str) -> Result<String, Error> {
        self.connection
            .query_row(
                "SELECT pix_code FROM finance_inter_charges WHERE account=$1 AND id=$2",
                params![a, id],
                |r| r.get(0),
            )
            .map_err(|_| Error::Storage)
    }
    pub fn remember_code(&self, a: &str, id: &str, lease: &str, code: &str) -> Result<(), Error> {
        if code.is_empty() || code.len() > 2048 {
            return Err(Error::InvalidResponse);
        }
        self.connection.execute("UPDATE finance_inter_charges SET pix_code=$4,updated=$5 WHERE account=$1 AND id=$2 AND lease_token=$3 AND state<>'paid'",params![a,id,lease,code,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        Ok(())
    }
    pub fn lease(&self, a: &str, id: &str) -> Result<String, Error> {
        let token = crate::infrastructure::id();
        let count=self.connection.execute("UPDATE finance_inter_charges SET lease_token=$3,lease_until=$4,attempts=attempts+1 WHERE account=$1 AND id=$2 AND lease_until<=$5",params![a,id,token,crate::infrastructure::now()+180,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        if count != 1 {
            return Err(Error::Busy);
        }
        Ok(token)
    }
    pub fn queue(&self) -> Result<Vec<(String, String)>, Error> {
        self.connection.prepare("SELECT account,id FROM finance_inter_charges WHERE environment IN('production','sandbox') AND (state IN('pending','active','review') OR (state='expired' AND created>$2)) AND next_check<=$1 AND lease_until<=$1 ORDER BY next_check,created LIMIT 20").map_err(|_|Error::Storage)?.query_map(params![crate::infrastructure::now(),crate::infrastructure::now()-172800],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|Error::Storage)?.collect::<Result<_,_>>().map_err(|_|Error::Storage)
    }
    pub fn defer(
        &self,
        a: &str,
        id: &str,
        lease: &str,
        error: &Error,
        interval: u32,
    ) -> Result<(), Error> {
        let code = match error {
            Error::InvalidResponse => "invalid_bank_response",
            Error::Unauthorized | Error::Configuration => "bank_authentication",
            Error::RateLimited => "bank_rate_limit",
            Error::Rejected => "bank_rejected",
            _ => "bank_unavailable",
        };
        self.connection.execute("WITH changed AS(UPDATE finance_inter_charges SET lease_until=0,lease_token='',next_check=$4,last_error=$5,updated=$6,state=CASE WHEN $5='bank_rejected' AND state<>'paid' THEN 'removed' WHEN $5='invalid_bank_response' AND state<>'paid' THEN 'review' ELSE state END WHERE account=$1 AND id=$2 AND lease_token=$3 RETURNING account,id,state) UPDATE finance_orders o SET status=CASE WHEN c.state IN('removed','review') THEN c.state ELSE o.status END FROM changed c WHERE o.account=c.account AND o.id=c.id AND o.status NOT IN('paid','simulated_paid')",params![a,id,lease,crate::infrastructure::now()+i64::from(interval.max(30)),code,crate::infrastructure::now()]).map_err(|_|Error::Storage)?;
        Ok(())
    }
    pub fn absent(&self, a: &str, id: &str, lease: &str, state: &str) -> Result<(), Error> {
        self.connection.execute("WITH changed AS(UPDATE finance_inter_charges SET state=$4,updated=$5,lease_token='',lease_until=0,next_check=$6 WHERE account=$1 AND id=$2 AND lease_token=$3 AND state<>'paid' RETURNING account,id) UPDATE finance_orders o SET status=$4 FROM changed c WHERE o.account=c.account AND o.id=c.id AND o.status<>'paid'",params![a,id,lease,state,crate::infrastructure::now(),crate::infrastructure::now()+300]).map_err(|_|Error::Storage)?;
        Ok(())
    }
    pub fn apply(
        &mut self,
        a: &str,
        id: &str,
        lease: &str,
        charge: &Charge,
        interval: u32,
    ) -> Result<(), Error> {
        let tx = self.connection.transaction().map_err(|_| Error::Storage)?;
        let saved:(String,String,i64,String,String,String)=tx.query_row("SELECT state,lease_token,amount,txid,item_id,environment FROM finance_inter_charges WHERE account=$1 AND id=$2 FOR UPDATE",params![a,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(|_|Error::Storage)?;
        if saved.1 != lease || saved.2 != charge.amount_cents {
            return Err(Error::Conflict);
        }
        if charge.id != id
            || charge.item_id != saved.4
            || charge.txid != saved.3
            || (saved.5 != "legacy" && charge.environment.key() != saved.5)
            || charge.paid != (charge.state == "paid")
            || (charge.paid
                && (charge.bank_status != "CONCLUIDA"
                    || charge.receipts.is_empty()
                    || charge.received_cents != charge.amount_cents
                    || charge.receipts.iter().try_fold(0i64, |sum, r| {
                        if r.amount > 0 {
                            sum.checked_add(r.amount)
                        } else {
                            None
                        }
                    }) != Some(charge.amount_cents)))
        {
            return Err(Error::InvalidResponse);
        }
        if saved.0 == "paid" && !charge.paid {
            return Err(Error::InvalidResponse);
        }
        for receipt in &charge.receipts {
            tx.execute("INSERT INTO finance_inter_receipts(environment,account,charge_id,e2e_id,amount,received_at) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(environment,e2e_id) DO NOTHING",params![charge.environment.key(),a,id,receipt.id,receipt.amount,receipt.received_at]).map_err(|_|Error::Storage)?;
            let original:(String,String,i64,i64)=tx.query_row("SELECT account,charge_id,amount,received_at FROM finance_inter_receipts WHERE environment=$1 AND e2e_id=$2",params![charge.environment.key(),receipt.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|Error::Storage)?;
            if original != (a.into(), id.into(), receipt.amount, receipt.received_at) {
                return Err(Error::InvalidResponse);
            }
        }
        let paid_at = charge
            .receipts
            .iter()
            .map(|r| r.received_at)
            .max()
            .unwrap_or(crate::infrastructure::now());
        let next = crate::infrastructure::now()
            + if charge.state == "expired" {
                300
            } else {
                i64::from(interval)
            };
        tx.execute("UPDATE finance_inter_charges SET state=$4,bank_status=$5,pix_code=$6,received=$7,expires=$8,updated=$9,paid_at=CASE WHEN $10::bigint=1 THEN COALESCE(paid_at,$12::bigint) ELSE paid_at END,next_check=$11,last_error='',lease_token='',lease_until=0 WHERE account=$1 AND id=$2 AND lease_token=$3",params![a,id,lease,charge.state,charge.bank_status,charge.pix_copy_paste,charge.received_cents,charge.expires_at,crate::infrastructure::now(),charge.paid,next,paid_at]).map_err(|_|Error::Storage)?;
        let state = if charge.paid {
            "paid"
        } else if matches!(charge.state.as_str(), "expired" | "removed") {
            charge.state.as_str()
        } else {
            "pending"
        };
        tx.execute("UPDATE finance_orders SET status=$3,expires=$4,paid_at=CASE WHEN $3='paid' THEN COALESCE(paid_at,$5::bigint) ELSE paid_at END WHERE account=$1 AND id=$2 AND status<>'paid'",params![a,id,state,charge.expires_at,paid_at]).map_err(|_|Error::Storage)?;
        tx.commit().map_err(|_| Error::Storage)
    }
    pub fn public_payment(
        &self,
        a: &str,
        id: &str,
        item: &str,
    ) -> Result<crate::domain::Payment, Error> {
        let order:Option<(String,String,i64,i64,String,String)>=self.connection.query_row("SELECT name,status,amount,expires,payment_mode,kind FROM finance_orders WHERE account=$1 AND id=$2 AND item_id=$3",params![a,id,item],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|_|Error::Storage)?;
        let (name, state, amount, expires, mode, kind) = order.ok_or(Error::NotFound)?;
        if mode == "test" {
            use crate::domain::PaymentGateway;
            let mut payment = crate::infrastructure::Simulator
                .create(id, amount, &name, expires)
                .map_err(|_| Error::Storage)?;
            payment.kind = kind;
            payment.paid = state == "simulated_paid";
            payment.state = if payment.paid {
                "paid"
            } else if expires < crate::infrastructure::now() {
                "expired"
            } else {
                "active"
            }
            .into();
            return Ok(payment);
        }
        if mode != "production" {
            return Err(Error::NotFound);
        }
        let saved: Option<(String, String)> = self
            .connection
            .query_row(
                "SELECT pix_code,state FROM finance_inter_charges WHERE account=$1 AND id=$2",
                params![a, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| Error::Storage)?;
        let (code, bankstate) = saved.ok_or(Error::NotFound)?;
        let qr = if code.is_empty() {
            String::new()
        } else {
            super::service::qr_code(&code)?
        };
        Ok(crate::domain::Payment {
            kind,
            token: id.into(),
            name,
            amount,
            expires,
            mode: PaymentMode::Production,
            paid: state == "paid",
            state: bankstate,
            code,
            qr,
        })
    }
    pub fn status_rows(&self, a: &str) -> Result<Vec<super::PaymentOverview>, Error> {
        self.connection.prepare("SELECT c.id,o.name,c.state,c.amount,c.created,c.updated,c.last_error,c.attempts FROM finance_inter_charges c JOIN finance_orders o ON o.account=c.account AND o.id=c.id WHERE c.account=$1 AND c.environment='production' ORDER BY c.created DESC LIMIT 100").map_err(|_|Error::Storage)?.query_map(params![a],|r|Ok(super::PaymentOverview{id:r.get(0)?,name:r.get(1)?,state:r.get(2)?,amount:r.get(3)?,created:r.get(4)?,updated:r.get(5)?,error:r.get(6)?,attempts:r.get(7)?})).map_err(|_|Error::Storage)?.collect::<Result<_,_>>().map_err(|_|Error::Storage)
    }
}

#[cfg(test)]
impl Repository {
    pub(crate) fn test_repository() -> Self {
        let connection = numamatsu_storage::test_connection("real_pix").unwrap();
        connection
            .execute_batch(include_str!("../001.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../002.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../003.sql"))
            .unwrap();
        connection
            .execute_batch(include_str!("../004.sql"))
            .unwrap();
        Self { connection }
    }
    pub(crate) fn test_connection(&self) -> &Connection {
        &self.connection
    }
}

#[cfg(test)]
mod settlement_tests {
    use super::*;
    fn configured() -> (Repository, Configuration) {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let c = Configuration {
            mode: PaymentMode::Production,
            environment: Environment::Production,
            client_id: "client".into(),
            client_secret: "secret".into(),
            certificate_pem: cert.pem(),
            private_key_pem: key.serialize_pem(),
            pix_key: "pix".into(),
            ..Default::default()
        };
        let mut repo = Repository::test_repository();
        repo.save_configuration("merchant", c.clone()).unwrap();
        (repo, c)
    }
    fn reserve(repo: &mut Repository, c: &Configuration, id: &str) -> Reservation {
        let r = Reservation {
            item_id: "b".repeat(32),
            txid: format!("NM{id}"),
            identity_hash: identity(c),
            request_hash: format!("buyer-{id}"),
            payload: "{}".into(),
            amount: 1200,
            expires: crate::infrastructure::now() + 1800,
        };
        repo.reserve_order(
            "merchant",
            id,
            &r,
            Some(&OrderDetails {
                name: "Produto".into(),
                kind: "product".into(),
                buyer: "Maria Silva".into(),
                discount: 0,
            }),
        )
        .unwrap();
        r
    }
    fn paid(id: &str, r: &Reservation) -> Charge {
        Charge {
            id: id.into(),
            item_id: r.item_id.clone(),
            txid: r.txid.clone(),
            environment: Environment::Production,
            amount_cents: 1200,
            state: "paid".into(),
            bank_status: "CONCLUIDA".into(),
            pix_copy_paste: "bank-code".into(),
            received_cents: 1200,
            paid: true,
            expires_at: r.expires,
            receipts: vec![super::super::Receipt {
                id: "E0000000000000000000000000000009".into(),
                amount: 1200,
                received_at: r.expires - 1800,
            }],
            ..Default::default()
        }
    }
    #[test]
    fn receipt_is_unique_and_stale_workers_cannot_confirm_a_sale() {
        let (mut repo, c) = configured();
        let id = "1".repeat(32);
        let r = reserve(&mut repo, &c, &id);
        let stale = repo.lease("merchant", &id).unwrap();
        repo.connection
            .execute(
                "UPDATE finance_inter_charges SET lease_until=0 WHERE account=$1 AND id=$2",
                params!["merchant", id],
            )
            .unwrap();
        let live = repo.lease("merchant", &id).unwrap();
        assert_eq!(
            repo.apply("merchant", &id, &stale, &paid(&id, &r), 20)
                .unwrap_err(),
            Error::Conflict
        );
        repo.apply("merchant", &id, &live, &paid(&id, &r), 20)
            .unwrap();
        let other = "2".repeat(32);
        let r2 = reserve(&mut repo, &c, &other);
        let lease = repo.lease("merchant", &other).unwrap();
        assert_eq!(
            repo.apply("merchant", &other, &lease, &paid(&other, &r2), 20)
                .unwrap_err(),
            Error::InvalidResponse
        );
        assert!(
            !repo
                .public_payment("merchant", &other, &r2.item_id)
                .unwrap()
                .paid
        );
        let count: i64 = repo
            .connection
            .query_row(
                "SELECT count(*) FROM finance_orders WHERE status='paid'",
                params![],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
        let lease = repo.lease("merchant", &id).unwrap();
        let mut reversed = paid(&id, &r);
        reversed.paid = false;
        reversed.state = "active".into();
        assert_eq!(
            repo.apply("merchant", &id, &lease, &reversed, 20)
                .unwrap_err(),
            Error::InvalidResponse
        );
        assert!(
            repo.public_payment("merchant", &id, &r.item_id)
                .unwrap()
                .paid
        );
    }
    #[test]
    fn database_rejects_fake_settlement_changed_order_terms_and_erased_evidence() {
        let (mut repo, c) = configured();
        let id = "5".repeat(32);
        let r = reserve(&mut repo, &c, &id);
        assert!(repo
            .connection
            .execute(
                "UPDATE finance_orders SET amount=1 WHERE account='merchant' AND id=$1",
                params![id]
            )
            .is_err());
        assert!(repo.connection.execute("UPDATE finance_orders SET status='paid',paid_at=1 WHERE account='merchant' AND id=$1",params![id]).is_err());
        assert!(repo.connection.execute("UPDATE finance_orders SET status='simulated_paid',paid_at=1 WHERE account='merchant' AND id=$1",params![id]).is_err());
        assert!(repo
            .connection
            .execute(
                "UPDATE finance_inter_charges SET txid='forged' WHERE account='merchant' AND id=$1",
                params![id]
            )
            .is_err());
        let lease = repo.lease("merchant", &id).unwrap();
        let mut forged = paid(&id, &r);
        forged.txid = "other-txid".into();
        assert_eq!(
            repo.apply("merchant", &id, &lease, &forged, 20).err(),
            Some(Error::InvalidResponse)
        );
        repo.apply("merchant", &id, &lease, &paid(&id, &r), 20)
            .unwrap();
        for sql in [
            "DELETE FROM finance_inter_receipts",
            "UPDATE finance_inter_receipts SET amount=1",
            "DELETE FROM finance_audit",
            "UPDATE finance_audit SET actor='forged'",
            "DELETE FROM finance_orders WHERE status='paid'",
            "UPDATE finance_orders SET status='pending' WHERE status='paid'",
        ] {
            assert!(repo.connection.execute(sql, params![]).is_err(), "{sql}");
        }
        assert!(
            repo.public_payment("merchant", &id, &r.item_id)
                .unwrap()
                .paid
        );
        let events: i64 = repo
            .connection
            .query_row(
                "SELECT count(*) FROM finance_audit WHERE account='merchant'",
                params![],
                |r| r.get(0),
            )
            .unwrap();
        assert!(events >= 3);
    }
    #[test]
    fn mismatching_retry_rolls_back_and_test_mode_blocks_new_real_reservations() {
        let (mut repo, c) = configured();
        let id = "3".repeat(32);
        let mut r = reserve(&mut repo, &c, &id);
        r.request_hash = "another-buyer".into();
        assert_eq!(
            repo.reserve_order(
                "merchant",
                &id,
                &r,
                Some(&OrderDetails {
                    name: "Other".into(),
                    kind: "product".into(),
                    buyer: "Other Buyer".into(),
                    discount: 0
                })
            )
            .err(),
            Some(Error::Conflict)
        );
        let buyer: String = repo
            .connection
            .query_row(
                "SELECT buyer FROM finance_orders WHERE account='merchant' AND id=$1",
                params![id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(buyer, "Maria Silva");
        let mut test = c;
        test.mode = PaymentMode::Test;
        repo.save_configuration("merchant", test).unwrap();
        assert_eq!(
            repo.reserve("merchant", &"4".repeat(32), &r).err(),
            Some(Error::ProductionDisabled)
        );
    }
    #[test]
    fn sandbox_bank_charges_cannot_be_exposed_as_public_production_payments() {
        let (mut repo, mut config) = configured();
        config.environment = Environment::Sandbox;
        config.mode = PaymentMode::Test;
        repo.save_configuration("merchant", config.clone()).unwrap();
        let id = "6".repeat(32);
        let reservation = reserve(&mut repo, &config, &id);
        assert!(repo
            .public_payment("merchant", &id, &reservation.item_id)
            .is_err());
    }
    #[test]
    fn test_mode_can_be_saved_without_bank_credentials() {
        let mut repo = Repository::test_repository();
        repo.save_configuration("merchant", Configuration::default())
            .unwrap();
        assert_eq!(repo.checkout_mode("merchant").unwrap(), PaymentMode::Test);
        let c = Configuration {
            mode: PaymentMode::Production,
            environment: Environment::Production,
            ..Default::default()
        };
        assert!(repo.save_configuration("merchant", c).is_err());
        assert_eq!(repo.checkout_mode("merchant").unwrap(), PaymentMode::Test);
    }
}
