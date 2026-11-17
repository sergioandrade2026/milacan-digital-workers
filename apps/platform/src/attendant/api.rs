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
    settings.whatsapp = p.settings(&a).map_err(ServerFnError::new)?.whatsapp;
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
    next_cursor: Option<String>,
    catalog: numamatsu_portfolio::infrastructure::database::Repository,
}
#[cfg(feature = "server")]
fn integration(operation: &str) -> Result<Integration, ServerFnError> {
    integration_page(operation, None)
}
#[cfg(feature = "server")]
fn integration_page(
    operation: &str,
    page: Option<numamatsu_portfolio::catalog::domain::PageQuery>,
) -> Result<Integration, ServerFnError> {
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
    let account = if token.starts_with("nms_") {
        if !repo
            .authenticate_service(&token)
            .map_err(ServerFnError::new)?
        {
            return Err(failure(
                http::StatusCode::UNAUTHORIZED,
                "Credencial inválida ou expirada.",
            ));
        }
        let db = numamatsu_core::runtime::database::Database::configured()
            .map_err(ServerFnError::new)?;
        numamatsu_core::company::selected(&db)
            .map_err(ServerFnError::new)?
            .ok_or_else(|| {
                failure(
                    http::StatusCode::FORBIDDEN,
                    "Defina a conta Milacan na administração.",
                )
            })?
    } else {
        repo.authenticate(&token).map_err(|_| {
            failure(
                http::StatusCode::UNAUTHORIZED,
                "Credencial inválida ou expirada.",
            )
        })?
    };
    if context
        .parts_mut()
        .headers
        .contains_key("x-whatsapp-phone-number-id")
    {
        return Err(failure(
            http::StatusCode::BAD_REQUEST,
            "Não selecione empresa ou telefone nesta API.",
        ));
    }
    integration_for_page(operation, repo, account, page)
}
#[cfg(feature = "server")]
fn integration_for_page(
    operation: &str,
    mut repo: Repository,
    account: String,
    page: Option<numamatsu_portfolio::catalog::domain::PageQuery>,
) -> Result<Integration, ServerFnError> {
    repo.take_request(&account).map_err(|_| {
        failure(
            http::StatusCode::TOO_MANY_REQUESTS,
            "Limite de consultas atingido. Aguarde um minuto.",
        )
    })?;
    authorized_projection(operation, repo, account, page)
}

/// Internal revalidation keeps all access/projection checks without charging a
/// second external context request to the tenant's quota.
#[cfg(feature = "server")]
fn authorized_projection(
    operation: &str,
    repo: Repository,
    account: String,
    page: Option<numamatsu_portfolio::catalog::domain::PageQuery>,
) -> Result<Integration, ServerFnError> {
    let settings = ensure_access(&repo, &account, operation)?;
    let catalog = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let mut portfolio = catalog.settings(&account).map_err(ServerFnError::new)?;
    // HTTP context batches are independent of the number of cards on screen.
    let mut page_query = numamatsu_portfolio::catalog::domain::PageQuery {
        limit: 50,
        ..Default::default()
    };
    let request = crate::transport::security::context()?;
    let uri = request.parts_mut().uri.to_string();
    let url = reqwest::Url::parse(&format!("http://context.local{uri}"))
        .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Consulta inválida."))?;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "cursor" if !value.is_empty() => page_query.cursor = Some(value.into_owned()),
            "search" => page_query.search = value.into_owned(),
            "id" => page_query.id = value.into_owned(),
            "limit" => {
                page_query.limit = value
                    .parse()
                    .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Limite inválido."))?
            }
            _ => {}
        }
    }
    if let Some(page) = page {
        page_query = page;
    }
    page_query
        .validate()
        .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Consulta inválida."))?;
    let excluded: Vec<_> = settings.excluded_items.iter().cloned().collect();
    let page = catalog
        .items_page(
            &account,
            &page_query,
            true,
            (!settings.all_categories).then_some(settings.categories.as_slice()),
            &excluded,
        )
        .map_err(ServerFnError::new)?;
    let mut items = page.items;
    crate::wms::publication::apply_for(&account, &mut portfolio, &mut items, true);
    crate::finance::publication::apply_for(&account, &mut portfolio, &mut items, true);
    Ok(Integration {
        account,
        repo,
        settings,
        portfolio,
        items,
        next_cursor: page.next_cursor,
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
    let i = integration_page(
        "catalog",
        Some(numamatsu_portfolio::catalog::domain::PageQuery {
            id: query.id.clone(),
            search: query.search.clone(),
            offset: query.offset,
            limit: 21,
            ..Default::default()
        }),
    )?;
    let mut query = query;
    let offset = query.offset;
    query.offset = 0;
    let mut result = numamatsu_commercial_attendant::domain::catalog(
        &i.settings,
        &i.portfolio,
        &i.items,
        &query,
    )
    .map_err(|_| failure(http::StatusCode::BAD_REQUEST, "Consulta inválida."))?;
    result.next_offset = result.next_offset.map(|next| offset + next);
    i.repo
        .record(&i.account, "catalog", "ok")
        .map_err(ServerFnError::new)?;
    Ok(result)
}
#[server(prefix = "/api/v1/attendant", endpoint = "categories")]
pub async fn categories() -> Result<Vec<Category>, ServerFnError> {
    let i = integration("categories")?;
    let excluded: Vec<_> = i.settings.excluded_items.iter().cloned().collect();
    let allowed = i
        .catalog
        .published_category_ids(
            &i.account,
            (!i.settings.all_categories).then_some(i.settings.categories.as_slice()),
            &excluded,
        )
        .map_err(ServerFnError::new)?;
    let categories = i
        .catalog
        .categories(&i.account)
        .map_err(ServerFnError::new)?
        .into_iter()
        .filter(|c| c.parent_id.is_none() && allowed.contains(&c.id))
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
    let i = integration_page(
        "answer",
        Some(numamatsu_portfolio::catalog::domain::PageQuery {
            id: question.id.clone(),
            search: if question.id.is_empty() {
                question.text.clone()
            } else {
                String::new()
            },
            ..Default::default()
        }),
    )?;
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
    let i = integration_page(
        "image",
        Some(numamatsu_portfolio::catalog::domain::PageQuery {
            id: item.clone(),
            ..Default::default()
        }),
    )?;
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
    let integration = integration_for_page(
        "context",
        repo,
        account,
        uuid.as_ref()
            .map(|id| numamatsu_portfolio::catalog::domain::PageQuery {
                id: id.clone(),
                ..Default::default()
            }),
    )?;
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
pub async fn shareable_items(
    query: numamatsu_portfolio::catalog::domain::PageQuery,
) -> Result<(Vec<SharedItem>, Option<String>), ServerFnError> {
    let (a, _) = management(None, false)?;
    let catalog = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let page = catalog
        .items_page(&a, &query, false, None, &[])
        .map_err(ServerFnError::new)?;
    Ok((
        page.items
            .into_iter()
            .map(|item| SharedItem {
                uuid: item.id.clone(),
                id: item.display_id().into(),
                name: item.name,
                kind: item.kind,
            })
            .collect(),
        page.next_cursor,
    ))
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

/// Raw JSON context API for the n8n HTTP Request node. No Meta credentials or body.
#[cfg(feature = "server")]
#[post("/api/v1/attendant/solicitar-contexto-service")]
pub async fn solicitar_contexto_service(
) -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    context_response(integration("context").and_then(context_data))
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
    context.next_cursor = integration.next_cursor.clone();
    if context.next_cursor.is_some() {
        context.instructions.push_str(" Esta resposta é uma página parcial. Consulte as próximas páginas usando next_cursor antes de afirmar que um item ou preço não existe no catálogo.");
    }
    context.revision = numamatsu_commercial_attendant::infrastructure::context::revision(&context)
        .map_err(ServerFnError::new)?;
    Ok(context)
}
