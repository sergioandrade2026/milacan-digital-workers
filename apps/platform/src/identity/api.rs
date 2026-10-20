use dioxus::prelude::*;
use numamatsu_core::identity::domain::{Registration, Session};
type CookieResponse = (
    dioxus::fullstack::SetHeader<dioxus::fullstack::SetCookie>,
    dioxus::fullstack::SetHeader<dioxus::fullstack::SetCookie>,
    CookieBody,
);
/// Cookie responses must decode server errors before attempting the success body.
/// Dioxus 0.7 Json<()> otherwise tries to parse the error object as unit.
pub struct CookieBody;
impl dioxus::fullstack::FromResponse for CookieBody {
    async fn from_response(res: dioxus::fullstack::ClientResponse) -> Result<Self, ServerFnError> {
        use dioxus::fullstack::{FromResponse, Json};
        if !res.status().is_success() {
            #[derive(serde::Deserialize)]
            struct ErrorMessage {
                message: String,
            }
            let error = res.json::<ErrorMessage>().await?;
            return Err(ServerFnError::new(error.message));
        }
        let _ = <Json<()> as FromResponse>::from_response(res).await?;
        Ok(Self)
    }
}
#[cfg(feature = "server")]
impl dioxus::fullstack::response::IntoResponse for CookieBody {
    fn into_response(self) -> dioxus::fullstack::response::Response {
        dioxus::fullstack::Json(()).into_response()
    }
}
#[cfg(feature = "server")]
fn cookie_response(session: &str, csrf: &str, age: u32) -> Result<CookieResponse, ServerFnError> {
    use dioxus::fullstack::{SetCookie, SetHeader};
    let header = |kind, value| {
        let value = crate::transport::security::cookie_header(kind, value, age)?;
        SetHeader::<SetCookie>::new(value.to_str().map_err(ServerFnError::new)?.to_owned())
            .map_err(ServerFnError::new)
    };
    Ok((
        header("session", session)?,
        header("csrf", csrf)?,
        CookieBody,
    ))
}
#[server]
pub async fn account_types(
) -> Result<Vec<numamatsu_core::accounts::domain::AccountType>, ServerFnError> {
    crate::transport::security::context()?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    Ok(numamatsu_core::administration::application::types(&db)
        .map_err(ServerFnError::new)?
        .into_iter()
        .filter(|t| t.enabled)
        .collect())
}
#[server]
pub async fn current() -> Result<Option<Session>, ServerFnError> {
    let c = crate::transport::security::context()?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let token =
        crate::transport::security::cookie(&c, &crate::transport::security::name("session"));
    if token.is_empty() {
        return Ok(None);
    }
    Ok(numamatsu_core::identity::application::session(&db, &token).ok())
}
#[server]
pub async fn csrf() -> Result<String, ServerFnError> {
    use numamatsu_core::identity::ports::Secrets;
    let c = crate::transport::security::context()?;
    let existing =
        crate::transport::security::cookie(&c, &crate::transport::security::name("csrf"));
    let token = if existing.len() == 64 && existing.bytes().all(|b| b.is_ascii_hexdigit()) {
        existing
    } else {
        numamatsu_core::identity::infrastructure::secrets::ArgonSecrets.token()
    };
    crate::transport::security::set(&c, "csrf", &token, 28800)?;
    Ok(token)
}
#[server]
pub async fn login(email: String, password: String, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    if crate::transport::security::authenticated(&db, &c).is_ok() {
        return Err(ServerFnError::new(
            "Seu acesso já está ativo. Abra seu painel.",
        ));
    }
    let token = numamatsu_core::identity::application::login(&mut db, &email, &password)
        .map_err(ServerFnError::new)?;
    numamatsu_core::identity::application::logout(
        &mut db,
        &crate::transport::security::cookie(&c, &crate::transport::security::name("session")),
    )
    .map_err(ServerFnError::new)?;
    crate::transport::security::set(&c, "session", &token, 28800)
}
#[server]
pub async fn logout(csrf: String) -> Result<CookieResponse, ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    numamatsu_core::identity::application::logout(
        &mut db,
        &crate::transport::security::cookie(&c, &crate::transport::security::name("session")),
    )
    .map_err(ServerFnError::new)?;
    cookie_response("", "", 0)
}
#[server]
pub async fn register(input: Registration, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    if crate::transport::security::authenticated(&db, &c).is_ok() {
        return Err(ServerFnError::new(
            "Seu acesso já está ativo. Abra seu painel.",
        ));
    }
    drop(db);
    let verification = std::env::var("NUMAMATSU_REQUIRE_EMAIL_VERIFICATION").as_deref() == Ok("1");
    if verification && !numamatsu_core::identity::infrastructure::delivery::local_enabled() {
        return Err(ServerFnError::new("Entrega de e-mail não configurada."));
    }
    let login_email = input.email.clone();
    let login_password = input.password.clone();
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    if let Some((email, token)) = numamatsu_core::identity::application::register(&mut db, input)
        .map_err(ServerFnError::new)?
    {
        if verification {
            numamatsu_core::identity::infrastructure::delivery::deliver(&email, "verify", &token)
                .map_err(ServerFnError::new)?;
        } else {
            // Existing unverified accounts must prove knowledge of the original password.
            numamatsu_core::identity::infrastructure::use_cases::complete_registration(
                &mut db,
                &email,
                &login_password,
                &token,
            )
            .map_err(ServerFnError::new)?;
        }
    }
    if !verification {
        let token =
            numamatsu_core::identity::application::login(&mut db, &login_email, &login_password)
                .map_err(ServerFnError::new)?;
        crate::transport::security::set(&c, "session", &token, 28800)?;
    }
    Ok(())
}
#[server]
pub async fn recover(email: String, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    if !numamatsu_core::identity::infrastructure::delivery::local_enabled() {
        return Err(ServerFnError::new(
            "Recuperação indisponível: entrega de e-mail não configurada.",
        ));
    }
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    if let Some((email, token)) = numamatsu_core::identity::application::recovery(&mut db, &email)
        .map_err(ServerFnError::new)?
    {
        numamatsu_core::identity::infrastructure::delivery::deliver(&email, "reset", &token)
            .map_err(ServerFnError::new)?;
    }
    Ok(())
}
#[server]
pub async fn confirm(token: String, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    numamatsu_core::identity::application::confirm(&mut db, &token).map_err(ServerFnError::new)
}
#[server]
pub async fn reset(token: String, password: String, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    numamatsu_core::identity::application::reset(&mut db, &token, &password)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn switch_account(account: String, csrf: String) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let token =
        crate::transport::security::cookie(&c, &crate::transport::security::name("session"));
    numamatsu_core::identity::application::switch_account(&mut db, &token, &account)
        .map_err(ServerFnError::new)
}

#[server]
pub async fn update_identity(
    name: String,
    email: String,
    current_password: String,
    new_password: String,
    csrf: String,
) -> Result<CookieResponse, ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    let c = crate::transport::security::context()?;
    let previous =
        crate::transport::security::cookie(&c, &crate::transport::security::name("session"));
    let token = numamatsu_core::identity::infrastructure::use_cases::update_identity(
        &mut db,
        &s,
        &name,
        &email,
        &current_password,
        &new_password,
        &previous,
    )
    .map_err(ServerFnError::new)?;
    use numamatsu_core::identity::ports::Secrets;
    cookie_response(
        &token,
        &numamatsu_core::identity::infrastructure::secrets::ArgonSecrets.token(),
        28800,
    )
}

#[server]
pub async fn complete_initial_admin(
    current_password: String,
    password: String,
    csrf: String,
) -> Result<CookieResponse, ServerFnError> {
    use crate::transport::security;
    let c = security::context()?;
    security::validate(&c, &csrf)?;
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let s = security::authenticated(&db, &c)?;
    if !s.user.platform_admin || !s.user.must_change_password {
        return Err(ServerFnError::new("Configuração inicial indisponível."));
    }
    let previous = security::cookie(&c, &security::name("session"));
    let token = numamatsu_core::identity::infrastructure::use_cases::update_identity(
        &mut db,
        &s,
        &s.user.name,
        &s.user.email,
        &current_password,
        &password,
        &previous,
    )
    .map_err(ServerFnError::new)?;
    use numamatsu_core::identity::ports::Secrets;
    cookie_response(
        &token,
        &numamatsu_core::identity::infrastructure::secrets::ArgonSecrets.token(),
        28800,
    )
}
