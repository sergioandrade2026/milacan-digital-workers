use dioxus::prelude::*;
use numamatsu_core::{
    identity::{application, domain::Session, infrastructure::secrets},
    runtime::database::Database,
};
pub fn context() -> Result<dioxus::fullstack::FullstackContext, ServerFnError> {
    let c = dioxus::fullstack::FullstackContext::current()
        .ok_or_else(|| ServerFnError::new("Contexte HTTP indisponível."))?;
    c.add_response_header(
        http::header::CACHE_CONTROL,
        http::HeaderValue::from_static("no-store"),
    );
    c.add_response_header(
        http::header::X_CONTENT_TYPE_OPTIONS,
        http::HeaderValue::from_static("nosniff"),
    );
    c.add_response_header(
        http::header::REFERRER_POLICY,
        http::HeaderValue::from_static("no-referrer"),
    );
    Ok(c)
}
pub fn cookie(c: &dioxus::fullstack::FullstackContext, name: &str) -> String {
    c.parts_mut()
        .headers
        .get(http::header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
        .unwrap_or_default()
}
pub fn origin() -> String {
    std::env::var("NUMAMATSU_ORIGIN")
        .unwrap_or_else(|_| "http://localhost:8080".into())
        .trim_end_matches('/')
        .into()
}
pub fn name(kind: &str) -> String {
    if origin().starts_with("https://") {
        format!("__Host-numamatsu_{kind}")
    } else {
        format!("numamatsu_{kind}")
    }
}
pub fn set(
    c: &dioxus::fullstack::FullstackContext,
    kind: &str,
    value: &str,
    age: u32,
) -> Result<(), ServerFnError> {
    c.add_response_header(
        http::header::CACHE_CONTROL,
        http::HeaderValue::from_static("no-store"),
    );
    let header = cookie_header(kind, value, age)?;
    c.add_response_header(http::header::SET_COOKIE, header);
    Ok(())
}
pub fn cookie_header(
    kind: &str,
    value: &str,
    age: u32,
) -> Result<http::HeaderValue, ServerFnError> {
    if !matches!(kind, "session" | "csrf") || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ServerFnError::new("Cookie inválido."));
    }
    let secure = if origin().starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    http::HeaderValue::from_str(&format!(
        "{}={value}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{secure}",
        name(kind)
    ))
    .map_err(ServerFnError::new)
}
pub fn validate(c: &dioxus::fullstack::FullstackContext, csrf: &str) -> Result<(), ServerFnError> {
    validate_origin(c, csrf, &origin())
}
pub fn validate_public(
    c: &dioxus::fullstack::FullstackContext,
    csrf: &str,
) -> Result<(), ServerFnError> {
    let expected = if let Some(site) = crate::portfolio::domains::resolve()? {
        format!("https://{}", site.host)
    } else {
        origin()
    };
    validate_origin(c, csrf, &expected)
}
fn validate_origin(
    c: &dioxus::fullstack::FullstackContext,
    csrf: &str,
    expected_origin: &str,
) -> Result<(), ServerFnError> {
    let expected = cookie(c, &name("csrf"));
    let o = c
        .parts_mut()
        .headers
        .get(http::header::ORIGIN)
        .and_then(|h| h.to_str().ok())
        .map(str::to_owned);
    let a = secrets::digest(csrf);
    let b = secrets::digest(&expected);
    let mismatch = a
        .bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b));
    if csrf.len() != 64
        || !csrf.bytes().all(|b| b.is_ascii_hexdigit())
        || expected.len() != 64
        || mismatch != 0
        || o.as_deref() != Some(expected_origin)
    {
        return Err(ServerFnError::new(
            "Requisição inválida. Recarregue a página.",
        ));
    }
    Ok(())
}
pub fn authenticated(
    db: &Database,
    c: &dioxus::fullstack::FullstackContext,
) -> Result<Session, ServerFnError> {
    application::session(db, &cookie(c, &name("session"))).map_err(ServerFnError::new)
}
pub fn read() -> Result<(Database, Session), ServerFnError> {
    let c = context()?;
    if cookie(&c, &name("session")).len() != 64 {
        return Err(ServerFnError::new("Entre para continuar."));
    }
    let db = Database::configured().map_err(ServerFnError::new)?;
    let s = authenticated(&db, &c)?;
    if s.user.must_change_password {
        return Err(ServerFnError::new(
            "Defina uma nova senha antes de acessar o painel.",
        ));
    }
    Ok((db, s))
}
pub fn write(csrf: &str) -> Result<(Database, Session), ServerFnError> {
    let c = context()?;
    validate(&c, csrf)?;
    if cookie(&c, &name("session")).len() != 64 {
        return Err(ServerFnError::new("Entre para continuar."));
    }
    let db = Database::configured().map_err(ServerFnError::new)?;
    let s = authenticated(&db, &c)?;
    if s.user.must_change_password {
        return Err(ServerFnError::new(
            "Defina uma nova senha antes de acessar o painel.",
        ));
    }
    Ok((db, s))
}
