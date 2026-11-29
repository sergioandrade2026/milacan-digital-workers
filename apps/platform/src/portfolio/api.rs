use dioxus::prelude::*;
use numamatsu_portfolio::{
    catalog::domain::{Category, Item, Photo},
    publication::domain::Settings,
};
#[cfg(feature = "server")]
fn access(
    csrf: Option<&str>,
) -> Result<
    (
        numamatsu_core::runtime::database::Database,
        String,
        numamatsu_portfolio::infrastructure::database::Repository,
    ),
    ServerFnError,
> {
    let (db, session) = if let Some(token) = csrf {
        crate::transport::security::write(token)?
    } else {
        crate::transport::security::read()?
    };
    let account = numamatsu_core::module_access::application::require(&db, &session, "portfolio")
        .map_err(ServerFnError::new)?;
    let repo = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    Ok((db, account, repo))
}
#[server]
pub async fn items(
    query: numamatsu_portfolio::catalog::domain::PageQuery,
) -> Result<numamatsu_portfolio::catalog::domain::ItemPage, ServerFnError> {
    let (_, a, r) = access(None)?;
    r.items_page(&a, &query, false, None, &[])
        .map_err(ServerFnError::new)
}
#[server]
pub async fn categories() -> Result<Vec<Category>, ServerFnError> {
    let (_, a, r) = access(None)?;
    r.categories(&a).map_err(ServerFnError::new)
}
#[server]
pub async fn save_category(category: Category, csrf: String) -> Result<(), ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    r.save_category(&a, category).map_err(ServerFnError::new)
}
#[server]
pub async fn remove_category(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    r.remove_category(&a, &id).map_err(ServerFnError::new)
}
#[cfg(feature = "server")]
fn catalog_write_error(message: String) -> ServerFnError {
    if message.starts_with("Catálogo ocupado.") {
        ServerFnError::ServerError {
            message,
            code: 409,
            details: None,
        }
    } else {
        ServerFnError::new(message)
    }
}
#[server]
pub async fn save_item(item: Item, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, session) = crate::transport::security::write(&csrf)?;
    use numamatsu_portfolio::infrastructure::database::Repository;
    Repository::configured().map_err(catalog_write_error)?;
    numamatsu_core::module_registry::catalog_mutation(&mut db, &session, |account, limit, tx| {
        let delta = i64::from(item.id.is_empty());
        Repository::save_item_in(tx, account, item, i64::from(limit))?;
        Ok(((), delta))
    })
    .map_err(catalog_write_error)
}
#[server]
pub async fn remove_item(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, session) = crate::transport::security::write(&csrf)?;
    use numamatsu_portfolio::infrastructure::database::Repository;
    let r = Repository::configured().map_err(catalog_write_error)?;
    let (account, photos) =
        numamatsu_core::module_registry::catalog_mutation(&mut db, &session, |account, _, tx| {
            let photos = Repository::remove_item_in(tx, account, &id)?;
            Ok(((account.to_owned(), photos), -1))
        })
        .map_err(catalog_write_error)?;
    r.cleanup_item_files(&account, &photos);
    Ok(())
}
#[server]
pub async fn upload(
    upload_id: Option<String>,
    chunk: Vec<u8>,
    finish: bool,
    csrf: String,
) -> Result<String, ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    r.upload(&a, upload_id, chunk, finish)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn discard_images(ids: Vec<String>, csrf: String) -> Result<(), ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    r.discard_images(&a, &ids).map_err(ServerFnError::new)
}
#[server]
pub async fn photo(id: String) -> Result<Photo, ServerFnError> {
    let (_, a, r) = access(None)?;
    r.photo(&a, &id).map_err(ServerFnError::new)
}
#[server]
pub async fn settings() -> Result<Settings, ServerFnError> {
    let (_, a, r) = access(None)?;
    r.settings(&a).map_err(ServerFnError::new)
}
#[server]
pub async fn save_settings(mut settings: Settings, csrf: String) -> Result<(), ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    if !crate::wms::publication::enabled(&a) {
        settings.hide_stock = true;
    }
    r.save_settings(&a, settings).map_err(ServerFnError::new)
}
#[server]
pub async fn apply_appearance(
    theme: String,
    palette: String,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (_, account, mut repo) = access(Some(&csrf))?;
    repo.apply_appearance(&account, &theme, &palette)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn preview_site(
    theme: String,
    palette: String,
) -> Result<(Settings, Vec<Category>, Vec<Item>), ServerFnError> {
    let (_, account, repo) = access(None)?;
    Settings::validate_appearance(&theme, &palette).map_err(ServerFnError::new)?;
    let mut settings = repo.settings(&account).map_err(ServerFnError::new)?;
    settings.theme = theme;
    settings.palette = palette;
    let mut source = repo
        .items_page(&account, &Default::default(), true, None, &[])
        .map_err(ServerFnError::new)?
        .items;
    crate::wms::publication::apply(&account, &mut settings, &mut source);
    crate::finance::publication::apply(&account, &mut settings, &mut source);
    let items = source
        .into_iter()
        .filter_map(|item| settings.public_item(item))
        .collect();
    Ok((
        settings,
        repo.categories(&account).map_err(ServerFnError::new)?,
        items,
    ))
}
#[cfg(feature = "server")]
fn publication_access(
    slug: &str,
) -> Result<
    (
        String,
        numamatsu_portfolio::infrastructure::database::Repository,
    ),
    ServerFnError,
> {
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let account = r.account_by_slug(slug).map_err(ServerFnError::new)?;
    if let Some(site) = super::domains::resolve()? {
        if site.slug != slug {
            return Err(ServerFnError::new("Portfólio indisponível neste domínio."));
        }
    }

    numamatsu_core::module_registry::public_access(&db, &account, "portfolio")
        .map_err(ServerFnError::new)?;
    Ok((account, r))
}

#[cfg(feature = "server")]
pub(crate) fn publication(
    slug: &str,
) -> Result<
    (
        Settings,
        String,
        numamatsu_portfolio::infrastructure::database::Repository,
    ),
    ServerFnError,
> {
    let (account, r) = publication_access(slug)?;
    let mut settings = r.settings(&account).map_err(ServerFnError::new)?;
    if !crate::wms::publication::enabled(&account) {
        settings.hide_stock = true;
    }
    settings.finance_enabled = crate::finance::publication::enabled(&account);
    if !settings.finance_enabled {
        settings.hide_price = true;
    }
    Ok((settings, account, r))
}

#[server]
pub async fn public_settings(slug: String) -> Result<Settings, ServerFnError> {
    let (settings, _, _) = publication(&slug)?;
    Ok(settings)
}

#[server]
pub async fn public_information(slug: String) -> Result<(Settings, String), ServerFnError> {
    let (settings, account, _) = publication(&slug)?;
    Ok((settings, account))
}

#[server]
pub async fn public_items(
    slug: String,
    mut query: numamatsu_portfolio::catalog::domain::PageQuery,
) -> Result<numamatsu_portfolio::catalog::domain::ItemPage, ServerFnError> {
    query.limit = query
        .limit
        .min(numamatsu_portfolio::catalog::domain::PUBLIC_CATALOG_PAGE_SIZE);
    let (mut settings, account, repo) = publication(&slug)?;
    let mut page = repo
        .items_page(&account, &query, true, None, &[])
        .map_err(ServerFnError::new)?;
    crate::wms::publication::apply(&account, &mut settings, &mut page.items);
    crate::finance::publication::apply(&account, &mut settings, &mut page.items);
    page.items = page
        .items
        .into_iter()
        .filter_map(|item| settings.public_item(item))
        .collect();
    Ok(page)
}
#[server]
pub async fn public_site(
    slug: String,
) -> Result<(Settings, Vec<Category>, Vec<Item>), ServerFnError> {
    let (mut settings, account, r) = publication(&slug)?;
    let mut source = r
        .items_page(&account, &Default::default(), true, None, &[])
        .map_err(ServerFnError::new)?
        .items;
    crate::wms::publication::apply(&account, &mut settings, &mut source);
    crate::finance::publication::apply(&account, &mut settings, &mut source);
    let items = source
        .into_iter()
        .filter_map(|item| settings.public_item(item))
        .collect();
    Ok((
        settings,
        r.categories(&account).map_err(ServerFnError::new)?,
        items,
    ))
}

#[server]
pub async fn public_item(
    slug: String,
    item: String,
    kind: String,
) -> Result<(Settings, Item), ServerFnError> {
    if !matches!(kind.as_str(), "product" | "service") {
        return Err(ServerFnError::new("Item indisponível."));
    }
    let (mut settings, account, r) = publication(&slug)?;
    let mut source = [r.item(&account, &item).map_err(ServerFnError::new)?];
    crate::wms::publication::apply(&account, &mut settings, &mut source);
    crate::finance::publication::apply(&account, &mut settings, &mut source);
    let item = settings
        .public_item(source.into_iter().next().unwrap())
        .filter(|item| item.kind == kind)
        .ok_or_else(|| ServerFnError::new("Item indisponível."))?;
    Ok((settings, item))
}

#[server]
pub async fn public_photo(
    slug: String,
    item: String,
    image: String,
) -> Result<Photo, ServerFnError> {
    // Photos need publication permission, not finance/stock/settings queries.
    let (account, r) = publication_access(&slug)?;
    let visible = r.item(&account, &item).map_err(ServerFnError::new)?;
    if !visible.active || !visible.published || !visible.images.contains(&image) {
        return Err(ServerFnError::new("Imagem indisponível."));
    }
    r.photo(&account, &image).map_err(ServerFnError::new)
}

/// A thumbnail request must not perform synchronous database work on an SSR thread.
#[cfg(feature = "server")]
#[get("/api/v1/portfolio/photo")]
pub async fn photo_image() -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    use dioxus::server::axum::{body::Body, response::Response};
    let context = crate::transport::security::context()?;
    let uri = context.parts_mut().uri.to_string();
    let parsed =
        reqwest::Url::parse(&format!("http://localhost{uri}")).map_err(ServerFnError::new)?;
    let pairs: Vec<_> = parsed.query_pairs().collect();
    let parameter = |name: &str| {
        let mut values = pairs.iter().filter(|(key, _)| key == name);
        let value = values.next().map(|(_, value)| value.to_string());
        if values.next().is_some() {
            None
        } else {
            value
        }
    };
    let request = parameter("slug")
        .zip(parameter("item"))
        .zip(parameter("image"))
        .filter(|((slug, item), image)| {
            !slug.is_empty()
                && slug.len() <= 100
                && slug
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                && numamatsu_portfolio::catalog::domain::valid_id(item).is_ok()
                && numamatsu_portfolio::catalog::domain::valid_id(image).is_ok()
        });
    let bytes = if let Some(((slug, item), image)) = request {
        // Keep pool capacity available for the panel and other modules. Waiting
        // for admission yields the SSR thread instead of blocking it.
        static READS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
        let permit = READS.acquire().await.map_err(ServerFnError::new)?;
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            runtime.block_on(context.scope(async move {
                let (account, repo) = publication_access(&slug)?;
                let visible = repo.item(&account, &item).map_err(ServerFnError::new)?;
                if !visible.active || !visible.published || !visible.images.contains(&image) {
                    return Err(ServerFnError::new("Imagem indisponível."));
                }
                repo.photo_bytes(&account, &image)
                    .map_err(ServerFnError::new)
            }))
        })
        .await
        .ok()
        .and_then(Result::ok)
    } else {
        None
    };
    let (status, content_type, body) = match bytes {
        Some(bytes) => (200, "image/webp", bytes),
        None => (404, "text/plain; charset=utf-8", Vec::new()),
    };
    Ok(Response::builder()
        .status(status)
        .header("content-type", content_type)
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .body(Body::from(body))
        .expect("static image response"))
}

#[server]
pub async fn public_item_view(
    slug: String,
    item: String,
    kind: String,
) -> Result<
    (
        Option<numamatsu_portfolio::templates::domain::Document>,
        Settings,
        Item,
    ),
    ServerFnError,
> {
    if !matches!(kind.as_str(), "product" | "service") {
        return Err(ServerFnError::new("Item indisponível."));
    }
    let (mut settings, account, repo) = publication(&slug)?;
    let mut source = [repo.item(&account, &item).map_err(ServerFnError::new)?];
    crate::wms::publication::apply(&account, &mut settings, &mut source);
    crate::finance::publication::apply(&account, &mut settings, &mut source);
    let item = settings
        .public_item(source.into_iter().next().unwrap())
        .filter(|i| i.kind == kind)
        .ok_or_else(|| ServerFnError::new("Item indisponível."))?;
    let mut document = repo
        .template_item_document(&account, &settings)
        .map_err(ServerFnError::new)?;
    if let Some(page) = document.as_mut() {
        page.title = format!("{} · {}", item.name, settings.logo);
    }
    Ok((document, settings, item))
}

#[server]
pub async fn stock_available() -> Result<bool, ServerFnError> {
    let (_, account, _) = access(None)?;
    Ok(crate::wms::publication::enabled(&account))
}
