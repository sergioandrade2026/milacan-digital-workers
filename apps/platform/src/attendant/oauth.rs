//! First-party, full-page OAuth. No SDK, popup, third-party frame or browser storage.
use dioxus::fullstack::{FullstackContext, ServerFnError};
use dioxus::server::axum::{
    extract::{Form, Query, Request},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Router,
};
use http::{header, HeaderValue, StatusCode};
use serde::Deserialize;

const BASE: &str = "/api/v1/attendant/meta";
pub const CALLBACK: &str = "/api/v1/attendant/meta/oauth/callback";
const BACK: &str = "/app/atendente-comercial";
const BRIDGE: &str = include_str!("../../assets/meta-oauth-return.js");

pub fn routes(router: Router) -> Router {
    router
        .route(&format!("{BASE}/connect"), get(connect))
        .route(&format!("{BASE}/oauth/start"), post(start))
        .route(CALLBACK, get(callback))
        .route(&format!("{BASE}/oauth/complete"), post(complete))
        .route(&format!("{BASE}/oauth/return.js"), get(bridge))
}

pub fn redirect_uri() -> String {
    format!("{}{CALLBACK}", crate::transport::security::origin())
}

fn authorization_url(
    config: &super::meta::server::Config,
    state: &str,
    redirect: &str,
) -> Result<String, ServerFnError> {
    let mut url = reqwest::Url::parse(&format!(
        "https://www.facebook.com/{}/dialog/oauth",
        config.version
    ))
    .map_err(|_| ServerFnError::new("Configuração da Meta inválida."))?;
    // Login for Business configuration must select WhatsApp Embedded Signup v4.
    // Keep coexistence explicit; never turn this into a Cloud-only registration.
    let extras = serde_json::json!({
        "setup": {}, "featureType": "whatsapp_business_app_onboarding", "version": "v4"
    })
    .to_string();
    url.query_pairs_mut().extend_pairs([
        ("client_id", config.app_id.as_str()),
        ("config_id", config.config_id.as_str()),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("override_default_response_type", "true"),
        ("display", "page"),
        ("state", state),
        ("extras", extras.as_str()),
    ]);
    Ok(url.into())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn hidden(name: &str, value: &str) -> String {
    format!(
        "<input type=\"hidden\" name=\"{name}\" value=\"{}\">",
        escape(value)
    )
}

fn page(title: &str, content: &str) -> Response {
    Html(format!(r#"<!doctype html><html lang="pt-BR"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>{} · Numamatsu</title>
<style>body{{font-family:system-ui,sans-serif;background:#f5f6fc;color:#172033;margin:0;padding:24px}}main{{max-width:520px;margin:8vh auto;background:white;border:1px solid #e2e5ef;border-radius:20px;padding:28px}}h1{{font-size:26px}}p{{line-height:1.6}}button,.button{{display:inline-block;background:#4338ca;color:white;border:0;border-radius:12px;padding:16px 22px;font:inherit;cursor:pointer;text-decoration:none}}a{{color:#4338ca}}.back{{display:block;margin-top:24px}}code{{overflow-wrap:anywhere}}</style></head>
<body><main><p>NUMAMATSU · WHATSAPP</p><h1>{}</h1>{content}<a class="back" href="{BACK}">Voltar ao atendimento</a></main></body></html>"#, escape(title), escape(title))).into_response()
}

fn error(error: ServerFnError) -> Response {
    let message = match error {
        ServerFnError::ServerError { message, .. } => message,
        _ => "Não foi possível concluir a conexão. Tente novamente.".into(),
    };
    let mut response = page("Não foi possível conectar", &format!(
        "<p>{}</p><p><a href=\"{BASE}/connect\">Tentar novamente</a> · <a href=\"/entrar\">Entrar na plataforma</a></p>", escape(&message)
    ));
    *response.status_mut() = StatusCode::BAD_REQUEST;
    response
}

fn finish(context: &FullstackContext, result: Result<Response, ServerFnError>) -> Response {
    let mut response = result.unwrap_or_else(error);
    if let Some(headers) = context.take_response_headers() {
        response.headers_mut().extend(headers);
    }
    response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    response
}

async fn connect(request: Request) -> Response {
    let context = FullstackContext::new(request.into_parts().0);
    let result = context.clone().scope(async {
        super::api::management(None, true)?;
        super::meta::server::Config::load()?;
        let csrf = crate::identity::api::csrf().await?;
        Ok(page("Conecte seu WhatsApp Business", &format!(
            "<p>Você continuará na Meta para autorizar o WhatsApp da sua empresa e depois retornará à Numamatsu.</p><p>Mantenha o WhatsApp Business instalado e conectado no celular.</p><form method=\"post\" action=\"{BASE}/oauth/start\">{}<button type=\"submit\">Continuar na Meta</button></form>", hidden("csrf", &csrf)
        )))
    }).await;
    finish(&context, result)
}

#[derive(Deserialize)]
struct Start {
    csrf: String,
}

async fn start(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let context = FullstackContext::new(parts.clone());
    let result = context
        .clone()
        .scope(async {
            use dioxus::server::axum::extract::FromRequest;
            let Form(input) = Form::<Start>::from_request(Request::from_parts(parts, body), &())
                .await
                .map_err(|_| ServerFnError::new("Recarregue a conexão e tente novamente."))?;
            let (account, mut repo) = super::api::management(Some(&input.csrf), true)?;
            let config = super::meta::server::Config::load()?;
            let state = repo.meta_attempt(&account).map_err(ServerFnError::new)?;
            let url = authorization_url(&config, &state, &redirect_uri())?;
            Ok(page("Continuar na Meta", &format!(
            "<p>Abrindo a autorização da Meta. Se ela não abrir, use o botão abaixo.</p><a class=\"button\" id=\"meta-authorize\" href=\"{}\">Continuar na Meta</a><script src=\"{BASE}/oauth/return.js\" defer></script>", escape(&url)
        )))
        })
        .await;
    finish(&context, result)
}

#[derive(Default, Deserialize)]
struct Callback {
    #[serde(default)]
    code: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    error: String,
}

fn valid_state(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn callback(request: Request) -> Response {
    let context = FullstackContext::new(request.into_parts().0);
    let result = context.clone().scope(async {
        let input = Query::<Callback>::try_from_uri(&context.parts_mut().uri)
            .map_err(|_| ServerFnError::new("Retorno da Meta inválido."))?.0;
        if !input.error.is_empty() {
            return Ok(page("Autorização não concluída", "<p>A Meta não concluiu a autorização. Você pode voltar ao atendimento e tentar novamente.</p>"));
        }
        if !valid_state(&input.state) || input.code.is_empty() || input.code.len() > 8192 {
            return Err(ServerFnError::new("Retorno da Meta inválido. Inicie uma nova conexão."));
        }
        // Session cookies intentionally remain SameSite=Strict. The cross-site GET
        // only renders a bridge. The first-party POST below must authenticate the
        // original account, validate CSRF and consume its single-use OAuth state.
        let csrf = crate::identity::api::csrf().await?;
        Ok(page("Confirmando seu WhatsApp", &format!(
            "<p>Aguarde a confirmação. Se ela não começar, use o botão abaixo.</p><form id=\"meta-return\" method=\"post\" action=\"{BASE}/oauth/complete\">{}{}{}<button type=\"submit\">Concluir conexão</button></form><script src=\"{BASE}/oauth/return.js\" defer></script>",
            hidden("code", &input.code), hidden("state", &input.state), hidden("csrf", &csrf)
        )))
    }).await;
    finish(&context, result)
}

#[derive(Deserialize)]
struct Complete {
    code: String,
    state: String,
    csrf: String,
}

async fn complete(request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let context = FullstackContext::new(parts.clone());
    let result = context
        .clone()
        .scope(async {
            use dioxus::server::axum::extract::FromRequest;
            let Form(input) = Form::<Complete>::from_request(Request::from_parts(parts, body), &())
                .await
                .map_err(|_| ServerFnError::new("Retorno da Meta inválido."))?;
            let (account, mut repo) = super::api::management(Some(&input.csrf), true)?;
            if !valid_state(&input.state) || input.code.is_empty() || input.code.len() > 8192 {
                return Err(ServerFnError::new("Retorno da Meta inválido."));
            }
            let config = super::meta::server::Config::load()?;
            repo.consume_meta_attempt(&account, &input.state)
                .map_err(ServerFnError::new)?;
            let verified = super::meta::server::authorize(
                &config,
                &account,
                &input.code,
                "",
                "",
                &redirect_uri(),
            )
            .await?;
            repo.save_meta_connection(&verified)
                .map_err(ServerFnError::new)?;
            Ok(Redirect::to(BACK).into_response())
        })
        .await;
    finish(&context, result)
}

async fn bridge() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        BRIDGE,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_url_is_code_only_and_preserves_coexistence_without_credentials() {
        let config = super::super::meta::server::Config {
            app_id: "123".into(),
            config_id: "456".into(),
            version: "v23.0".into(),
            secret: "DO-NOT-EXPOSE".into(),
            verify_token: "DO-NOT-EXPOSE".into(),
            encryption_key: "DO-NOT-EXPOSE".into(),
            n8n_url: "DO-NOT-EXPOSE".into(),
            n8n_key: "DO-NOT-EXPOSE".into(),
        };
        let redirect = "https://numamatsu.site/api/v1/attendant/meta/oauth/callback";
        let url = authorization_url(&config, &"a".repeat(64), redirect).unwrap();
        assert!(!url.contains("DO-NOT-EXPOSE"));
        let url = reqwest::Url::parse(&url).unwrap();
        assert_eq!(
            url.origin().ascii_serialization(),
            "https://www.facebook.com"
        );
        let query: std::collections::HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(query["redirect_uri"], redirect);
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["display"], "page");
        assert_eq!(query["state"], "a".repeat(64));
        assert_eq!(query["config_id"], "456");
        let extras: serde_json::Value = serde_json::from_str(&query["extras"]).unwrap();
        assert_eq!(extras["featureType"], "whatsapp_business_app_onboarding");
        assert_eq!(extras["version"], "v4");
    }

    #[tokio::test]
    async fn malformed_callback_cannot_start_a_connection() {
        let request = Request::builder()
            .uri(format!("{CALLBACK}?code=example&state=invalid"))
            .body(dioxus::server::axum::body::Body::empty())
            .unwrap();
        let response = callback(request).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 65536)
            .await
            .unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("name=\"code\""));
    }

    #[test]
    fn provider_values_cannot_escape_hidden_form_attributes() {
        let field = hidden("code", "\"><script>alert('x')</script>&");
        assert!(!field.contains("<script>"));
        assert!(field.contains("&quot;&gt;&lt;script&gt;"));
        assert!(valid_state(&"a".repeat(64)));
        assert!(!valid_state(&"z".repeat(64)));
        assert!(!valid_state(&"a".repeat(63)));
    }
}
