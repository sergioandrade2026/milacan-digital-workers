use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::*;
use std::collections::BTreeMap;

#[cfg(feature = "server")]
fn repository(
    csrf: Option<&str>,
    admin: bool,
) -> Result<
    (
        String,
        numamatsu_portfolio::infrastructure::database::Repository,
    ),
    ServerFnError,
> {
    let (db, session) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    let account = if admin {
        numamatsu_core::authorization::application::templates(&session)
            .map_err(ServerFnError::new)?;
        String::new()
    } else {
        numamatsu_core::module_access::application::require(&db, &session, "portfolio")
            .map_err(ServerFnError::new)?
    };
    let repo = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    Ok((account, repo))
}
#[server]
pub async fn admin_templates() -> Result<Vec<DesignInfo>, ServerFnError> {
    repository(None, true)?
        .1
        .templates(true)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn save_design(design: Design, csrf: String) -> Result<String, ServerFnError> {
    repository(Some(&csrf), true)?
        .1
        .save_template(design)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn set_available(
    template: String,
    enabled: bool,
    csrf: String,
) -> Result<(), ServerFnError> {
    repository(Some(&csrf), true)?
        .1
        .set_template_enabled(&template, enabled)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn delete_design(id: String, csrf: String) -> Result<(), ServerFnError> {
    repository(Some(&csrf), true)?
        .1
        .remove_template(&id)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn admin_page(template: String, id: String) -> Result<Page, ServerFnError> {
    repository(None, true)?
        .1
        .template_page(&template, &id)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn save_page(
    template: String,
    page: Page,
    csrf: String,
) -> Result<String, ServerFnError> {
    repository(Some(&csrf), true)?
        .1
        .save_template_page(&template, page)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn delete_page(template: String, id: String, csrf: String) -> Result<(), ServerFnError> {
    repository(Some(&csrf), true)?
        .1
        .remove_template_page(&template, &id)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn available_templates() -> Result<Vec<DesignInfo>, ServerFnError> {
    repository(None, false)?
        .1
        .templates(false)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn selection() -> Result<Selection, ServerFnError> {
    let (account, repo) = repository(None, false)?;
    repo.template_selection(&account)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn values(template: String) -> Result<BTreeMap<String, String>, ServerFnError> {
    let (account, repo) = repository(None, false)?;
    if !repo
        .template(&template)
        .map_err(ServerFnError::new)?
        .enabled
    {
        return Err(ServerFnError::new("Template indisponível."));
    }
    repo.template_values(&account, &template)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn apply(
    template: String,
    values: BTreeMap<String, String>,
    csrf: String,
) -> Result<(), ServerFnError> {
    let (account, mut repo) = repository(Some(&csrf), false)?;
    repo.apply_template(&account, &template, values)
        .map_err(ServerFnError::new)
}

pub type Rendered = (
    Document,
    numamatsu_portfolio::publication::domain::Settings,
    Vec<numamatsu_portfolio::catalog::domain::Category>,
    Vec<numamatsu_portfolio::catalog::domain::Item>,
);
#[server]
pub async fn preview_document(template: String, page: String) -> Result<Rendered, ServerFnError> {
    let (db, session) = crate::transport::security::read()?;
    let admin = session.user.platform_admin || session.template_editor;
    let repo = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)?;
    let account = if admin {
        "0".repeat(32)
    } else {
        numamatsu_core::module_access::application::require(&db, &session, "portfolio")
            .map_err(ServerFnError::new)?
    };
    let mut settings = if admin {
        numamatsu_portfolio::publication::domain::Settings {
            slug: "previa".into(),
            logo: "Sua empresa".into(),
            about: "Conte a história da sua empresa.".into(),
            contact: "Informações de contato da sua empresa.".into(),
            ..Default::default()
        }
    } else {
        repo.settings(&account).map_err(ServerFnError::new)?
    };
    if settings.logo.is_empty() {
        settings.logo = "Sua empresa".into();
    }
    if settings.slug.is_empty() {
        settings.slug = "previa".into();
    }
    let document = repo
        .template_document(&account, &template, &page, &settings, admin)
        .map_err(ServerFnError::new)?
        .ok_or_else(|| ServerFnError::new("Página indisponível."))?;
    fn has_catalog(nodes: &[Node]) -> bool {
        nodes.iter().any(|node| match node {
            Node::Catalog | Node::ItemDetails => true,
            Node::Element { children, .. } => has_catalog(children),
            _ => false,
        })
    }
    let catalog = has_catalog(&document.nodes);
    let categories = if admin || !catalog {
        vec![]
    } else {
        repo.categories(&account).map_err(ServerFnError::new)?
    };
    let mut items: Vec<numamatsu_portfolio::catalog::domain::Item> = if admin || !catalog {
        vec![]
    } else {
        let mut source = repo
            .items_page(&account, &Default::default(), true, None, &[])
            .map_err(ServerFnError::new)?
            .items;
        crate::wms::publication::apply(&account, &mut settings, &mut source);
        crate::finance::publication::apply(&account, &mut settings, &mut source);
        source
            .into_iter()
            .filter_map(|i| settings.public_item(i))
            .collect()
    };
    fn has_details(nodes: &[Node]) -> bool {
        nodes.iter().any(|n| match n {
            Node::ItemDetails => true,
            Node::Element { children, .. } => has_details(children),
            _ => false,
        })
    }
    if has_details(&document.nodes) && items.is_empty() {
        items.push(numamatsu_portfolio::catalog::domain::Item {id:"00000000000040008000000000000001".into(),name:"Produto de exemplo".into(),description:"Aqui aparecem os detalhes preenchidos e as informações que sua empresa permite exibir.".into(),sku:"00000000000040008000000000000001".into(),kind:"product".into(),active:true,published:true,..Default::default()});
    }
    Ok((document, settings, categories, items))
}
#[server]
pub async fn public_document(
    slug: String,
    page: String,
) -> Result<Option<Rendered>, ServerFnError> {
    let (mut settings, account, repo) = crate::portfolio::api::publication(&slug)?;
    let selection = repo
        .template_selection(&account)
        .map_err(ServerFnError::new)?;
    let Some(template) = selection.template else {
        return Ok(None);
    };
    let document = repo
        .template_document(&account, &template, &page, &settings, false)
        .map_err(ServerFnError::new)?;
    let Some(document) = document else {
        return Ok(None);
    };
    if document
        .pages
        .iter()
        .any(|p| p.slug == page && p.item_detail)
    {
        return Ok(None);
    }
    let categories = repo.categories(&account).map_err(ServerFnError::new)?;
    let mut source = repo
        .items_page(&account, &Default::default(), true, None, &[])
        .map_err(ServerFnError::new)?
        .items;
    crate::wms::publication::apply(&account, &mut settings, &mut source);
    crate::finance::publication::apply(&account, &mut settings, &mut source);
    let items = source
        .into_iter()
        .filter_map(|i| settings.public_item(i))
        .collect();
    Ok(Some((document, settings, categories, items)))
}

#[server]
pub async fn preview_snapshot(template: String, page: String) -> Result<String, ServerFnError> {
    // Authorization and tenant-specific filtering run before every cache lookup.
    let mut data = preview_document(template, page).await?;
    data.3.truncate(3);
    let mut photos = Vec::new();
    for item in &data.3 {
        let image = if let Some(id) = item.images.first() {
            crate::portfolio::api::photo(id.clone())
                .await
                .ok()
                .map(|p| p.preview)
                .unwrap_or_default()
        } else {
            String::new()
        };
        photos.push(image);
    }
    super::snapshot::render(
        &data,
        &photos,
        &asset!("/assets/template-tailwind.js").to_string(),
    )
}
