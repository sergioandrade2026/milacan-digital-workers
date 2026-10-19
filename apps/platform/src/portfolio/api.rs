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
pub async fn items() -> Result<Vec<Item>, ServerFnError> {
    let (_, a, r) = access(None)?;
    r.items(&a).map_err(ServerFnError::new)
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
#[server]
pub async fn save_item(item: Item, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, session) = crate::transport::security::write(&csrf)?;
    let mut r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    numamatsu_core::module_registry::catalog_mutation(&mut db, &session, |account, limit| {
        r.save_item(account, item, i64::from(limit))?;
        Ok(((), r.count(account)?))
    })
    .map_err(ServerFnError::new)
}
#[server]
pub async fn remove_item(id: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, session) = crate::transport::security::write(&csrf)?;
    let mut r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    numamatsu_core::module_registry::catalog_mutation(&mut db, &session, |account, _| {
        r.remove_item(account, &id)?;
        Ok(((), r.count(account)?))
    })
    .map_err(ServerFnError::new)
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
pub async fn save_settings(settings: Settings, csrf: String) -> Result<(), ServerFnError> {
    let (_, a, mut r) = access(Some(&csrf))?;
    r.save_settings(&a, settings).map_err(ServerFnError::new)
}
#[server]
pub async fn public_site(
    slug: String,
) -> Result<(Settings, Vec<Category>, Vec<Item>), ServerFnError> {
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let a = r.account_by_slug(&slug).map_err(ServerFnError::new)?;
    numamatsu_core::module_registry::public_access(&db, &a, "portfolio")
        .map_err(ServerFnError::new)?;
    let settings = r.settings(&a).map_err(ServerFnError::new)?;
    let mut items = r.items(&a).map_err(ServerFnError::new)?;
    items.retain(|i| i.active && i.published);
    for item in &mut items {
        if settings.hide_price {
            item.price = None;
        }
        if settings.hide_stock {
            item.stock = None;
        }
        if settings.hide_sku {
            item.sku.clear();
        }
    }
    Ok((
        settings,
        r.categories(&a).map_err(ServerFnError::new)?,
        items,
    ))
}
#[server]
pub async fn public_photo(
    slug: String,
    item: String,
    image: String,
) -> Result<Photo, ServerFnError> {
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let r = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let a = r.account_by_slug(&slug).map_err(ServerFnError::new)?;
    numamatsu_core::module_registry::public_access(&db, &a, "portfolio")
        .map_err(ServerFnError::new)?;
    if !r
        .items(&a)
        .map_err(ServerFnError::new)?
        .iter()
        .any(|i| i.id == item && i.active && i.published && i.images.contains(&image))
    {
        return Err(ServerFnError::new("Imagem indisponível."));
    }
    r.photo(&a, &image).map_err(ServerFnError::new)
}
