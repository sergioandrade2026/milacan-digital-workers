use numamatsu_wms::{
    domain::{payload, public_ip, validate_url},
    infrastructure::{Dispatch, Repository},
};
use std::time::Duration;
fn permitted(account: &str) -> bool {
    numamatsu_core::runtime::database::Database::configured()
        .and_then(|db| numamatsu_core::module_registry::public_access(&db, account, "wms"))
        .is_ok()
}
enum SendFailure {
    Cancelled,
    Failed,
    Uncertain,
}
fn ready(job: &Dispatch) -> bool {
    permitted(&job.account)
        && super::catalog::active(&job.account, &job.item.id)
        && Repository::configured()
            .and_then(|r| r.can_dispatch(&job.account, &job.item.id, &job.request_id))
            .unwrap_or(false)
}
async fn send(job: &Dispatch) -> Result<u16, SendFailure> {
    let url = validate_url(&job.supplier.url).map_err(|_| SendFailure::Failed)?;
    let host = url
        .host_str()
        .ok_or(SendFailure::Failed)?
        .trim_matches(['[', ']'])
        .to_owned();
    let addresses: Vec<_> = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((host.as_str(), 443)),
    )
    .await
    .map_err(|_| SendFailure::Failed)?
    .map_err(|_| SendFailure::Failed)?
    .collect();
    if addresses.is_empty() || addresses.iter().any(|a| !public_ip(a.ip())) {
        return Err(SendFailure::Failed);
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .resolve_to_addrs(&host, &addresses)
        .build()
        .map_err(|_| SendFailure::Failed)?;
    let mut request = client.post(url);
    for (key, value) in &job.supplier.headers {
        request = request.header(key, value);
    }
    let body = payload(
        job.supplier.body.clone(),
        &job.item,
        &job.account,
        &job.request_id,
    );
    // Reusing this ID lets a supplier deduplicate a request if processing outlives delivery.
    if !ready(job) {
        return Err(SendFailure::Cancelled);
    }
    let response = request
        .header("Idempotency-Key", &job.request_id)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            if e.is_connect() || e.is_builder() {
                SendFailure::Failed
            } else {
                SendFailure::Uncertain
            }
        })?;
    Ok(response.status().as_u16())
}
pub async fn dispatch(job: Dispatch) -> Result<String, String> {
    let (status, code) = if !ready(&job) {
        ("cancelled", None)
    } else {
        match send(&job).await {
            Ok(code) if (200..300).contains(&code) => ("succeeded", Some(code)),
            Ok(code) => ("failed", Some(code)),
            Err(SendFailure::Uncertain) => ("uncertain", None),
            Err(SendFailure::Failed) => ("failed", None),
            Err(SendFailure::Cancelled) => ("cancelled", None),
        }
    };
    Repository::configured()?.finish(&job.account, &job.request_id, status, code)?;
    match status{
        "succeeded"=>Ok("Solicitação recebida pelo fornecedor. O saldo só muda quando você registrar a entrada.".into()),
        "uncertain"=>Err("Não foi possível confirmar o recebimento. O automático foi pausado; consulte o fornecedor antes de reenviar.".into()),
        "cancelled"=>Err("Envio cancelado: confira o saldo, o modo automático e a disponibilidade do módulo.".into()),
        _=>Err("O POST não foi aceito. Confira o endereço e a configuração do fornecedor no histórico de envios.".into())
    }
}
async fn cycle() -> Result<(), String> {
    let mut repo = Repository::configured()?;
    repo.recover_stale()?;
    let mut jobs = tokio::task::JoinSet::new();
    let mut synced = std::collections::HashMap::new();
    for (account, id) in repo.due()? {
        if !*synced
            .entry(account.clone())
            .or_insert_with(|| super::catalog::sync(&account).is_ok())
        {
            repo.defer(&account, &id)?;
            continue;
        }
        if !permitted(&account) {
            repo.defer(&account, &id)?;
            continue;
        }
        match repo.claim(&account, &id, true) {
            Ok(job) => {
                jobs.spawn(async move {
                    let _ = dispatch(job).await;
                });
            }
            Err(_) => repo.defer(&account, &id)?,
        }
        if jobs.len() >= 4 {
            let _ = jobs.join_next().await;
        }
    }
    while jobs.join_next().await.is_some() {}
    Ok(())
}
pub fn start() -> Result<(), String> {
    Repository::configured()?;
    std::thread::Builder::new()
        .name("stock-replenishment".into())
        .spawn(|| {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                eprintln!("Stock scheduler unavailable");
                return;
            };
            loop {
                if runtime.block_on(cycle()).is_err() {
                    eprintln!("Stock scheduler cycle deferred; will retry.");
                }
                std::thread::sleep(Duration::from_secs(30));
            }
        })
        .map_err(|_| "Não foi possível iniciar o agendador de estoque.".to_owned())?;
    Ok(())
}
