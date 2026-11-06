use super::{
    client::InterClient,
    repository::{self, Repository, Reservation},
    *,
};
use serde_json::{json, Value};
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn production_enabled() -> bool {
    std::env::var("NUMAMATSU_INTER_PRODUCTION_ENABLED").is_ok_and(|v| v == "1")
}
pub fn status(a: &str) -> Result<ConnectionStatus, Error> {
    let mut status = ConnectionStatus {
        public_checkout_simulated: true,
        production_charges_enabled: production_enabled(),
        ..Default::default()
    };
    if let Some((c, updated)) = Repository::configured()?.configuration(a)? {
        status.configured = true;
        status.environment = c.environment;
        status.client_id = c.client_id;
        status.pix_key_masked = mask(&c.pix_key);
        status.bank_account_masked = mask(&c.bank_account);
        status.updated = updated;
    }
    Ok(status)
}
fn mask(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!(
            "••••{}",
            s.chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<String>()
        )
    }
}
pub async fn check_connection(a: &str) -> Result<(), Error> {
    let (c, _) = Repository::configured()?
        .configuration(a)?
        .ok_or(Error::Configuration)?;
    InterClient::new(c)?.check_connection().await
}
/// Backend-only: public demo checkout must never call this service.
pub async fn create(
    a: &str,
    input: CreateInput,
    item_name: &str,
    amount: i64,
) -> Result<Charge, Error> {
    if !valid_id(&input.request_id)
        || !valid_id(&input.item_id)
        || !(1..=99_999_999_999).contains(&amount)
    {
        return Err(Error::Configuration);
    }
    let (name, cpf) =
        crate::domain::buyer(&input.payer_name, &input.cpf).map_err(|_| Error::Configuration)?;
    let mut repository = Repository::configured()?;
    let (c, _) = repository.configuration(a)?.ok_or(Error::Configuration)?;
    if c.environment == Environment::Production && !production_enabled() {
        return Err(Error::ProductionDisabled);
    }
    let expires = crate::infrastructure::now() + 1800;
    let payload = json!({"calendario":{"expiracao":1800},"devedor":{"cpf":cpf,"nome":name},"valor":{"original":format!("{}.{:02}",amount/100,amount%100),"modalidadeAlteracao":0},"chave":c.pix_key,"solicitacaoPagador":item_name.chars().take(120).collect::<String>()});
    let request_hash = repository::hash(&json!([input.item_id, name, cpf]).to_string());
    let reservation = repository.reserve(
        a,
        &input.request_id,
        &Reservation {
            item_id: input.item_id,
            txid: format!(
                "NM{}",
                &repository::hash(&json!([a, input.request_id]).to_string())[..32]
            ),
            identity_hash: repository::identity(&c),
            request_hash,
            payload: payload.to_string(),
            amount,
            expires,
        },
    )?;
    let client = InterClient::new(c.clone())?;
    match client.get(&reservation.txid).await {
        Ok(bank) => validate(&input.request_id, &reservation, &c, &bank),
        Err(Error::NotFound) => {
            if reservation.expires <= crate::infrastructure::now() {
                return Err(Error::Conflict);
            }
            // PUT with the original txid and immutable payload, including after a timeout.
            client
                .create(
                    &reservation.txid,
                    &serde_json::from_str::<Value>(&reservation.payload)
                        .map_err(|_| Error::Storage)?,
                )
                .await?;
            validate(
                &input.request_id,
                &reservation,
                &c,
                &client.get(&reservation.txid).await?,
            )
        }
        Err(e) => Err(e),
    }
}
pub async fn refresh(a: &str, id: &str) -> Result<Charge, Error> {
    if !valid_id(id) {
        return Err(Error::NotFound);
    }
    let repository = Repository::configured()?;
    let r = repository.reservation(a, id)?;
    let (c, _) = repository.configuration(a)?.ok_or(Error::Configuration)?;
    if repository::identity(&c) != r.identity_hash {
        return Err(Error::Conflict);
    }
    let bank = InterClient::new(c.clone())?.get(&r.txid).await?;
    validate(id, &r, &c, &bank)
}
fn validate(id: &str, r: &Reservation, c: &Configuration, v: &Value) -> Result<Charge, Error> {
    if v["txid"].as_str() != Some(&r.txid)
        || v["chave"].as_str() != Some(&c.pix_key)
        || v["valor"]["original"]
            .as_str()
            .and_then(|s| crate::domain::decimal(s).ok())
            != Some(r.amount)
    {
        return Err(Error::InvalidResponse);
    }
    let expires_at = bank_expiration(v, &r.payload)?;
    let status = v["status"].as_str().ok_or(Error::InvalidResponse)?;
    let state = match status {
        "ATIVA" => {
            if expires_at <= crate::infrastructure::now() {
                "expired"
            } else {
                "active"
            }
        }
        "CONCLUIDA" => "paid",
        "REMOVIDA_PELO_USUARIO_RECEBEDOR" | "REMOVIDA_PELO_PSP" => "removed",
        _ => return Err(Error::InvalidResponse),
    };
    let mut received = 0i64;
    let mut ids = std::collections::HashSet::new();
    if v.get("pix")
        .is_some_and(|value| !value.is_null() && !value.is_array())
    {
        return Err(Error::InvalidResponse);
    }
    if let Some(receipts) = v["pix"].as_array() {
        for pix in receipts {
            let e2e = pix["endToEndId"].as_str().ok_or(Error::InvalidResponse)?;
            if pix.get("devolucoes").is_some_and(|value| {
                !value.is_null() && !matches!(value,Value::Array(refunds) if refunds.is_empty())
            }) || pix
                .get("chave")
                .is_some_and(|value| !value.is_null() && value.as_str() != Some(c.pix_key.as_str()))
            {
                return Err(Error::InvalidResponse);
            }
            if e2e.len() != 32
                || !e2e.bytes().all(|b| b.is_ascii_alphanumeric())
                || !ids.insert(e2e)
                || pix["txid"].as_str() != Some(&r.txid)
                || pix["devolucoes"].as_array().is_some_and(|v| !v.is_empty())
            {
                return Err(Error::InvalidResponse);
            }
            received = received
                .checked_add(
                    pix["valor"]
                        .as_str()
                        .and_then(|s| crate::domain::decimal(s).ok())
                        .filter(|amount| *amount > 0)
                        .ok_or(Error::InvalidResponse)?,
                )
                .ok_or(Error::InvalidResponse)?;
        }
    }
    if state == "paid" && received != r.amount {
        return Err(Error::InvalidResponse);
    }
    let code = v["pixCopiaECola"].as_str().unwrap_or("");
    if code.len() > 2048 || (state == "active" && code.is_empty()) {
        return Err(Error::InvalidResponse);
    }
    let qr = if code.is_empty() {
        String::new()
    } else {
        let svg = qrcode::QrCode::new(code.as_bytes())
            .map_err(|_| Error::InvalidResponse)?
            .render::<qrcode::render::svg::Color>()
            .build();
        format!(
            "data:image/svg+xml,{}",
            svg.bytes().map(|b| format!("%{b:02X}")).collect::<String>()
        )
    };
    Ok(Charge {
        id: id.into(),
        item_id: r.item_id.clone(),
        txid: r.txid.clone(),
        environment: c.environment,
        amount_cents: r.amount,
        state: state.into(),
        bank_status: status.into(),
        pix_copy_paste: code.into(),
        qr_data_uri: qr,
        received_cents: received,
        paid: state == "paid",
        expires_at,
        updated: crate::infrastructure::now(),
    })
}

/// Bank timestamps are authoritative; a delayed submission must not expire at reservation time.
fn bank_expiration(bank: &Value, request: &str) -> Result<i64, Error> {
    let creation = bank["calendario"]["criacao"]
        .as_str()
        .ok_or(Error::InvalidResponse)?;
    let created =
        time::OffsetDateTime::parse(creation, &time::format_description::well_known::Rfc3339)
            .map_err(|_| Error::InvalidResponse)?
            .unix_timestamp();
    let seconds = match bank["calendario"].get("expiracao") {
        Some(value) => value.as_i64().ok_or(Error::InvalidResponse)?,
        None => serde_json::from_str::<Value>(request)
            .ok()
            .and_then(|v| v["calendario"]["expiracao"].as_i64())
            .ok_or(Error::InvalidResponse)?,
    };
    if seconds <= 0 {
        return Err(Error::InvalidResponse);
    }
    created.checked_add(seconds).ok_or(Error::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Configuration, Reservation, Value) {
        let c = Configuration {
            pix_key: "key".into(),
            ..Default::default()
        };
        let r = Reservation {
            item_id: "item".into(),
            txid: "NM01234567890123456789012345678901".into(),
            identity_hash: String::new(),
            request_hash: String::new(),
            payload: String::new(),
            amount: 1000,
            expires: i64::MAX,
        };
        let bank = json!({"calendario":{"criacao":"2026-11-06T12:00:00Z","expiracao":1800},"txid":r.txid,"chave":"key","valor":{"original":"10.00"},"status":"CONCLUIDA","pix":[{"txid":r.txid,"endToEndId":"E0000000000000000000000000000000","valor":"10.00"}]});
        (c, r, bank)
    }
    #[test]
    fn settlement_requires_matching_bank_data_and_receipts() {
        let (c, r, mut bank) = fixture();
        assert!(validate("id", &r, &c, &bank).unwrap().paid);
        bank["pix"][0]["valor"] = json!("9.99");
        assert_eq!(
            validate("id", &r, &c, &bank).unwrap_err(),
            Error::InvalidResponse
        );
        bank["pix"][0]["valor"] = json!("10.00");
        bank["chave"] = json!("another-owner");
        assert!(validate("id", &r, &c, &bank).is_err());
        bank["chave"] = json!("key");
        bank["pix"][0]["devolucoes"] = json!([{}]);
        assert!(validate("id", &r, &c, &bank).is_err());
    }
    #[test]
    fn expiration_uses_bank_creation_and_duration_instead_of_local_reservation() {
        let (c, mut r, mut bank) = fixture();
        let created = time::OffsetDateTime::now_utc() - time::Duration::seconds(60);
        bank["calendario"]["criacao"] = json!(format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            created.year(),
            u8::from(created.month()),
            created.day(),
            created.hour(),
            created.minute(),
            created.second()
        ));
        bank["status"] = json!("ATIVA");
        bank["pix"] = json!([]);
        bank["pixCopiaECola"] = json!("bank-pix-test-code");
        r.expires = 0;
        let charge = validate("id", &r, &c, &bank).unwrap();
        assert_eq!(charge.state, "active");
        assert_eq!(charge.expires_at, created.unix_timestamp() + 1800);
        r.expires = i64::MAX;
        bank["calendario"]["expiracao"] = json!(30);
        assert_eq!(validate("id", &r, &c, &bank).unwrap().state, "expired");
    }
    #[test]
    fn missing_or_invalid_bank_calendar_does_not_fabricate_expiration() {
        let (c, mut r, mut bank) = fixture();
        bank["calendario"]
            .as_object_mut()
            .unwrap()
            .remove("expiracao");
        r.payload = json!({"calendario":{"expiracao":1800}}).to_string();
        assert_eq!(bank_expiration(&bank, &r.payload).unwrap(), 1793968200);
        for invalid in [
            json!(0),
            json!(-1),
            json!("1800"),
            json!(null),
            json!(i64::MAX),
        ] {
            bank["calendario"]["expiracao"] = invalid;
            assert!(validate("id", &r, &c, &bank).is_err());
        }
        bank["calendario"]["expiracao"] = json!(1800);
        bank["calendario"]["criacao"] = json!("invalid-date");
        assert!(validate("id", &r, &c, &bank).is_err());
    }
    #[test]
    fn malformed_receipts_refunds_or_a_different_receiver_cannot_confirm_payment() {
        let (c, r, original) = fixture();
        for invalid in [json!({}), json!("receipt")] {
            let mut bank = original.clone();
            bank["pix"] = invalid;
            assert!(validate("id", &r, &c, &bank).is_err());
        }
        for invalid in [json!({"valor":"10.00"}), json!("refund"), json!(true)] {
            let mut bank = original.clone();
            bank["pix"][0]["devolucoes"] = invalid;
            assert!(validate("id", &r, &c, &bank).is_err());
        }
        let mut bank = original.clone();
        bank["pix"][0]["chave"] = json!("different-receiver");
        assert!(validate("id", &r, &c, &bank).is_err());
        bank = original.clone();
        bank["pix"][0]["valor"] = json!("0.00");
        assert!(validate("id", &r, &c, &bank).is_err());
        bank = original;
        bank["pix"][0]["chave"] = json!("key");
        bank["pix"][0]["devolucoes"] = json!([]);
        assert!(validate("id", &r, &c, &bank).unwrap().paid);
    }
    #[test]
    fn ids_do_not_accept_paths_or_query_parameters() {
        assert!(!valid_id("../another-tenant"));
        assert!(!valid_id("?id=whatever"));
        assert!(valid_id("012345678901234567890123456789ab"));
    }
}
