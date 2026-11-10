use dioxus::prelude::*;
use numamatsu_commercial_attendant::meta::{ConnectionStatus, Signup};

#[server]
pub async fn connection() -> Result<ConnectionStatus, ServerFnError> {
    let (account, repo) = super::api::management(None, false)?;
    let c = repo.meta_connection(&account).map_err(ServerFnError::new)?;
    Ok(ConnectionStatus {
        available: server::Config::load().is_ok(),
        display_phone: c.as_ref().map(|c| c.display_phone.clone()),
        expired: c.is_some_and(|c| {
            c.expires != 0 && c.expires <= numamatsu_commercial_attendant::infrastructure::now()
        }),
    })
}
#[server]
pub async fn begin(csrf: String) -> Result<Signup, ServerFnError> {
    let (account, mut repo) = super::api::management(Some(&csrf), true)?;
    let config = server::Config::load()?;
    Ok(Signup {
        app_id: config.app_id,
        config_id: config.config_id,
        version: config.version,
        nonce: repo.meta_attempt(&account).map_err(ServerFnError::new)?,
    })
}
#[server]
pub async fn complete(
    code: String,
    phone_id: String,
    waba_id: String,
    nonce: String,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (account, mut repo) = super::api::management(Some(&csrf), true)?;
    let config = server::Config::load()?;
    repo.consume_meta_attempt(&account, &nonce)
        .map_err(ServerFnError::new)?;
    let verified = server::authorize(&config, &account, &code, &phone_id, &waba_id).await?;
    repo.save_meta_connection(&verified)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn disconnect(csrf: String) -> Result<(), ServerFnError> {
    let (account, mut repo) = super::api::management(Some(&csrf), false)?;
    repo.disconnect_meta(&account).map_err(ServerFnError::new)
}

#[cfg(feature = "server")]
pub(crate) mod server {
    use super::*;
    use numamatsu_commercial_attendant::infrastructure::{meta::*, now, Repository};
    use serde_json::{json, Value};
    pub struct Config {
        pub app_id: String,
        pub config_id: String,
        pub version: String,
        pub secret: String,
        pub verify_token: String,
        pub encryption_key: String,
        pub n8n_url: String,
        pub n8n_key: String,
    }
    impl Config {
        pub fn load() -> Result<Self, ServerFnError> {
            use numamatsu_commercial_attendant::infrastructure::integration;
            let repo = Repository::configured().map_err(ServerFnError::new)?;
            let settings = repo
                .integration_config()
                .map_err(ServerFnError::new)?
                .unwrap_or_else(integration::legacy);
            if !settings.enabled {
                return Err(ServerFnError::new(
                    "A integração oficial está pausada pela administração.",
                ));
            }
            let settings = integration::validate(settings).map_err(ServerFnError::new)?;
            let c = Self {
                app_id: settings.app_id,
                config_id: settings.config_id,
                version: settings.version,
                secret: settings.app_secret,
                verify_token: settings.verify_token,
                encryption_key: repo.integration_master_key().map_err(ServerFnError::new)?,
                n8n_url: settings.n8n_url,
                n8n_key: settings.n8n_key,
            };
            let url = reqwest::Url::parse(&c.n8n_url)
                .map_err(|_| ServerFnError::new("Endereço da integração inválido."))?;
            if !numeric_id(&c.app_id)
                || !numeric_id(&c.config_id)
                || !c.version.starts_with('v')
                || !c.version[1..]
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'.')
                || !c.version.contains('.')
                || unhex(&c.encryption_key).map_or(true, |k| k.len() != 32)
                || url.scheme() != "https"
                || url.host_str() != Some("n8n.numamatsu.site")
                || !url.username().is_empty()
                || url.password().is_some()
                || c.verify_token.len() < 32
                || c.n8n_key.len() < 32
            {
                return Err(ServerFnError::new(
                    "Revise a configuração da conexão oficial do WhatsApp.",
                ));
            }
            Ok(c)
        }
    }
    fn client() -> Result<reqwest::Client, ServerFnError> {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ServerFnError::new("Conexão indisponível."))
    }
    async fn graph(request: reqwest::RequestBuilder) -> Result<Value, ServerFnError> {
        let mut response = request.send().await.map_err(|_| {
            ServerFnError::new("Não foi possível confirmar a conexão com a Meta. Tente novamente.")
        })?;
        if !response.status().is_success() {
            return Err(ServerFnError::new("A Meta não autorizou esta operação. Confirme as permissões e a configuração do WhatsApp."));
        }
        if response.content_length().is_some_and(|n| n > 1024 * 1024) {
            return Err(ServerFnError::new("Resposta da Meta inválida."));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| ServerFnError::new("Resposta da Meta indisponível."))?
        {
            if bytes.len() + chunk.len() > 1024 * 1024 {
                return Err(ServerFnError::new("Resposta da Meta inválida."));
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| ServerFnError::new("Resposta da Meta inválida."))
    }
    fn validate_authorization(
        debug: &Value,
        app_id: &str,
        waba: &str,
        time: i64,
    ) -> Result<i64, ServerFnError> {
        let d = &debug["data"];
        let authorized = d["granular_scopes"].as_array().is_some_and(|scopes| {
            scopes.iter().any(|s| {
                s["scope"] == "whatsapp_business_management"
                    && s["target_ids"]
                        .as_array()
                        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(waba)))
            })
        });
        let scopes = d["scopes"].as_array().is_some_and(|s| {
            [
                "whatsapp_business_management",
                "whatsapp_business_messaging",
            ]
            .iter()
            .all(|required| s.iter().any(|v| v.as_str() == Some(required)))
        });
        if d["is_valid"] != true || d["app_id"].as_str() != Some(app_id) || !authorized || !scopes {
            return Err(ServerFnError::new(
                "A autorização não permite conectar este WhatsApp.",
            ));
        }
        let expires = [
            d["expires_at"].as_i64().unwrap_or(0),
            d["data_access_expires_at"].as_i64().unwrap_or(0),
        ]
        .into_iter()
        .filter(|v| *v > 0)
        .min()
        .unwrap_or(0);
        if expires != 0 && expires <= time {
            return Err(ServerFnError::new(
                "A autorização expirou. Conecte novamente.",
            ));
        }
        Ok(expires)
    }
    /// Browser session messages are useful hints, but the verified token is the
    /// authority. Only recover a missing WABA when Meta grants exactly one.
    fn authorized_waba(
        debug: &Value,
        app_id: &str,
        requested: &str,
        time: i64,
    ) -> Result<(String, i64), ServerFnError> {
        let waba = if requested.is_empty() {
            let mut targets = std::collections::BTreeSet::new();
            if let Some(scopes) = debug["data"]["granular_scopes"].as_array() {
                for scope in scopes {
                    if scope["scope"] != "whatsapp_business_management" {
                        continue;
                    }
                    if let Some(ids) = scope["target_ids"].as_array() {
                        for id in ids {
                            let id = id.as_str().filter(|id| numeric_id(id)).ok_or_else(|| {
                                ServerFnError::new(
                                    "A Meta retornou uma identificação de conta inválida.",
                                )
                            })?;
                            targets.insert(id.to_owned());
                        }
                    }
                }
            }
            if targets.is_empty() {
                return Err(ServerFnError::new("O login do Facebook foi recebido, mas nenhuma conta de WhatsApp foi compartilhada com este aplicativo. A administração deve conferir a configuração WhatsApp Embedded Signup e o portfólio empresarial correto na Meta."));
            }
            if targets.len() != 1 {
                return Err(ServerFnError::new("A autorização inclui mais de uma conta de WhatsApp. Refaça o cadastro selecionando a empresa e o número desejados; nenhuma conta foi escolhida automaticamente."));
            }
            targets.into_iter().next().expect("one authorized target")
        } else {
            requested.to_owned()
        };
        let expires = validate_authorization(debug, app_id, &waba, time)?;
        Ok((waba, expires))
    }
    fn verified_business_app_phone<'a>(
        phones: &'a Value,
        phone: &str,
    ) -> Result<&'a Value, ServerFnError> {
        let rows = phones["data"]
            .as_array()
            .ok_or_else(|| ServerFnError::new("Resposta da Meta inválida."))?;
        let number = if phone.is_empty() {
            // Some coexistence FINISH events contain only the WABA. Never guess among numbers.
            let mut candidates = rows.iter().filter(|p| {
                p["code_verification_status"] == "VERIFIED"
                    && p["is_on_biz_app"] == true
                    && p["id"].as_str().is_some_and(numeric_id)
            });
            let number = candidates.next().ok_or_else(|| {
                ServerFnError::new(
                    "A Meta autorizou a conta, mas não retornou um número verificado do aplicativo WhatsApp Business. Conclua o cadastro WhatsApp Embedded Signup e compartilhe o ativo do portfólio empresarial correto.",
                )
            })?;
            if candidates.next().is_some() || phones["paging"]["next"].is_string() {
                return Err(ServerFnError::new("A Meta retornou vários números. Refaça a conexão selecionando o número que deseja usar; nenhum número foi escolhido automaticamente."));
            }
            number
        } else {
            rows.iter()
                .find(|p| {
                    p["id"].as_str() == Some(phone) && p["code_verification_status"] == "VERIFIED"
                })
                .ok_or_else(|| {
                    ServerFnError::new(
                        "Confirme o número no cadastro oficial da Meta antes de conectar.",
                    )
                })?
        };
        if number["is_on_biz_app"] != true {
            return Err(ServerFnError::new("A Meta não confirmou a conexão com o aplicativo WhatsApp Business. Use o cadastro de WhatsApp Business existente com coexistência; não migre o número para uso exclusivo na API."));
        }
        Ok(number)
    }
    pub async fn authorize(
        config: &Config,
        account: &str,
        code: &str,
        phone: &str,
        waba: &str,
    ) -> Result<VerifiedConnection, ServerFnError> {
        if code.is_empty()
            || code.len() > 8192
            || (!phone.is_empty() && !numeric_id(phone))
            || (!waba.is_empty() && !numeric_id(waba))
        {
            return Err(ServerFnError::new(
                "Autorização inválida. Conecte novamente pela Meta.",
            ));
        }
        let client = client()?;
        let base = format!("https://graph.facebook.com/{}", config.version);
        let exchange = graph(client.post(format!("{base}/oauth/access_token")).form(&[
            ("client_id", config.app_id.as_str()),
            ("client_secret", config.secret.as_str()),
            ("code", code),
        ]))
        .await?;
        let token = exchange["access_token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ServerFnError::new("Autorização inválida."))?;
        let debug = graph(
            client
                .get(format!("{base}/debug_token"))
                .bearer_auth(format!("{}|{}", config.app_id, config.secret))
                .query(&[("input_token", token)]),
        )
        .await?;
        let (waba, expires) = authorized_waba(&debug, &config.app_id, waba, now())?;
        let phones = graph(
            client
                .get(format!("{base}/{waba}/phone_numbers"))
                .bearer_auth(token)
                .query(&[
                    (
                        "fields",
                        "id,display_phone_number,code_verification_status,is_on_biz_app",
                    ),
                    ("limit", "100"),
                ]),
        )
        .await?;
        let number = verified_business_app_phone(&phones, phone)?;
        let phone = number["id"]
            .as_str()
            .filter(|id| numeric_id(id))
            .ok_or_else(|| ServerFnError::new("Número da Meta inválido."))?;
        // The access grant and verified phone membership both come from Meta, never the form.
        let existing = Repository::configured()
            .map_err(ServerFnError::new)?
            .meta_account(phone)
            .map_err(ServerFnError::new)?;
        if existing.as_deref().is_some_and(|owner| owner != account) {
            return Err(ServerFnError::new(
                "Este WhatsApp já está vinculado a outra conta.",
            ));
        }
        // Existing Business-app onboarding registers through Meta's coexistence flow.
        // Calling /register here would attempt the Cloud-only migration and risk the app login.
        let subscribed = graph(
            client
                .post(format!("{base}/{waba}/subscribed_apps"))
                .bearer_auth(token),
        )
        .await?;
        if subscribed["success"] != true {
            return Err(ServerFnError::new(
                "Não foi possível ativar o recebimento de mensagens.",
            ));
        }
        let credentials = json!({"access_token":token}).to_string();
        Ok(VerifiedConnection {
            account: account.into(),
            phone_id: phone.into(),
            waba_id: waba,
            display_phone: number["display_phone_number"].as_str().unwrap_or("").into(),
            token: seal(&config.encryption_key, account, &credentials)
                .map_err(ServerFnError::new)?,
            expires,
            generation: random(),
        })
    }
    pub fn grant_from_request() -> Result<Grant, ServerFnError> {
        let config = Config::load().map_err(|_| {
            super::super::api::failure(
                http::StatusCode::SERVICE_UNAVAILABLE,
                "Integração indisponível.",
            )
        })?;
        let context = crate::transport::security::context()?;
        let token = context
            .parts_mut()
            .headers
            .get(http::header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("")
            .to_owned();
        let grant = verify(&config.secret, &token, now()).map_err(|_| {
            super::super::api::failure(
                http::StatusCode::UNAUTHORIZED,
                "Credencial inválida ou expirada.",
            )
        })?;
        Repository::configured()
            .map_err(ServerFnError::new)?
            .validate_meta_grant(&grant)
            .map_err(|_| {
                super::super::api::failure(http::StatusCode::UNAUTHORIZED, "Conexão indisponível.")
            })?;
        Ok(grant)
    }
    pub fn response(
        status: http::StatusCode,
        body: &str,
    ) -> dioxus::server::axum::response::Response {
        dioxus::server::axum::response::Response::builder()
            .status(status)
            .header("cache-control", "no-store")
            .header("content-type", "text/plain; charset=utf-8")
            .body(dioxus::server::axum::body::Body::from(body.to_owned()))
            .expect("static response headers")
    }
    pub async fn process_webhook(config: &Config, body: &[u8]) -> Result<(), ServerFnError> {
        let data: Value =
            serde_json::from_slice(body).map_err(|_| ServerFnError::new("Evento inválido."))?;
        if data["object"] != "whatsapp_business_account" {
            return Err(ServerFnError::new("Evento inválido."));
        }
        let mut repo = Repository::configured().map_err(ServerFnError::new)?;
        let Some(entries) = data["entry"].as_array() else {
            return Ok(());
        };
        for entry in entries {
            let Some(changes) = entry["changes"].as_array() else {
                continue;
            };
            for change in changes {
                if change["field"] != "messages" {
                    continue;
                }
                let value = &change["value"];
                let Some(phone) = value["metadata"]["phone_number_id"].as_str() else {
                    continue;
                };
                let Some(account) = repo.meta_account(phone).map_err(ServerFnError::new)? else {
                    continue;
                };
                let connection = repo
                    .meta_connection(&account)
                    .map_err(ServerFnError::new)?
                    .ok_or_else(|| ServerFnError::new("Conexão indisponível."))?;
                if entry["id"].as_str() != Some(connection.waba_id.as_str()) {
                    continue;
                }
                if let Some(statuses) = value["statuses"].as_array() {
                    for status in statuses {
                        if matches!(
                            status["status"].as_str(),
                            Some("sent" | "delivered" | "read")
                        ) {
                            if let (Some(opaque), Some(provider)) = (
                                status["biz_opaque_callback_data"].as_str(),
                                status["id"].as_str(),
                            ) {
                                if opaque.len() == 32 && provider.len() <= 256 {
                                    repo.confirm_meta_status(&account, phone, opaque, provider)
                                        .map_err(ServerFnError::new)?;
                                }
                            }
                        }
                    }
                }
                let Some(messages) = value["messages"].as_array() else {
                    continue;
                };
                if let Err(error) = super::super::api::ensure_access(&repo, &account, "whatsapp") {
                    if matches!(error, ServerFnError::ServerError { code: 403, .. }) {
                        continue;
                    }
                    return Err(error);
                }
                for message in messages {
                    let (Some(id), Some(from), Some(text)) = (
                        message["id"].as_str(),
                        message["from"].as_str(),
                        message["text"]["body"].as_str(),
                    ) else {
                        continue;
                    };
                    if id.is_empty()
                        || id.len() > 256
                        || !numeric_id(from)
                        || text.is_empty()
                        || text.chars().count() > 4096
                        || message["type"] != "text"
                    {
                        continue;
                    }
                    let grant = Grant {
                        account: account.clone(),
                        phone_id: phone.into(),
                        generation: connection.generation.clone(),
                        message_id: id.into(),
                        recipient: from.into(),
                        expires: now() + 300,
                    };
                    let normalized =
                        json!({"id":id,"from":from,"type":"text","text":{"body":text}}).to_string();
                    let encrypted = seal(&config.encryption_key, &account, &normalized)
                        .map_err(ServerFnError::new)?;
                    repo.enqueue_meta(&grant, &encrypted)
                        .map_err(ServerFnError::new)?;
                }
            }
        }
        Ok(())
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        fn authorized_token() -> Value {
            json!({"data":{"is_valid":true,"app_id":"123","expires_at":2000,"data_access_expires_at":1800,"scopes":["whatsapp_business_management","whatsapp_business_messaging"],"granular_scopes":[{"scope":"whatsapp_business_management","target_ids":["456"]}]}})
        }
        #[test]
        fn missing_browser_event_can_resolve_one_verified_authorized_waba() {
            let mut debug = authorized_token();
            assert_eq!(
                authorized_waba(&debug, "123", "", 1000).unwrap(),
                ("456".into(), 1800)
            );
            debug["data"]["granular_scopes"]
                .as_array_mut()
                .unwrap()
                .push(json!({"scope":"whatsapp_business_management","target_ids":["456"]}));
            assert_eq!(authorized_waba(&debug, "123", "", 1000).unwrap().0, "456");
            assert!(authorized_waba(&debug, "other", "", 1000).is_err());
            assert!(authorized_waba(&debug, "123", "", 1800).is_err());
            debug["data"]["scopes"] = json!(["whatsapp_business_management"]);
            assert!(authorized_waba(&debug, "123", "", 1000).is_err());
        }
        #[test]
        fn asset_discovery_never_guesses_among_accounts_or_uses_unrelated_scopes() {
            let mut debug = authorized_token();
            debug["data"]["granular_scopes"] =
                json!([{"scope":"business_management","target_ids":["456"]}]);
            let error = authorized_waba(&debug, "123", "", 1000)
                .unwrap_err()
                .to_string();
            assert!(error.contains("nenhuma conta de WhatsApp"));
            debug["data"]["granular_scopes"] =
                json!([{"scope":"whatsapp_business_management","target_ids":["456","789"]}]);
            assert!(authorized_waba(&debug, "123", "", 1000).is_err());
            assert_eq!(
                authorized_waba(&debug, "123", "789", 1000).unwrap().0,
                "789"
            );
            assert!(authorized_waba(&debug, "123", "999", 1000).is_err());
            debug["data"]["granular_scopes"] = json!([{"scope":"whatsapp_business_management","target_ids":["../another-tenant"]}]);
            assert!(authorized_waba(&debug, "123", "", 1000).is_err());
        }
        #[test]
        fn existing_business_app_is_verified_by_meta_not_by_browser_finish_event() {
            let mut phones = json!({"data":[{"id":"123","display_phone_number":"5511999999999","code_verification_status":"VERIFIED","is_on_biz_app":true}]});
            assert!(verified_business_app_phone(&phones, "123").is_ok());
            assert!(verified_business_app_phone(&phones, "").is_ok());
            let mut ambiguous = phones.clone();
            ambiguous["data"].as_array_mut().unwrap().push(
                json!({"id":"456","code_verification_status":"VERIFIED","is_on_biz_app":true}),
            );
            assert!(verified_business_app_phone(&ambiguous, "").is_err());
            let mut paged = phones.clone();
            paged["paging"] = json!({"next":"https://graph.facebook.com/next"});
            assert!(verified_business_app_phone(&paged, "").is_err());

            assert!(verified_business_app_phone(&phones, "456").is_err());
            phones["data"][0]["is_on_biz_app"] = json!(false);
            assert!(verified_business_app_phone(&phones, "123").is_err());
            phones["data"][0]
                .as_object_mut()
                .unwrap()
                .remove("is_on_biz_app");
            assert!(verified_business_app_phone(&phones, "123").is_err());
            phones["data"][0]["is_on_biz_app"] = json!("true");
            assert!(verified_business_app_phone(&phones, "123").is_err());
            phones["data"][0]["is_on_biz_app"] = json!(true);
            phones["data"][0]["code_verification_status"] = json!("NOT_VERIFIED");
            assert!(verified_business_app_phone(&phones, "123").is_err());
        }
        #[test]
        fn provider_authorization_requires_our_app_exact_waba_both_permissions_and_unexpired_access(
        ) {
            let valid = json!({"data":{"is_valid":true,"app_id":"123","expires_at":2000,"data_access_expires_at":1800,"scopes":["whatsapp_business_management","whatsapp_business_messaging"],"granular_scopes":[{"scope":"whatsapp_business_management","target_ids":["456"]}]}});
            assert_eq!(
                validate_authorization(&valid, "123", "456", 1000).unwrap(),
                1800
            );
            assert!(validate_authorization(&valid, "other", "456", 1000).is_err());
            assert!(validate_authorization(&valid, "123", "other", 1000).is_err());
            assert!(validate_authorization(&valid, "123", "456", 1800).is_err());
            let mut revoked = valid.clone();
            revoked["data"]["is_valid"] = json!(false);
            assert!(validate_authorization(&revoked, "123", "456", 1000).is_err());
            let mut missing = valid.clone();
            missing["data"]["scopes"] = json!(["whatsapp_business_management"]);
            assert!(validate_authorization(&missing, "123", "456", 1000).is_err());
            let mut generic = valid;
            generic["data"]["granular_scopes"] = json!([]);
            assert!(validate_authorization(&generic, "123", "456", 1000).is_err());
        }
    }
}

#[cfg(feature = "server")]
#[get("/api/v1/attendant/meta/webhook")]
pub async fn verify_webhook() -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    use numamatsu_commercial_attendant::infrastructure::meta::constant_eq;
    let Ok(config) = server::Config::load() else {
        return Ok(server::response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "Integração indisponível.",
        ));
    };
    let context = crate::transport::security::context()?;
    let uri = context.parts_mut().uri.to_string();
    let parsed = reqwest::Url::parse(&format!("http://localhost{uri}"))
        .map_err(|_| ServerFnError::new("Evento inválido."))?;
    let query: std::collections::HashMap<String, String> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if query.get("hub.mode").map(String::as_str) == Some("subscribe")
        && query
            .get("hub.verify_token")
            .is_some_and(|v| constant_eq(v, &config.verify_token))
    {
        if let Some(challenge) = query
            .get("hub.challenge")
            .filter(|v| v.len() <= 256 && v.bytes().all(|c| c.is_ascii_digit()))
        {
            return Ok(server::response(http::StatusCode::OK, challenge));
        }
    }
    Ok(server::response(
        http::StatusCode::FORBIDDEN,
        "Verificação inválida.",
    ))
}
#[cfg(feature = "server")]
#[post("/api/v1/attendant/meta/webhook")]
pub async fn webhook(
    request: dioxus::server::axum::extract::Request,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    let Ok(config) = server::Config::load() else {
        return Ok(server::response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "Integração indisponível.",
        ));
    };
    let signature = request
        .headers()
        .get("x-hub-signature-256")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let body = match dioxus::server::axum::body::to_bytes(request.into_body(), 1024 * 1024).await {
        Ok(body) => body,
        Err(_) => {
            return Ok(server::response(
                http::StatusCode::PAYLOAD_TOO_LARGE,
                "Evento inválido.",
            ))
        }
    };
    if !numamatsu_commercial_attendant::infrastructure::meta::verify_webhook(
        &config.secret,
        &signature,
        &body,
    ) {
        return Ok(server::response(
            http::StatusCode::UNAUTHORIZED,
            "Assinatura inválida.",
        ));
    }
    match server::process_webhook(&config, &body).await {
        Ok(()) => Ok(server::response(http::StatusCode::OK, "EVENT_RECEIVED")),
        Err(_) => Ok(server::response(
            http::StatusCode::SERVICE_UNAVAILABLE,
            "Tente novamente.",
        )),
    }
}
