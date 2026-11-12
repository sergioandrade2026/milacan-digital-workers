//! Bounded HTTP admission and passive reconnaissance detection. No attacker code is executed.
use dioxus::server::axum::{
    body::{to_bytes, Body},
    extract::Request,
    middleware::{self, Next},
    response::Response,
    Router,
};
use http::{HeaderMap, HeaderValue, StatusCode};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
const MAX_BODY: usize = 2 * 1024 * 1024;
const CAPACITY: usize = 4096;
const WINDOW: Duration = Duration::from_secs(60);
#[derive(Default)]
struct Limits {
    entries: HashMap<(String, &'static str), (Instant, u32)>,
}
impl Limits {
    fn admit(&mut self, source: &str, class: &'static str, limit: u32, now: Instant) -> bool {
        self.entries
            .retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
        let key = (source.to_owned(), class);
        if !self.entries.contains_key(&key) && self.entries.len() >= CAPACITY {
            return false;
        }
        let entry = self.entries.entry(key).or_insert((now, 0));
        entry.1 = entry.1.saturating_add(1);
        entry.1 <= limit
    }
}
fn source(headers: &HeaderMap, trusted_proxy: bool) -> String {
    // Only enable behind the loopback-only container port and Caddy's overwritten X-Forwarded-For.
    // The rightmost address is the direct client appended by the trusted reverse proxy.
    if trusted_proxy {
        if let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|h| h.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse::<std::net::IpAddr>().ok())
        {
            return ip.to_string();
        }
    }
    "unattributed".into()
}
fn trap(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path == "/.env"
        || path.starts_with("/.env.")
        || path.starts_with("/.git/")
        || path.starts_with("/wp-admin")
        || path == "/wp-login.php"
        || path == "/phpmyadmin"
        || path.starts_with("/phpmyadmin/")
        || path == "/actuator/env"
        || path == "/vendor/phpunit/phpunit/src/util/php/eval-stdin.php"
}
fn class(path: &str) -> (&'static str, u32) {
    let leaf = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    // Dioxus appends a stable build hash to generated endpoint names.
    if [
        "login",
        "register",
        "recover",
        "reset",
        "complete_initial_admin",
        "update_identity",
    ]
    .iter()
    .any(|s| leaf.starts_with(s))
    {
        ("authentication", 30)
    } else if leaf.starts_with("begin") || leaf.starts_with("inter_create_charge") {
        ("checkout", 60)
    } else {
        ("api", 1800)
    }
}
fn response(status: StatusCode, message: &'static str) -> Response {
    let mut r = Response::new(Body::from(
        serde_json::to_vec(&serde_json::json!({"message":message})).expect("static error message"),
    ));
    *r.status_mut() = status;
    r.headers_mut().insert(
        "content-type",
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    if status == StatusCode::TOO_MANY_REQUESTS {
        r.headers_mut()
            .insert("retry-after", HeaderValue::from_static("60"));
    }
    r
}
fn finish(mut r: Response, id: &str, api: bool) -> Response {
    let h = r.headers_mut();
    h.insert(
        "x-request-id",
        HeaderValue::from_str(id).expect("generated id"),
    );
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("x-frame-options", HeaderValue::from_static("SAMEORIGIN"));
    // HTML POST forms need their own origin preserved for CSRF validation.
    // Dedicated OAuth pages suppress cross-origin referrers with same-origin.
    if !h.contains_key("referrer-policy") {
        h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    }
    h.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=(), usb=()"),
    );
    // Dioxus eval and its hydration bootstrap currently require eval/inline scripts. Uploaded HTML
    // is separately allowlisted. Keep this exception explicit; this is not a nonce-based strict CSP.
    // Dedicated first-party OAuth documents provide their narrower policy.
    if !h.contains_key("content-security-policy") {
        h.insert("content-security-policy", HeaderValue::from_static("default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'self' 'unsafe-inline' https:; img-src 'self' data: blob: https:; font-src 'self' data: https:; connect-src 'self' ws: wss:; frame-src 'self'; frame-ancestors 'self'; object-src 'none'; base-uri 'self'; form-action 'self'"));
    }
    if super::security::origin().starts_with("https://") {
        h.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    if api {
        h.insert("cache-control", HeaderValue::from_static("no-store"));
    }
    if r.status() == StatusCode::METHOD_NOT_ALLOWED {
        r.headers_mut().insert(
            "allow",
            HeaderValue::from_static(if api {
                "GET, HEAD, POST, OPTIONS"
            } else {
                "GET, HEAD, OPTIONS"
            }),
        );
    }

    r
}
fn event(kind: &'static str, id: &str, source: &str) {
    // Bound security logging itself: rejection floods must not become a log/CPU DoS.
    static LOG_BUDGET: OnceLock<Mutex<(Instant, u32)>> = OnceLock::new();
    let allowed = LOG_BUDGET
        .get_or_init(|| Mutex::new((Instant::now(), 0)))
        .lock()
        .map(|mut state| {
            if state.0.elapsed() >= WINDOW {
                *state = (Instant::now(), 0);
            }
            state.1 = state.1.saturating_add(1);
            state.1 <= 120
        })
        .unwrap_or(false);
    if !allowed {
        return;
    }
    // Never log query strings, bodies, cookies, credentials or raw IP addresses.
    // Request correlation is deliberately short lived; no persistent visitor tracking.
    let fingerprint =
        numamatsu_core::identity::infrastructure::secrets::digest(&format!("{id}:{source}"));
    eprintln!("{{\"event\":\"security.{kind}\",\"request_id\":\"{id}\",\"source_hash\":\"{fingerprint}\"}}");
}
async fn guard(mut req: Request, next: Next) -> Response {
    static LIMITS: OnceLock<Mutex<Limits>> = OnceLock::new();
    static INFLIGHT: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    static PASSWORD_WORK: OnceLock<tokio::sync::Semaphore> = OnceLock::new();
    let id = numamatsu_core::identity::infrastructure::secrets::id();
    let path = req.uri().path();
    let api = path.starts_with("/api/");
    let source = source(
        req.headers(),
        std::env::var("NUMAMATSU_TRUST_PROXY").as_deref() == Ok("1"),
    );
    if !matches!(
        *req.method(),
        http::Method::GET | http::Method::HEAD | http::Method::OPTIONS | http::Method::POST
    ) || (!api && req.method() == http::Method::POST)
    {
        return finish(
            response(StatusCode::METHOD_NOT_ALLOWED, "Método não permitido."),
            &id,
            api,
        );
    }
    if trap(path) {
        if LIMITS
            .get_or_init(Default::default)
            .lock()
            .map(|mut l| l.admit(&source, "decoy", 5, Instant::now()))
            .unwrap_or(false)
        {
            event("decoy_access", &id, &source);
        }
        return finish(
            response(StatusCode::NOT_FOUND, "Página não encontrada."),
            &id,
            true,
        );
    }
    if api {
        let (class, limit) = class(path);
        let allowed = LIMITS
            .get_or_init(Default::default)
            .lock()
            .map(|mut l| l.admit(&source, class, limit, Instant::now()))
            .unwrap_or(false);
        if !allowed {
            event("rate_limited", &id, &source);
            return finish(
                response(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Muitas solicitações. Tente novamente em instantes.",
                ),
                &id,
                true,
            );
        }
        if req
            .headers()
            .get("content-encoding")
            .is_some_and(|h| h != "identity")
        {
            return finish(
                response(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Formato não permitido."),
                &id,
                true,
            );
        }
        if req.headers().get_all("content-length").iter().count() > 1
            || (req.headers().contains_key("content-length")
                && req.headers().contains_key("transfer-encoding"))
        {
            return finish(
                response(StatusCode::BAD_REQUEST, "Requisição inválida."),
                &id,
                true,
            );
        }
    }
    let Ok(_permit) = INFLIGHT
        .get_or_init(|| tokio::sync::Semaphore::new(64))
        .try_acquire()
    else {
        event("capacity", &id, &source);
        return finish(
            response(
                StatusCode::SERVICE_UNAVAILABLE,
                "Serviço ocupado. Tente novamente.",
            ),
            &id,
            api,
        );
    };
    let _password_permit = if api && class(path).0 == "authentication" {
        match PASSWORD_WORK
            .get_or_init(|| tokio::sync::Semaphore::new(2))
            .try_acquire()
        {
            Ok(permit) => Some(permit),
            Err(_) => {
                return finish(
                    response(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "Serviço ocupado. Tente novamente.",
                    ),
                    &id,
                    true,
                )
            }
        }
    } else {
        None
    };
    {
        let (parts, body) = req.into_parts();
        let bytes =
            match tokio::time::timeout(Duration::from_secs(10), to_bytes(body, MAX_BODY)).await {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(_)) => {
                    return finish(
                        response(StatusCode::PAYLOAD_TOO_LARGE, "Solicitação muito grande."),
                        &id,
                        true,
                    )
                }
                Err(_) => {
                    return finish(
                        response(StatusCode::REQUEST_TIMEOUT, "Tempo de envio excedido."),
                        &id,
                        true,
                    )
                }
            };
        req = Request::from_parts(parts, Body::from(bytes));
    }
    let r = match tokio::time::timeout(Duration::from_secs(60), next.run(req)).await {
        Ok(r) => r,
        Err(_) => {
            event("timeout", &id, &source);
            response(
                StatusCode::GATEWAY_TIMEOUT,
                "Não foi possível concluir. Consulte o estado da operação antes de repetir.",
            )
        }
    };
    if r.status().is_server_error() {
        event("server_error", &id, &source);
    }
    finish(r, &id, api)
}
pub fn protect(router: Router) -> Router {
    router.layer(middleware::from_fn(guard))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotas_are_bounded_and_spoofed_forwarding_is_not_trusted_by_default() {
        let now = Instant::now();
        let mut l = Limits::default();
        assert!(l.admit("a", "checkout", 1, now));
        assert!(!l.admit("a", "checkout", 1, now));
        assert!(l.admit("b", "checkout", 1, now));
        assert!(l.admit("a", "checkout", 1, now + WINDOW));
        for n in 0..CAPACITY {
            l.admit(&n.to_string(), "api", 1, now + WINDOW);
        }
        assert!(!l.admit("overflow", "api", 1, now + WINDOW));
        let mut h = HeaderMap::new();
        h.insert(
            "x-forwarded-for",
            HeaderValue::from_static("attacker, 203.0.113.10"),
        );
        assert_eq!(source(&h, false), "unattributed");
        assert_eq!(source(&h, true), "203.0.113.10");
        assert!(trap("/.git/config"));
        assert!(!trap("/p/company/produto/123"));
    }
    #[tokio::test]
    async fn gateway_rejects_oversize_compression_and_decoys_and_sets_security_headers() {
        use dioxus::server::axum::routing::post;
        let router =
            protect(Router::new().route("/api/echo", post(|body: String| async move { body })));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task =
            tokio::spawn(
                async move { dioxus::server::axum::serve(listener, router).await.unwrap() },
            );
        let c = reqwest::Client::new();
        let url = format!("http://{addr}");
        let r = c
            .post(format!("{url}/api/echo"))
            .body("hello")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()["cache-control"], "no-store");
        assert_eq!(r.headers()["referrer-policy"], "no-referrer");
        assert!(r.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("object-src 'none'"));
        let csp = r.headers()["content-security-policy"].to_str().unwrap();
        let frames = csp
            .split(';')
            .find(|part| part.trim().starts_with("frame-src "))
            .unwrap();
        assert_eq!(frames.trim(), "frame-src 'self'");
        assert!(!csp.contains("facebook"));
        assert!(!csp.contains("*.facebook.com"));
        assert_eq!(r.headers()["x-frame-options"], "SAMEORIGIN");
        assert_eq!(r.text().await.unwrap(), "hello");
        assert_eq!(
            c.post(format!("{url}/api/echo"))
                .header("content-encoding", "gzip")
                .body("x")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        assert_eq!(
            c.post(format!("{url}/api/echo"))
                .body(vec![b'a'; MAX_BODY + 1])
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(
            c.get(format!("{url}/.env")).send().await.unwrap().status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            c.request(reqwest::Method::TRACE, format!("{url}/api/echo"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        assert_eq!(
            c.post(format!("{url}/entrar"))
                .body("unused")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        task.abort();
    }
}
