//! n8n can answer one verified event. It cannot select a sender, recipient or tenant.
use dioxus::prelude::*;
use numamatsu_commercial_attendant::infrastructure::{delivery::ReplyClaim, meta::*, Repository};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplyInput {
    pub text: String,
    pub context_revision: String,
}
#[derive(Serialize)]
pub struct ReplyResult {
    pub status: &'static str,
    pub message_id: String,
}
fn invalid(message: &str) -> ServerFnError {
    super::api::failure(http::StatusCode::BAD_REQUEST, message)
}
pub(crate) async fn send(
    config: &super::meta::server::Config,
    grant: Grant,
    input: ReplyInput,
    base: &str,
) -> Result<ReplyResult, ServerFnError> {
    let text = input.text.trim();
    if text.is_empty()
        || text.chars().count() > 4096
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(invalid("Informe uma resposta com até 4096 caracteres."));
    }
    let mut repo = Repository::configured().map_err(ServerFnError::new)?;
    let connection = repo.validate_meta_grant(&grant).map_err(|_| {
        super::api::failure(http::StatusCode::UNAUTHORIZED, "Conexão indisponível.")
    })?;
    super::api::ensure_access(&repo, &grant.account, "reply")?;
    if input.context_revision.len() != 64
        || input.context_revision != super::api::current_revision(&grant.account)?
    {
        return Err(super::api::failure(
            http::StatusCode::CONFLICT,
            "O catálogo foi atualizado. Consulte o contexto novamente.",
        ));
    }
    let credentials = open(&config.encryption_key, &grant.account, &connection.token)
        .map_err(|_| ServerFnError::new("Reconecte o WhatsApp."))?;
    let credentials: Value = serde_json::from_str(&credentials)
        .map_err(|_| ServerFnError::new("Reconecte o WhatsApp."))?;
    let token = credentials["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| ServerFnError::new("Reconecte o WhatsApp."))?;
    let claim = repo.claim_meta_reply(&grant, text).map_err(|_| {
        super::api::failure(
            http::StatusCode::CONFLICT,
            "Esta resposta está em processamento ou em confirmação.",
        )
    })?;
    let ReplyClaim::Send(reply_id) = claim else {
        let ReplyClaim::Sent(provider) = claim else {
            unreachable!()
        };
        return Ok(ReplyResult {
            status: "already_sent",
            message_id: provider,
        });
    };
    let request = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|_| ServerFnError::new("Envio indisponível."))?;
    // Revalidate immediately before the external side effect.
    if repo.validate_meta_grant(&grant).is_err()
        || super::api::ensure_access(&repo, &grant.account, "reply").is_err()
    {
        repo.finish_meta_reply(&grant.account, &reply_id, "failed", "")
            .map_err(ServerFnError::new)?;
        return Err(super::api::failure(
            http::StatusCode::FORBIDDEN,
            "Atendimento indisponível.",
        ));
    }
    let response=request.post(format!("{base}/{}/{}/messages",config.version,connection.phone_id))
        .bearer_auth(token).json(&json!({"messaging_product":"whatsapp","recipient_type":"individual","to":grant.recipient,"type":"text","text":{"preview_url":false,"body":text},"context":{"message_id":grant.message_id},"biz_opaque_callback_data":reply_id})).send().await;
    let response = match response {
        Ok(r) => r,
        Err(e) => {
            let state = if e.is_connect() || e.is_builder() {
                "failed"
            } else {
                "uncertain"
            };
            repo.finish_meta_reply(&grant.account, &reply_id, state, "")
                .map_err(ServerFnError::new)?;
            return Err(super::api::failure(
                http::StatusCode::BAD_GATEWAY,
                "Não foi possível confirmar o envio.",
            ));
        }
    };
    if !response.status().is_success() {
        let status = response.status();
        let state = if status.is_client_error() {
            "failed"
        } else {
            "uncertain"
        };
        repo.finish_meta_reply(&grant.account, &reply_id, state, "")
            .map_err(ServerFnError::new)?;
        if [http::StatusCode::UNAUTHORIZED, http::StatusCode::FORBIDDEN].contains(&status) {
            repo.expire_meta_connection(&grant.account, &grant.generation)
                .map_err(ServerFnError::new)?;
        }
        return Err(super::api::failure(
            http::StatusCode::BAD_GATEWAY,
            "A Meta não confirmou o envio.",
        ));
    }
    let data = response.json::<Value>().await.ok();
    let provider = data
        .as_ref()
        .and_then(|v| v["messages"][0]["id"].as_str())
        .filter(|s| !s.is_empty() && s.len() <= 256);
    let Some(provider) = provider else {
        repo.finish_meta_reply(&grant.account, &reply_id, "uncertain", "")
            .map_err(ServerFnError::new)?;
        return Err(super::api::failure(
            http::StatusCode::BAD_GATEWAY,
            "Envio em confirmação.",
        ));
    };
    repo.finish_meta_reply(&grant.account, &reply_id, "sent", provider)
        .map_err(ServerFnError::new)?;
    repo.record(&grant.account, "whatsapp.reply", "sent")
        .map_err(ServerFnError::new)?;
    Ok(ReplyResult {
        status: "sent",
        message_id: provider.into(),
    })
}
#[post("/api/v1/attendant/responder-service")]
pub async fn responder_service(
    request: dioxus::server::axum::extract::Request,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    let result = async {
        let grant = super::meta::server::grant_from_request()?;
        let bytes = dioxus::server::axum::body::to_bytes(request.into_body(), 32 * 1024)
            .await
            .map_err(|_| invalid("Resposta inválida."))?;
        let input: ReplyInput =
            serde_json::from_slice(&bytes).map_err(|_| invalid("Resposta inválida."))?;
        let config = super::meta::server::Config::load()?;
        send(&config, grant, input, "https://graph.facebook.com").await
    }
    .await;
    let (status, data) = match result {
        Ok(data) => (
            http::StatusCode::OK,
            serde_json::to_vec(&data).unwrap_or_default(),
        ),
        Err(error) => {
            let status = if let ServerFnError::ServerError { code, .. } = &error {
                http::StatusCode::from_u16(*code).unwrap_or(http::StatusCode::INTERNAL_SERVER_ERROR)
            } else {
                http::StatusCode::SERVICE_UNAVAILABLE
            };
            (
                status,
                serde_json::to_vec(&json!({"message":"Não foi possível enviar a resposta."}))
                    .unwrap_or_default(),
            )
        }
    };
    Ok(dioxus::server::axum::response::Response::builder()
        .status(status)
        .header("cache-control", "no-store")
        .header("content-type", "application/json")
        .body(dioxus::server::axum::body::Body::from(data))
        .expect("static response headers"))
}
