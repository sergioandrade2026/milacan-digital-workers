use dioxus::prelude::*;
use numamatsu_commercial_attendant::domain::*;
#[cfg(feature = "server")]
use numamatsu_commercial_attendant::infrastructure::Repository;
#[cfg(feature = "server")]
pub(super) fn management(
    csrf: Option<&str>,
    require_enabled: bool,
) -> Result<(String, Repository), ServerFnError> {
    let (db, session) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    let account = numamatsu_core::authorization::application::account(
        &session,
        numamatsu_contracts::access::Permission::ModulesManage,
    )
    .map_err(ServerFnError::new)?
    .to_owned();
    numamatsu_core::company::require(&db, &account).map_err(ServerFnError::new)?;
    if require_enabled {
        numamatsu_core::module_registry::public_access(&db, &account, "commercial-attendant")
            .map_err(ServerFnError::new)?;
    }
    Ok((
        account,
        Repository::configured().map_err(ServerFnError::new)?,
    ))
}
#[server]
pub async fn overview() -> Result<Overview, ServerFnError> {
    let (a, r) = management(None, false)?;
    r.overview(&a).map_err(ServerFnError::new)
}
#[server]
pub async fn save(mut settings: Settings, csrf: String) -> Result<(), ServerFnError> {
    let (a, mut r) = management(Some(&csrf), true)?;
    let p = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    settings.whatsapp = business_phone(
        &r,
        &a,
        &p.settings(&a).map_err(ServerFnError::new)?.whatsapp,
    )?;
    let categories = p.categories(&a).map_err(ServerFnError::new)?;
    if settings.categories.iter().any(|id| {
        !categories
            .iter()
            .any(|c| c.id == *id && c.parent_id.is_none())
    }) {
        return Err(ServerFnError::new(
            "Selecione categorias principais da sua conta.",
        ));
    }
    r.save(&a, settings).map_err(ServerFnError::new)
}
#[server]
pub async fn rotate(csrf: String) -> Result<String, ServerFnError> {
    let (a, mut r) = management(Some(&csrf), true)?;
    r.rotate(&a).map_err(ServerFnError::new)
}
#[server]
pub async fn revoke(csrf: String) -> Result<(), ServerFnError> {
    let (a, mut r) = management(Some(&csrf), false)?;
    r.revoke(&a).map_err(ServerFnError::new)
}
#[server]
pub async fn available_categories() -> Result<Vec<Category>, ServerFnError> {
    let (a, _) = management(None, false)?;
    let r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    Ok(r.categories(&a)
        .map_err(ServerFnError::new)?
        .into_iter()
        .filter(|c| c.parent_id.is_none())
        .map(|c| Category {
            id: c.id,
            name: c.name,
        })
        .collect())
}
#[cfg(feature = "server")]
pub(super) fn failure(status: http::StatusCode, message: &str) -> ServerFnError {
    ServerFnError::ServerError {
        message: message.into(),
        code: status.as_u16(),
        details: None,
    }
}
#[cfg(feature = "server")]
pub(super) struct Integration {
    account: String,
    repo: Repository,
    settings: Settings,
    portfolio: numamatsu_portfolio::publication::domain::Settings,
    items: Vec<numamatsu_portfolio::catalog::domain::Item>,
    catalog: numamatsu_portfolio::infrastructure::database::Repository,
}
#[cfg(feature = "server")]
fn integration(operation: &str) -> Result<Integration, ServerFnError> {
    let context = crate::transport::security::context()?;
    let token = context
        .parts_mut()
        .headers
        .get(http::header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::to_owned)
        .ok_or_else(|| failure(http::StatusCode::UNAUTHORIZED, "Credencial inválida."))?;
    let repo = Repository::configured().map_err(ServerFnError::new)?;
    let account = repo.authenticate(&token).map_err(|_| {
        failure(
            http::StatusCode::UNAUTHORIZED,
            "Credencial inválida ou expirada.",
        )
    })?;
    integration_for(operation, repo, account)
}
#[cfg(feature = "server")]
pub(super) fn integration_for(
    operation: &str,
    mut repo: Repository,
    account: String,
) -> Result<Integration, ServerFnError> {
    repo.take_request(&account).map_err(|_| {
        failure(
            http::StatusCode::TOO_MANY_REQUESTS,
            "Limite de consultas atingido. Aguarde um minuto.",
        )
    })?;
    authorized_projection(operation, repo, account)
}

/// Internal revalidation keeps all access/projection checks without charging a
/// second external context request to the tenant's quota.
#[cfg(feature = "server")]
fn authorized_projection(
    operation: &str,
    repo: Repository,
    account: String,
) -> Result<Integration, ServerFnError> {
    let mut settings = ensure_access(&repo, &account, operation)?;
    let catalog = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let mut portfolio = catalog.settings(&account).map_err(ServerFnError::new)?;
    settings.whatsapp = business_phone(&repo, &account, &portfolio.whatsapp)?;
    let mut items = catalog.items(&account).map_err(ServerFnError::new)?;
    crate::wms::publication::apply_for(&account, &mut portfolio, &mut items, true);
    crate::finance::publication::apply_for(&account, &mut portfolio, &mut items, true);
    Ok(Integration {
        account,
        repo,
        settings,
        portfolio,
        items,
        catalog,
    })
}
/// Authorization-only guard for inbound delivery; catalog loading and context quotas belong to the context request.
#[cfg(feature = "server")]
pub(super) fn ensure_access(
    repo: &Repository,
    account: &str,
    operation: &str,
) -> Result<Settings, ServerFnError> {
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let settings = repo.settings(account).map_err(ServerFnError::new)?;
    if numamatsu_core::company::require(&db, account).is_err()
        || !settings.enabled
        || ["portfolio", "commercial-attendant"]
            .iter()
            .any(|key| numamatsu_core::module_registry::public_access(&db, account, key).is_err())
    {
        repo.record(account, operation, "blocked")
            .map_err(ServerFnError::new)?;
        return Err(failure(
            http::StatusCode::FORBIDDEN,
            "Atendimento indisponível.",
        ));
    }
    Ok(settings)
}
// Stable JSON POST endpoints for n8n. Bearer auth is independent of browser sessions.
#[server(prefix = "/api/v1/attendant", endpoint = "catalog")]
pub async fn catalog(query: Query) -> Result<Catalog, ServerFnError> {
    let i = integration("catalog")?;
    let result = numamatsu_commercial_attendant::domain::catalog(
        &i.settings,
        &i.portfolio,
        &i.items,
        &query,
    )
    .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Consulta inválida."))?;
    i.repo
        .record(&i.account, "catalog", "ok")
        .map_err(ServerFnError::new)?;
    Ok(result)
}
#[server(prefix = "/api/v1/attendant", endpoint = "categories")]
pub async fn categories() -> Result<Vec<Category>, ServerFnError> {
    let i = integration("categories")?;
    let categories = i
        .catalog
        .categories(&i.account)
        .map_err(ServerFnError::new)?
        .into_iter()
        .filter(|c| {
            c.parent_id.is_none()
                && i.items
                    .iter()
                    .any(|item| item.category_id == c.id && i.settings.allows(item))
        })
        .map(|c| Category {
            id: c.id,
            name: c.name,
        })
        .collect();
    i.repo
        .record(&i.account, "categories", "ok")
        .map_err(ServerFnError::new)?;
    Ok(categories)
}
#[server(prefix = "/api/v1/attendant", endpoint = "status")]
pub async fn status() -> Result<Status, ServerFnError> {
    let i = integration("status")?;
    i.repo
        .record(&i.account, "status", "ok")
        .map_err(ServerFnError::new)?;
    Ok(Status{name:i.settings.name,whatsapp:i.settings.whatsapp,price:i.settings.price&&!i.portfolio.hide_price,stock:i.settings.stock&&!i.portfolio.hide_stock,instructions:"Use somente os dados retornados nesta consulta. Informações ausentes ou bloqueadas não podem ser inferidas, recuperadas de histórico ou de outra fonte. Não encaminhe para terceiros. Não afirme disponibilidade sem estoque autorizado. Consulte novamente a cada mensagem; não mantenha cópia do catálogo.".into()})
}
#[server(prefix = "/api/v1/attendant", endpoint = "answer")]
pub async fn answer(question: Question) -> Result<Answer, ServerFnError> {
    let i = integration("answer")?;
    let response = numamatsu_commercial_attendant::domain::answer(
        &i.settings,
        &i.portfolio,
        &i.items,
        &question,
    )
    .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Mensagem inválida."))?;
    i.repo
        .record(&i.account, "answer", &response.status)
        .map_err(ServerFnError::new)?;
    Ok(response)
}
#[server(prefix = "/api/v1/attendant", endpoint = "image")]
pub async fn media(
    item: String,
    image: String,
) -> Result<numamatsu_portfolio::catalog::domain::Photo, ServerFnError> {
    let i = integration("image")?;
    if !i.settings.images
        || !i.items.iter().any(|entry| {
            entry.id == item && i.settings.allows(entry) && entry.images.contains(&image)
        })
    {
        i.repo
            .record(&i.account, "image", "blocked")
            .map_err(ServerFnError::new)?;
        return Err(failure(http::StatusCode::NOT_FOUND, "Imagem indisponível."));
    }
    let photo = i
        .catalog
        .photo(&i.account, &image)
        .map_err(|_| failure(http::StatusCode::NOT_FOUND, "Imagem indisponível."))?;
    i.repo
        .record(&i.account, "image", "ok")
        .map_err(ServerFnError::new)?;
    Ok(photo)
}

#[cfg(feature = "server")]
fn context_data(integration: Integration) -> Result<(Vec<u8>, bool), ServerFnError> {
    let request = crate::transport::security::context()?;
    let accept = request
        .parts_mut()
        .headers
        .get(http::header::ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let context = projected_context(&integration)?;
    let gzip = numamatsu_commercial_attendant::infrastructure::context::accepts_gzip(&accept);
    let bytes = numamatsu_commercial_attendant::infrastructure::context::encode(&context, gzip)
        .map_err(ServerFnError::new)?;
    integration
        .repo
        .record(&integration.account, "context", "ok")
        .map_err(ServerFnError::new)?;
    Ok((bytes, gzip))
}
#[cfg(feature = "server")]
fn context_response(
    result: Result<(Vec<u8>, bool), ServerFnError>,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    use dioxus::server::axum::{body::Body, response::Response};
    let (status, bytes, gzip) = match result {
        Ok((bytes, gzip)) => (http::StatusCode::OK, bytes, gzip),
        Err(error) => {
            let code = if let ServerFnError::ServerError { code, .. } = &error {
                *code
            } else {
                500
            };
            let bytes = serde_json::to_vec(&serde_json::json!({"error":"Catálogo indisponível."}))
                .unwrap_or_default();
            (
                http::StatusCode::from_u16(code).unwrap_or(http::StatusCode::INTERNAL_SERVER_ERROR),
                bytes,
                false,
            )
        }
    };
    let mut builder = Response::builder()
        .status(status)
        .header(
            http::header::CONTENT_TYPE,
            "application/json; charset=utf-8",
        )
        .header(http::header::CACHE_CONTROL, "no-store")
        .header(http::header::VARY, "Accept-Encoding")
        .header(http::header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if gzip {
        builder = builder.header(http::header::CONTENT_ENCODING, "gzip");
    }
    Ok(builder
        .body(Body::from(bytes))
        .expect("static response headers are valid"))
}

#[cfg(feature = "server")]
#[post("/api/v1/attendant/context")]
pub async fn context_bundle() -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    context_response(integration("context").and_then(context_data))
}
#[cfg(feature = "server")]
fn resolve_context(
    product: Option<&str>,
    slug: Option<&str>,
    company: Option<&str>,
) -> Result<(Vec<u8>, bool), ServerFnError> {
    let context = crate::transport::security::context()?;
    let token = context
        .parts_mut()
        .headers
        .get(http::header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::to_owned)
        .ok_or_else(|| failure(http::StatusCode::UNAUTHORIZED, "Credencial inválida."))?;
    let repo = Repository::configured().map_err(ServerFnError::new)?;
    // Legacy reference routes accept only tenant-scoped credentials.
    // A platform-wide key is never sufficient to select another company's context.
    let scope = Some(
        repo.authenticate(&token)
            .map_err(|_| failure(http::StatusCode::UNAUTHORIZED, "Credencial inválida."))?,
    );
    let catalog = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let (account, uuid) = if let Some(product) = product {
        let (account, id) = catalog
            .account_by_item_uuid(product)
            .map_err(|_| failure(http::StatusCode::NOT_FOUND, "Catálogo indisponível."))?;
        (account, Some(id))
    } else if let Some(company) = company {
        let account = numamatsu_portfolio::catalog::items::infrastructure::normalize_uuid(company)
            .map_err(|_| failure(http::StatusCode::NOT_FOUND, "Catálogo indisponível."))?;
        (account, None)
    } else {
        let slug = slug
            .filter(|slug| slug.len() <= 60)
            .ok_or_else(|| failure(http::StatusCode::NOT_FOUND, "Catálogo indisponível."))?;
        (
            catalog
                .account_by_slug(slug)
                .map_err(|_| failure(http::StatusCode::NOT_FOUND, "Catálogo indisponível."))?,
            None,
        )
    };
    if scope.as_ref().is_some_and(|scope| scope != &account) {
        return Err(failure(
            http::StatusCode::NOT_FOUND,
            "Catálogo indisponível.",
        ));
    }
    let integration = integration_for("context", repo, account)?;
    if let Some(uuid) = uuid {
        if !integration
            .items
            .iter()
            .any(|item| item.id == uuid && integration.settings.allows(item))
        {
            integration
                .repo
                .record(&integration.account, "context", "blocked")
                .map_err(ServerFnError::new)?;
            return Err(failure(
                http::StatusCode::NOT_FOUND,
                "Catálogo indisponível.",
            ));
        }
    }
    context_data(integration)
}
#[cfg(feature = "server")]
#[post("/api/v1/attendant/context/{product_id}")]
pub async fn product_context(
    product_id: String,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    context_response(resolve_context(Some(&product_id), None, None))
}
#[cfg(feature = "server")]
#[post("/api/v1/attendant/context/site/{slug}")]
pub async fn site_context(
    slug: String,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    context_response(resolve_context(None, Some(&slug), None))
}

#[server]
pub async fn shareable_items() -> Result<Vec<SharedItem>, ServerFnError> {
    let (a, _) = management(None, false)?;
    let catalog = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    Ok(catalog
        .items(&a)
        .map_err(ServerFnError::new)?
        .into_iter()
        .map(|item| SharedItem {
            uuid: item.id.clone(),
            id: item.display_id().into(),
            name: item.name,
            kind: item.kind,
        })
        .collect())
}
#[cfg(feature = "server")]
pub(super) fn service_management(csrf: Option<&str>) -> Result<Repository, ServerFnError> {
    let (_, session) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    numamatsu_core::authorization::application::admin(&session).map_err(ServerFnError::new)?;
    Repository::configured().map_err(ServerFnError::new)
}
#[server]
pub async fn service_connection() -> Result<Option<i64>, ServerFnError> {
    service_management(None)?
        .service_expiry()
        .map_err(ServerFnError::new)
}
#[server]
pub async fn rotate_service(csrf: String) -> Result<String, ServerFnError> {
    service_management(Some(&csrf))?
        .rotate_service()
        .map_err(ServerFnError::new)
}
#[server]
pub async fn revoke_service(csrf: String) -> Result<(), ServerFnError> {
    service_management(Some(&csrf))?
        .revoke_service()
        .map_err(ServerFnError::new)
}

#[cfg(feature = "server")]
#[post("/api/v1/attendant/context/company/{company_id}")]
pub async fn company_context(
    company_id: String,
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    context_response(resolve_context(None, None, Some(&company_id)))
}

/// No body parameters. A signed event grant or the trusted n8n service credential
/// plus a previously verified receiving WhatsApp number determines the tenant.
#[cfg(feature = "server")]
#[post("/api/v1/attendant/solicitar-contexto-service")]
pub async fn solicitar_contexto_service(
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    let result = (|| {
        let repo = Repository::configured().map_err(ServerFnError::new)?;
        let request = crate::transport::security::context()?;
        let bearer = request
            .parts_mut()
            .headers
            .get(http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("")
            .to_owned();
        let account = if bearer.starts_with("nms_") {
            if !repo
                .authenticate_service(&bearer)
                .map_err(ServerFnError::new)?
            {
                return Err(failure(
                    http::StatusCode::UNAUTHORIZED,
                    "Credencial inválida ou expirada.",
                ));
            }
            if repo
                .integration_config()
                .map_err(ServerFnError::new)?
                .is_some_and(|c| !c.enabled)
            {
                return Err(failure(http::StatusCode::FORBIDDEN, "Integração pausada."));
            }
            // A permanent service credential always resolves the one installed company.
            // Reject legacy tenant selectors rather than silently route another business.
            if request
                .parts_mut()
                .headers
                .contains_key("x-whatsapp-phone-number-id")
            {
                return Err(failure(
                    http::StatusCode::BAD_REQUEST,
                    "Use a conexão única da Milacan, sem selecionar WhatsApp ou empresa.",
                ));
            }
            let db = numamatsu_core::runtime::database::Database::configured()
                .map_err(ServerFnError::new)?;
            numamatsu_core::company::selected(&db)
                .map_err(ServerFnError::new)?
                .ok_or_else(|| {
                    failure(
                        http::StatusCode::FORBIDDEN,
                        "A empresa Milacan ainda não foi definida.",
                    )
                })?
        } else {
            super::meta::server::grant_from_request()?.account
        };
        context_data(integration_for("context", repo, account)?)
    })();
    context_response(result)
}

#[cfg(feature = "server")]
fn projected_context(integration: &Integration) -> Result<Context, ServerFnError> {
    let categories = integration
        .catalog
        .categories(&integration.account)
        .map_err(ServerFnError::new)?;
    let mut context = numamatsu_commercial_attendant::domain::build_context(
        &integration.settings,
        &integration.portfolio,
        &integration.items,
        &categories,
    );
    context.company_id = integration.account.clone();
    context.revision = numamatsu_commercial_attendant::infrastructure::context::revision(&context)
        .map_err(ServerFnError::new)?;
    Ok(context)
}

#[cfg(feature = "server")]
pub(crate) fn current_revision(account: &str) -> Result<String, ServerFnError> {
    let repo = Repository::configured().map_err(ServerFnError::new)?;
    projected_context(&authorized_projection("reply", repo, account.into())?).map(|c| c.revision)
}

#[cfg(feature = "server")]
fn business_phone(
    repo: &Repository,
    account: &str,
    fallback: &str,
) -> Result<String, ServerFnError> {
    Ok(repo
        .meta_connection(account)
        .map_err(ServerFnError::new)?
        .filter(|c| {
            c.expires == 0 || c.expires > numamatsu_commercial_attendant::infrastructure::now()
        })
        .map(|c| {
            c.display_phone
                .chars()
                .filter(char::is_ascii_digit)
                .collect()
        })
        .filter(|p: &String| !p.is_empty())
        .unwrap_or_else(|| fallback.into()))
}
