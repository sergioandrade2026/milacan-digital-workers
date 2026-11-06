//! Verified Meta connections, authenticated transport and scoped short-lived grants.
use super::{digest, error, now, Repository};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use hmac::{Hmac, Mac};
use numamatsu_storage::{params, OptionalExtension};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(value: &str) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Valor inválido.".into());
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).map_err(|_| "Valor inválido.".into()))
        .collect()
}
pub fn random() -> String {
    let mut b = [0; 32];
    rand::rngs::OsRng.fill_bytes(&mut b);
    hex(&b)
}
pub fn numeric_id(id: &str) -> bool {
    (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}
fn mac(secret: &str, data: &[u8]) -> Hmac<Sha256> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(data);
    mac
}
pub fn verify_webhook(secret: &str, signature: &str, body: &[u8]) -> bool {
    signature
        .strip_prefix("sha256=")
        .and_then(|s| unhex(s).ok())
        .is_some_and(|s| mac(secret, body).verify_slice(&s).is_ok())
}
pub fn constant_eq(a: &str, b: &str) -> bool {
    use sha2::Digest;
    let a = Sha256::digest(a.as_bytes());
    let b = Sha256::digest(b.as_bytes());
    a.iter()
        .zip(b.iter())
        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
        == 0
}
fn cipher(key: &str) -> Result<Aes256Gcm, String> {
    let bytes = unhex(key)?;
    Aes256Gcm::new_from_slice(&bytes).map_err(|_| "Chave de proteção inválida.".into())
}
pub fn seal(key: &str, account: &str, token: &str) -> Result<String, String> {
    let mut nonce = [0; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let encrypted = cipher(key)?
        .encrypt(
            Nonce::from_slice(&nonce),
            aes_gcm::aead::Payload {
                msg: token.as_bytes(),
                aad: account.as_bytes(),
            },
        )
        .map_err(|_| "Não foi possível proteger a conexão.".to_owned())?;
    Ok(format!("{}.{}", hex(&nonce), hex(&encrypted)))
}
pub fn open(key: &str, account: &str, value: &str) -> Result<String, String> {
    let (nonce, encrypted) = value.split_once('.').ok_or("Conexão inválida.")?;
    let nonce = unhex(nonce)?;
    if nonce.len() != 12 {
        return Err("Conexão inválida.".into());
    }
    let bytes = cipher(key)?
        .decrypt(
            Nonce::from_slice(&nonce),
            aes_gcm::aead::Payload {
                msg: &unhex(encrypted)?,
                aad: account.as_bytes(),
            },
        )
        .map_err(|_| "Conexão inválida.".to_owned())?;
    String::from_utf8(bytes).map_err(|_| "Conexão inválida.".into())
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Grant {
    pub account: String,
    pub phone_id: String,
    pub generation: String,
    pub message_id: String,
    pub recipient: String,
    pub expires: i64,
}
pub fn issue(secret: &str, grant: &Grant) -> Result<String, String> {
    let payload = serde_json::to_vec(grant).map_err(error)?;
    let signed = [b"numamatsu:meta:context:v1:".as_slice(), payload.as_slice()].concat();
    Ok(format!(
        "nmc_{}.{}",
        hex(&payload),
        hex(&mac(secret, &signed).finalize().into_bytes())
    ))
}
pub fn verify(secret: &str, token: &str, time: i64) -> Result<Grant, String> {
    if token.len() > 4096 {
        return Err("Credencial inválida.".into());
    }
    let (payload, signature) = token
        .strip_prefix("nmc_")
        .and_then(|t| t.split_once('.'))
        .ok_or("Credencial inválida.")?;
    let payload = unhex(payload)?;
    let signed = [b"numamatsu:meta:context:v1:".as_slice(), payload.as_slice()].concat();
    mac(secret, &signed)
        .verify_slice(&unhex(signature)?)
        .map_err(|_| "Credencial inválida.".to_owned())?;
    let grant: Grant =
        serde_json::from_slice(&payload).map_err(|_| "Credencial inválida.".to_owned())?;
    if grant.expires <= time || grant.expires > time + 600 {
        return Err("Credencial expirada.".into());
    }
    Ok(grant)
}
pub struct VerifiedConnection {
    pub account: String,
    pub phone_id: String,
    pub waba_id: String,
    pub display_phone: String,
    pub token: String,
    pub expires: i64,
    pub generation: String,
}
impl Repository {
    pub fn meta_connection(&self, account: &str) -> Result<Option<VerifiedConnection>, String> {
        self.connection.query_row("SELECT account,phone_id,waba_id,display_phone,token,expires,generation FROM attendant_meta_connections WHERE account=$1",params![account],|r|Ok(VerifiedConnection{account:r.get(0)?,phone_id:r.get(1)?,waba_id:r.get(2)?,display_phone:r.get(3)?,token:r.get(4)?,expires:r.get(5)?,generation:r.get(6)?})).optional().map_err(error)
    }
    pub fn meta_account(&self, phone: &str) -> Result<Option<String>, String> {
        self.connection.query_row("SELECT account FROM attendant_meta_connections WHERE phone_id=$1 AND (expires=0 OR expires>$2)",params![phone,now()],|r|r.get(0)).optional().map_err(error)
    }
    pub fn meta_attempt(&mut self, account: &str) -> Result<String, String> {
        let nonce = random();
        self.connection.execute("INSERT INTO attendant_meta_attempts VALUES($1,$2,$3) ON CONFLICT(account) DO UPDATE SET digest=excluded.digest,expires=excluded.expires",params![account,digest(&nonce),now()+600]).map_err(error)?;
        Ok(nonce)
    }
    pub fn consume_meta_attempt(&mut self, account: &str, nonce: &str) -> Result<(), String> {
        let count = self
            .connection
            .execute(
                "DELETE FROM attendant_meta_attempts WHERE account=$1 AND digest=$2 AND expires>$3",
                params![account, digest(nonce), now()],
            )
            .map_err(error)?;
        if count != 1 {
            return Err("Conexão expirada. Tente novamente.".into());
        }
        Ok(())
    }
    /// Only called with identifiers and token validated against Meta, never a typed phone.
    pub fn save_meta_connection(&mut self, c: &VerifiedConnection) -> Result<(), String> {
        if !numeric_id(&c.phone_id) || !numeric_id(&c.waba_id) {
            return Err("Conexão inválida.".into());
        }
        self.connection.execute("INSERT INTO attendant_meta_connections VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(account) DO UPDATE SET phone_id=excluded.phone_id,waba_id=excluded.waba_id,display_phone=excluded.display_phone,token=excluded.token,expires=excluded.expires,generation=excluded.generation,connected=excluded.connected",params![c.account,c.phone_id,c.waba_id,c.display_phone,c.token,c.expires,c.generation,now()]).map_err(|_|"Este WhatsApp já está vinculado ou a conexão não pôde ser salva.".to_owned())?;
        Ok(())
    }
    pub fn disconnect_meta(&mut self, account: &str) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(error)?;
        tx.execute("UPDATE attendant_meta_jobs SET state='blocked',payload='',lease_until=0 WHERE account=$1 AND state IN('queued','running')",params![account]).map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_meta_connections WHERE account=$1",
            params![account],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM attendant_meta_attempts WHERE account=$1",
            params![account],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }

    pub fn validate_meta_grant(&self, grant: &Grant) -> Result<VerifiedConnection, String> {
        let c = self
            .meta_connection(&grant.account)?
            .ok_or("Conexão indisponível.")?;
        if c.phone_id != grant.phone_id
            || c.generation != grant.generation
            || (c.expires != 0 && c.expires <= now())
        {
            return Err("Conexão indisponível.".into());
        }
        Ok(c)
    }
    /// Lease + provider retry: never acknowledge failed delivery, never forward completed duplicates.
    pub fn claim_meta_message(&mut self, account: &str, message: &str) -> Result<bool, String> {
        self.connection
            .execute(
                "DELETE FROM attendant_meta_receipts WHERE created<$1",
                params![now() - 7 * 86400],
            )
            .map_err(error)?;
        let tx = self.connection.transaction().map_err(error)?;
        let claimed:Option<String>=tx.query_row("INSERT INTO attendant_meta_receipts VALUES($1,$2,FALSE,$3,$4) ON CONFLICT(message_id) DO UPDATE SET lease_until=excluded.lease_until WHERE NOT attendant_meta_receipts.delivered AND attendant_meta_receipts.lease_until<=$4 AND attendant_meta_receipts.account=$2 RETURNING message_id",params![message,account,now()+45,now()],|r|r.get(0)).optional().map_err(error)?;
        if claimed.is_some() {
            tx.commit().map_err(error)?;
            return Ok(true);
        }
        let delivered: bool = tx
            .query_row(
                "SELECT delivered FROM attendant_meta_receipts WHERE message_id=$1 AND account=$2",
                params![message, account],
                |r| r.get(0),
            )
            .map_err(error)?;
        tx.commit().map_err(error)?;
        if delivered {
            Ok(false)
        } else {
            Err("Entrega em andamento.".into())
        }
    }
    pub fn finish_meta_message(
        &self,
        account: &str,
        message: &str,
        delivered: bool,
    ) -> Result<(), String> {
        self.connection.execute("UPDATE attendant_meta_receipts SET delivered=($3::bigint<>0),lease_until=0 WHERE message_id=$1 AND account=$2",params![message,account,delivered]).map_err(error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signatures_encryption_and_grants_cannot_cross_accounts_or_be_replayed_after_expiry() {
        let secret = "test-app-secret";
        let signature = format!(
            "sha256={}",
            hex(&mac(secret, b"body").finalize().into_bytes())
        );
        assert!(verify_webhook(secret, &signature, b"body"));
        assert!(!verify_webhook(secret, &signature, b"tampered"));
        assert!(!verify_webhook(secret, "sha256=bad", b"body"));
        let key = "ab".repeat(32);
        let encrypted = seal(&key, "a", "access-token").unwrap();
        assert!(!encrypted.contains("access-token"));
        assert_eq!(open(&key, "a", &encrypted).unwrap(), "access-token");
        assert!(open(&key, "b", &encrypted).is_err());
        let grant = Grant {
            account: "a".into(),
            phone_id: "123".into(),
            generation: "g".into(),
            message_id: "m".into(),
            recipient: "55".into(),
            expires: 1300,
        };
        let token = issue(secret, &grant).unwrap();
        assert_eq!(verify(secret, &token, 1000).unwrap().account, "a");
        assert!(verify(secret, &token, 1300).is_err());
        assert!(verify("wrong", &token, 1000).is_err());
        assert!(verify(secret, &token.replace("nmc_", "nms_"), 1000).is_err());
    }
    #[test]
    fn connections_are_unique_and_disconnect_invalidates_existing_grants() {
        let mut r = Repository::open(numamatsu_storage::test_connection("meta").unwrap()).unwrap();
        let a = VerifiedConnection {
            account: "a".into(),
            phone_id: "123".into(),
            waba_id: "456".into(),
            display_phone: "+55".into(),
            token: "encrypted".into(),
            expires: 0,
            generation: random(),
        };
        r.save_meta_connection(&a).unwrap();
        let b = VerifiedConnection {
            account: "b".into(),
            generation: random(),
            ..a
        };
        assert!(r.save_meta_connection(&b).is_err());
        assert_eq!(r.meta_account("123").unwrap().as_deref(), Some("a"));
        let grant = Grant {
            account: "a".into(),
            phone_id: "123".into(),
            generation: r.meta_connection("a").unwrap().unwrap().generation,
            message_id: "m".into(),
            recipient: "55".into(),
            expires: now() + 300,
        };
        assert!(r.validate_meta_grant(&grant).is_ok());
        assert!(r.claim_meta_message("a", "m").unwrap());
        assert!(r.claim_meta_message("a", "m").is_err());
        r.finish_meta_message("a", "m", false).unwrap();
        assert!(r.claim_meta_message("a", "m").unwrap());
        r.finish_meta_message("a", "m", true).unwrap();
        assert!(!r.claim_meta_message("a", "m").unwrap());
        let nonce = r.meta_attempt("a").unwrap();
        assert!(r.consume_meta_attempt("b", &nonce).is_err());
        r.consume_meta_attempt("a", &nonce).unwrap();
        assert!(r.consume_meta_attempt("a", &nonce).is_err());
        r.disconnect_meta("a").unwrap();
        assert!(r.validate_meta_grant(&grant).is_err());
        assert!(r.meta_account("123").unwrap().is_none());
    }
}
