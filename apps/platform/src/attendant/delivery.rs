//! A small durable worker pool keeps a slow conversation from delaying other tenants.
use numamatsu_commercial_attendant::infrastructure::{
    delivery::Job,
    meta::{issue, open, Grant},
    now, Repository,
};
use serde_json::{json, Value};
use std::time::Duration;
async fn dispatch(job: Job) {
    let outcome=async {
        let config=super::meta::server::Config::load().map_err(|_|"queued")?;
        let repo=Repository::configured().map_err(|_|"queued")?;
        let grant=Grant{account:job.account.clone(),phone_id:job.phone_id.clone(),generation:job.generation.clone(),message_id:job.message_id.clone(),recipient:job.recipient.clone(),expires:now()+300};
        let connection=repo.meta_connection(&job.account).map_err(|_|"queued")?.ok_or("blocked")?;
        if connection.phone_id!=grant.phone_id || connection.generation!=grant.generation || connection.expires!=0 && connection.expires<=now(){return Err("blocked")}
        if let Err(error)=super::api::ensure_access(&repo,&job.account,"whatsapp"){
            return Err(if matches!(error,dioxus::prelude::ServerFnError::ServerError{code:403,..}){"blocked"}else{"queued"})
        }
        if repo.meta_reply_sent(&job.account,&job.message_id).map_err(|_|"queued")?{return Ok(())}
        drop(repo); // Release the database connection while n8n runs.
        let message:Value=serde_json::from_str(&open(&config.encryption_key,&job.account,&job.payload).map_err(|_|"failed")?).map_err(|_|"failed")?;
        let token=issue(&config.secret,&grant).map_err(|_|"failed")?;
        let event=json!({"version":2,"event_id":job.message_id,"company_id":job.account,"phone_number_id":job.phone_id,"from":job.recipient,"message":message,"context_token":token});
        let client=reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(95)).build().map_err(|_|"queued")?;
        let response=client.post(&config.n8n_url).header("x-numamatsu-webhook-key",&config.n8n_key).json(&event).send().await.map_err(|_|"queued")?;
        if !response.status().is_success(){return Err("queued")}
        // An immediate n8n acknowledgement is not proof of a delivered reply.
        if !Repository::configured().and_then(|r|r.meta_reply_sent(&job.account,&job.message_id)).map_err(|_|"queued")?{return Err("queued")}
        Ok(())
    }.await;
    if let Ok(mut repo) = Repository::configured() {
        let state = outcome.err().unwrap_or("delivered");
        if repo.finish_meta_job(&job, state).is_err() {
            eprintln!("WhatsApp delivery outcome could not be saved; the lease will be retried.");
        }
    }
}
pub fn start() -> Result<(), String> {
    Repository::configured()?;
    for index in 0..4 {
        std::thread::Builder::new()
            .name(format!("whatsapp-delivery-{index}"))
            .spawn(|| {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!("WhatsApp delivery worker unavailable.");
                        return;
                    }
                };
                runtime.block_on(async {
                    loop {
                        // A paused/unconfigured provider leaves durable messages queued.
                        if super::meta::server::Config::load().is_ok() {
                            let next = Repository::configured().and_then(|mut r| r.next_meta_job());
                            if let Ok(Some(job)) = next {
                                dispatch(job).await;
                                continue;
                            }
                        }
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                });
            })
            .map_err(|_| "Não foi possível iniciar o atendimento do WhatsApp.".to_owned())?;
    }
    Ok(())
}
