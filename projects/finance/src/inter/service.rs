use super::{
    client::InterClient,
    repository::{self, Repository, Reservation},
    *,
};
use serde_json::{json, Value};
static ISSUE_POLICY: std::sync::OnceLock<fn(&str) -> bool> = std::sync::OnceLock::new();
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn status(a: &str) -> Result<ConnectionStatus, Error> {
    let mut status = ConnectionStatus {
        public_checkout_simulated: true,
        production_charges_enabled: false,
        ..Default::default()
    };
    if let Some((c, updated)) = Repository::configured()?.configuration(a)? {
        status.configured = c.has_credentials();
        status.mode = c.mode;
        status.public_checkout_simulated = c.mode == PaymentMode::Test;
        status.production_charges_enabled =
            c.mode == PaymentMode::Production && c.environment == Environment::Production;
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
/// Reserve the order before contacting the bank; an interrupted request remains in the durable queue.
pub async fn create(
    a: &str,
    input: CreateInput,
    item_name: &str,
    amount: i64,
    kind: &str,
    discount: i64,
) -> Result<Charge, Error> {
    let id = reserve_checkout(a, input, item_name, amount, kind, discount)?;
    synchronize(a, &id).await
}
pub fn reserve_checkout(
    a: &str,
    input: CreateInput,
    item_name: &str,
    amount: i64,
    kind: &str,
    discount: i64,
) -> Result<String, Error> {
    if !valid_id(&input.request_id)
        || !valid_id(&input.item_id)
        || !(1..=99_999_999_999).contains(&amount)
        || discount < 0
        || !matches!(kind, "product" | "service")
    {
        return Err(Error::Configuration);
    }
    let (name, cpf) =
        crate::domain::buyer(&input.payer_name, &input.cpf).map_err(|_| Error::Configuration)?;
    let mut repo = Repository::configured()?;
    let (c, _) = repo.configuration(a)?.ok_or(Error::Configuration)?;
    c.validate().map_err(|_| Error::Configuration)?;
    if c.environment == Environment::Production && c.mode != PaymentMode::Production {
        return Err(Error::ProductionDisabled);
    }
    let expires = crate::infrastructure::now() + i64::from(c.expiration_seconds);
    let payload = json!({"calendario":{"expiracao":c.expiration_seconds},"devedor":{"cpf":cpf,"nome":name},"valor":{"original":format!("{}.{:02}",amount/100,amount%100),"modalidadeAlteracao":0},"chave":c.pix_key,"solicitacaoPagador":item_name.chars().take(120).collect::<String>()});
    let reservation = repository::Reservation {
        item_id: input.item_id.clone(),
        txid: format!(
            "NM{}",
            &repository::hash(&json!([a, input.request_id]).to_string())[..32]
        ),
        identity_hash: repository::identity(&c),
        request_hash: repository::hash(&json!([input.item_id, name, cpf]).to_string()),
        payload: payload.to_string(),
        amount,
        expires,
    };
    repo.reserve_order(
        a,
        &input.request_id,
        &reservation,
        Some(&OrderDetails {
            name: item_name.into(),
            kind: kind.into(),
            buyer: name,
            discount,
        }),
    )?;
    Ok(input.request_id)
}
pub async fn refresh(a: &str, id: &str) -> Result<Charge, Error> {
    synchronize(a, id).await
}
pub async fn synchronize(a: &str, id: &str) -> Result<Charge, Error> {
    if !valid_id(id) {
        return Err(Error::NotFound);
    }
    let mut repo = Repository::configured()?;
    let r = repo.reservation(a, id)?;
    let prepared = repo
        .charge_configuration(a, &r.identity_hash)
        .and_then(|c| super::client::cached(a, c.clone()).map(|client| (c, client)));
    let (c, client) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            if let Ok(lease) = repo.lease(a, id) {
                let _ = repo.defer(a, id, &lease, &error, 300);
            }
            return Err(error);
        }
    };
    synchronize_with(
        &mut repo,
        a,
        id,
        &c,
        &client,
        ISSUE_POLICY.get().copied().unwrap_or(|_| false),
    )
    .await
}
async fn synchronize_with(
    repo: &mut Repository,
    a: &str,
    id: &str,
    c: &Configuration,
    client: &InterClient,
    may_issue: fn(&str) -> bool,
) -> Result<Charge, Error> {
    let r = repo.reservation(a, id)?;
    let lease = repo.lease(a, id)?;
    let result = async {
        let mut bank = match client.get(&r.txid).await {
            Ok(bank) => bank,
            Err(Error::NotFound) => {
                let current = repo.configuration(a)?.map(|(c, _)| c);
                let may_create = may_issue(a)
                    && current.as_ref().is_some_and(|current| {
                        repository::identity(current) == r.identity_hash
                            && (current.environment == Environment::Sandbox
                                || current.mode == PaymentMode::Production)
                    });
                if may_create && !repo.can_issue(a, id)? {
                    return Err(Error::Unavailable);
                }
                if !may_create || r.expires <= crate::infrastructure::now() {
                    repo.absent(
                        a,
                        id,
                        &lease,
                        if may_create { "expired" } else { "removed" },
                    )?;
                    return Err(Error::NotFound);
                }
                let created = client
                    .create(
                        &r.txid,
                        &serde_json::from_str::<Value>(&r.payload).map_err(|_| Error::Storage)?,
                    )
                    .await?;
                if let Some(code) = created["pixCopiaECola"].as_str() {
                    if created
                        .get("txid")
                        .is_some_and(|v| !v.is_null() && v.as_str() != Some(r.txid.as_str()))
                        || created
                            .get("chave")
                            .is_some_and(|v| !v.is_null() && v.as_str() != Some(c.pix_key.as_str()))
                        || created["valor"].get("original").is_some_and(|v| {
                            v.as_str().and_then(|s| super::protocol::cents(s).ok())
                                != Some(r.amount)
                        })
                    {
                        return Err(Error::InvalidResponse);
                    }
                    repo.remember_code(a, id, &lease, code)?;
                }
                client.get(&r.txid).await?
            }
            Err(e) => return Err(e),
        };
        if bank["pixCopiaECola"].as_str().is_none_or(str::is_empty) {
            let code = repo.saved_code(a, id)?;
            if !code.is_empty() {
                bank["pixCopiaECola"] = json!(code);
            }
        }
        let charge = validate(id, &r, c, &bank)?;
        repo.apply(a, id, &lease, &charge, c.poll_seconds)?;
        Ok(charge)
    }
    .await;
    if let Err(ref error) = result {
        let interval = if matches!(
            error,
            Error::Configuration | Error::Unauthorized | Error::InvalidResponse
        ) {
            300
        } else {
            c.poll_seconds
        };
        let _ = repo.defer(a, id, &lease, error, interval);
    }
    result
}
/// Continuous reconciliation also finishes previously created charges after Test mode is selected.
pub fn start_worker(may_issue: fn(&str) -> bool) -> Result<(), String> {
    ISSUE_POLICY
        .set(may_issue)
        .map_err(|_| "A política Pix já foi configurada.".to_string())?;
    std::thread::Builder::new()
        .name("inter-pix-reconciliation".into())
        .spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("Inter runtime");
            runtime.block_on(async {
                loop {
                    let batch = Repository::configured()
                        .and_then(|r| r.queue())
                        .unwrap_or_default();
                    let mut tasks = tokio::task::JoinSet::new();
                    for (a, id) in batch {
                        if tasks.len() >= 4 {
                            let _ = tasks.join_next().await;
                        }
                        tasks.spawn(async move {
                            let _ = synchronize(&a, &id).await;
                        });
                    }
                    while tasks.join_next().await.is_some() {}
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                }
            });
        })
        .map(|_| ())
        .map_err(|_| "Não foi possível iniciar a conciliação Pix.".into())
}
fn validate(id: &str, r: &Reservation, c: &Configuration, v: &Value) -> Result<Charge, Error> {
    if v["txid"].as_str() != Some(&r.txid)
        || v["chave"].as_str() != Some(&c.pix_key)
        || v["valor"]["original"]
            .as_str()
            .and_then(|s| super::protocol::cents(s).ok())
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
    let mut verified_receipts = Vec::new();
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
            verified_receipts.push(Receipt {
                received_at: parse_timestamp(
                    pix["horario"].as_str().ok_or(Error::InvalidResponse)?,
                )?,
                id: e2e.into(),
                amount: pix["valor"]
                    .as_str()
                    .and_then(|s| super::protocol::cents(s).ok())
                    .filter(|v| *v > 0)
                    .ok_or(Error::InvalidResponse)?,
            });
            received = received
                .checked_add(
                    pix["valor"]
                        .as_str()
                        .and_then(|s| super::protocol::cents(s).ok())
                        .filter(|amount| *amount > 0)
                        .ok_or(Error::InvalidResponse)?,
                )
                .ok_or(Error::InvalidResponse)?;
        }
    }
    if (state == "paid" && received != r.amount) || (state != "paid" && received != 0) {
        return Err(Error::InvalidResponse);
    }
    let created = parse_timestamp(
        v["calendario"]["criacao"]
            .as_str()
            .ok_or(Error::InvalidResponse)?,
    )?;
    if verified_receipts.iter().any(|receipt| {
        receipt.received_at < created.saturating_sub(300)
            || receipt.received_at > crate::infrastructure::now() + 300
    }) {
        return Err(Error::InvalidResponse);
    }

    let code = v["pixCopiaECola"].as_str().unwrap_or("");
    if code.len() > 2048 || (state == "active" && code.is_empty()) {
        return Err(Error::InvalidResponse);
    }
    if !code.is_empty() {
        super::protocol::br_code(code, r.amount, &r.txid)?;
    }
    let qr = if code.is_empty() {
        String::new()
    } else {
        qr_code(code)?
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
        receipts: verified_receipts,
    })
}

pub fn qr_code(code: &str) -> Result<String, Error> {
    if code.is_empty() || code.len() > 2048 {
        return Err(Error::InvalidResponse);
    }
    let svg = qrcode::QrCode::new(code.as_bytes())
        .map_err(|_| Error::InvalidResponse)?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(240, 240)
        .build();
    Ok(format!(
        "data:image/svg+xml,{}",
        svg.bytes().map(|b| format!("%{b:02X}")).collect::<String>()
    ))
}

fn parse_timestamp(value: &str) -> Result<i64, Error> {
    time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
        .map(|t| t.unix_timestamp())
        .map_err(|_| Error::InvalidResponse)
}
/// Bank timestamps are authoritative; a delayed submission must not expire at reservation time.
fn bank_expiration(bank: &Value, request: &str) -> Result<i64, Error> {
    let creation = bank["calendario"]["criacao"]
        .as_str()
        .ok_or(Error::InvalidResponse)?;
    let created = parse_timestamp(creation)?;
    let seconds = match bank["calendario"].get("expiracao") {
        Some(value) => value.as_i64().ok_or(Error::InvalidResponse)?,
        None => serde_json::from_str::<Value>(request)
            .ok()
            .and_then(|v| v["calendario"]["expiracao"].as_i64())
            .ok_or(Error::InvalidResponse)?,
    };
    if !(1..=86400).contains(&seconds) || created > crate::infrastructure::now() + 300 {
        return Err(Error::InvalidResponse);
    }
    created.checked_add(seconds).ok_or(Error::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rfc_now() -> String {
        let t = time::OffsetDateTime::now_utc();
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            t.year(),
            u8::from(t.month()),
            t.day(),
            t.hour(),
            t.minute(),
            t.second()
        )
    }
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
        let bank = json!({"calendario":{"criacao":"2026-11-06T12:00:00Z","expiracao":1800},"txid":r.txid,"chave":"key","valor":{"original":"10.00"},"status":"CONCLUIDA","pix":[{"txid":r.txid,"endToEndId":"E0000000000000000000000000000000","valor":"10.00","horario":"2026-11-06T12:00:00Z"}]});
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
        bank["pixCopiaECola"] = json!(super::super::protocol::fixture_code(1000));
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
    #[tokio::test]
    async fn durable_reconciliation_confirms_once_survives_test_switch_and_blocks_simulated_confirmation(
    ) {
        use numamatsu_storage::{params, Connection};
        let id = "a".repeat(32);
        let item = "b".repeat(32);
        let txid = "NM12345678901234567890123456789012";
        let active = json!({"txid":txid,"chave":"key-test","valor":{"original":"10.00"},"calendario":{"criacao":rfc_now(),"expiracao":86400},"status":"ATIVA","pixCopiaECola":super::super::protocol::fixture_code(1000),"pix":[]});
        let mut queried = active.clone();
        queried.as_object_mut().unwrap().remove("pixCopiaECola");
        let mut paid = active.clone();
        paid["status"] = json!("CONCLUIDA");
        paid["pix"] = json!([{"endToEndId":"E0000000000000000000000000000001","txid":txid,"valor":"10.00","horario":rfc_now()}]);
        // Creation succeeds remotely but the following GET times out/fails. The next attempt must GET, never create a new txid.
        let (client, requests, task) = super::super::client::tests::fixture(vec![
            (
                200,
                r#"{"access_token":"TOKEN","token_type":"Bearer","expires_in":3600}"#.into(),
            ),
            (404, "{}".into()),
            (
                201,
                json!({"pixCopiaECola":super::super::protocol::fixture_code(1000)}).to_string(),
            ),
            (503, "{}".into()),
            (200, queried.to_string()),
            (200, paid.to_string()),
            (200, paid.to_string()),
        ])
        .await;
        let mut c = client.test_configuration();
        c.environment = Environment::Production;
        c.mode = PaymentMode::Production;
        let mut repo = Repository::test_repository();
        repo.save_configuration("merchant-a", c.clone()).unwrap();
        let reservation = repository::Reservation {
            item_id: item.clone(),
            txid: txid.into(),
            identity_hash: repository::identity(&c),
            request_hash: "buyer-item".into(),
            payload: json!({"valor":{"original":"10.00"},"calendario":{"expiracao":1800}})
                .to_string(),
            amount: 1000,
            expires: crate::infrastructure::now() + 1800,
        };
        repo.reserve_order(
            "merchant-a",
            &id,
            &reservation,
            Some(&OrderDetails {
                name: "Mesa".into(),
                kind: "product".into(),
                buyer: "Maria Silva".into(),
                discount: 100,
            }),
        )
        .unwrap();
        assert_eq!(
            synchronize_with(&mut repo, "merchant-a", &id, &c, &client, |_| true)
                .await
                .unwrap_err(),
            Error::Unavailable
        );
        let schema: String = repo
            .test_connection()
            .query_row("SELECT current_schema()", params![], |r| r.get(0))
            .unwrap();
        let mut finance = crate::infrastructure::Repository::in_test_schema(&schema);
        assert!(finance
            .confirm_simulation("merchant-a", &id, &item)
            .is_err());
        assert_eq!(finance.report("merchant-a", 30).unwrap().count, 0);
        synchronize_with(&mut repo, "merchant-a", &id, &c, &client, |_| true)
            .await
            .unwrap();
        assert!(!repo
            .public_payment("merchant-a", &id, &item)
            .unwrap()
            .code
            .is_empty());
        let before = repo.lease("merchant-a", &id).unwrap();
        assert_eq!(repo.lease("merchant-a", &id).unwrap_err(), Error::Busy);
        repo.defer("merchant-a", &id, &before, &Error::Unavailable, 15)
            .unwrap();
        // Turn Test on while an existing real Pix is waiting. It must still settle, without entering test BI.
        let mut test = c.clone();
        test.mode = PaymentMode::Test;
        repo.save_configuration("merchant-a", test).unwrap();
        synchronize_with(&mut repo, "merchant-a", &id, &c, &client, |_| true)
            .await
            .unwrap();
        assert!(repo.public_payment("merchant-a", &id, &item).unwrap().paid);
        assert!(repo.public_payment("merchant-b", &id, &item).is_err());
        assert_eq!(finance.report("merchant-a", 30).unwrap().count, 0);
        repo.save_configuration("merchant-a", c.clone()).unwrap();
        synchronize_with(&mut repo, "merchant-a", &id, &c, &client, |_| true)
            .await
            .unwrap();
        task.await.unwrap();
        assert_eq!(finance.report("merchant-a", 30).unwrap().count, 1);
        assert_eq!(finance.report("merchant-a", 30).unwrap().revenue, 1000);
        assert_eq!(
            repo.test_connection()
                .query_row(
                    "SELECT count(*) FROM finance_inter_receipts",
                    params![],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
        assert_eq!(
            requests
                .lock()
                .await
                .iter()
                .filter(|r| r.starts_with("PUT "))
                .count(),
            1
        );
        let other = Connection::in_schema(&schema).unwrap();
        assert_eq!(
            other
                .query_row(
                    "SELECT status FROM finance_orders WHERE account=$1 AND id=$2",
                    params!["merchant-a", id],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            "paid"
        );
    }
    #[tokio::test]
    async fn paused_module_does_not_issue_a_reserved_but_uncreated_charge() {
        let (client, requests, task) = super::super::client::tests::fixture(vec![
            (
                200,
                r#"{"access_token":"TOKEN","token_type":"Bearer","expires_in":3600}"#,
            ),
            (404, "{}"),
        ])
        .await;
        let mut c = client.test_configuration();
        c.mode = PaymentMode::Production;
        c.environment = Environment::Production;
        let mut repo = Repository::test_repository();
        repo.save_configuration("merchant", c.clone()).unwrap();
        let id = "d".repeat(32);
        let r = Reservation {
            item_id: "e".repeat(32),
            txid: "NM00000000000000000000000000000000".into(),
            identity_hash: repository::identity(&c),
            request_hash: "buyer".into(),
            payload: json!({"calendario":{"expiracao":1800}}).to_string(),
            amount: 1000,
            expires: crate::infrastructure::now() + 1800,
        };
        repo.reserve_order(
            "merchant",
            &id,
            &r,
            Some(&OrderDetails {
                name: "Produto".into(),
                kind: "product".into(),
                buyer: "Maria Silva".into(),
                discount: 0,
            }),
        )
        .unwrap();
        assert_eq!(
            synchronize_with(&mut repo, "merchant", &id, &c, &client, |_| false)
                .await
                .err(),
            Some(Error::NotFound)
        );
        assert_eq!(
            repo.public_payment("merchant", &id, &r.item_id)
                .unwrap()
                .state,
            "removed"
        );
        assert!(!requests
            .lock()
            .await
            .iter()
            .any(|request| request.starts_with("PUT ")));
        task.abort();
    }
    #[test]
    fn ids_do_not_accept_paths_or_query_parameters() {
        assert!(!valid_id("../another-tenant"));
        assert!(!valid_id("?id=whatever"));
        assert!(valid_id("012345678901234567890123456789ab"));
    }
}
