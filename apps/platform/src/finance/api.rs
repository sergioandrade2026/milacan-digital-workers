use dioxus::prelude::*;
use numamatsu_finance::domain::*;
use numamatsu_portfolio::catalog::domain::Item;
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PricedItem {
    pub item: Item,
    pub price: Price,
}
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Quote {
    pub name: String,
    pub amount: i64,
    pub token: String,
    pub kind: String,
    pub mode: numamatsu_finance::inter::PaymentMode,
}
#[cfg(feature = "server")]
fn access(csrf: Option<&str>) -> Result<String, ServerFnError> {
    let (db, s) = if let Some(c) = csrf {
        crate::transport::security::write(c)?
    } else {
        crate::transport::security::read()?
    };
    numamatsu_core::module_access::application::require(&db, &s, "finance")
        .map_err(ServerFnError::new)
}
#[server]
pub async fn prices(
    query: numamatsu_portfolio::catalog::domain::PageQuery,
) -> Result<(Vec<PricedItem>, Option<String>), ServerFnError> {
    let a = access(None)?;
    let page = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .and_then(|r| r.items_page(&a, &query, false, None, &[]))
        .map_err(ServerFnError::new)?;
    let ids: Vec<_> = page.items.iter().map(|item| item.id.clone()).collect();
    let prices = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.prices_for(&a, &ids))
        .map_err(ServerFnError::new)?;
    let items = page.items;
    Ok((
        items
            .into_iter()
            .map(|item| {
                let price = prices.get(&item.id).cloned().unwrap_or_else(|| Price {
                    id: item.id.clone(),
                    ..Price::default()
                });
                PricedItem { item, price }
            })
            .collect(),
        page.next_cursor,
    ))
}
#[server]
pub async fn save_price(price: Price, csrf: String) -> Result<(), ServerFnError> {
    let a = access(Some(&csrf))?;
    numamatsu_portfolio::infrastructure::database::Repository::configured()
        .and_then(|r| r.item(&a, &price.id))
        .map_err(ServerFnError::new)?;
    numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|mut r| r.save_price(&a, &price))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn report(days: u32, production: Option<bool>) -> Result<Report, ServerFnError> {
    let a = access(None)?;
    let mut report = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| {
            if let Some(production) = production {
                r.report_dataset(&a, days, production)
            } else {
                r.report(&a, days)
            }
        })
        .map_err(ServerFnError::new)?;
    let sold: Vec<_> = report.ranking.iter().map(|m| m.id.clone()).collect();
    let (unsold, examples) =
        numamatsu_portfolio::infrastructure::database::Repository::configured()
            .and_then(|r| r.unsold_summary(&a, &sold))
            .map_err(ServerFnError::new)?;
    if unsold > 0 {
        report.insights.push(format!(
            "{} itens não tiveram vendas no período. Destaque {} no seu portfólio.",
            unsold,
            examples.join(", ")
        ));
    }
    if let Some(leader) = report.ranking.iter().max_by_key(|m| m.revenue) {
        report.insights.push(format!(
            "{} gerou a maior receita: {}.",
            leader.name,
            money(leader.revenue)
        ));
    }
    Ok(report)
}
#[cfg(feature = "server")]
fn product(slug: &str, id: &str) -> Result<(String, Item), ServerFnError> {
    let (_, a, r) = crate::portfolio::api::publication(slug)?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    numamatsu_core::company::require(&db, &a).map_err(ServerFnError::new)?;
    if !numamatsu_finance::inter::service::status(&a)
        .map_err(ServerFnError::new)?
        .production_charges_enabled
    {
        return Err(ServerFnError::new(
            "O administrador precisa configurar o Pix Inter de produção.",
        ));
    }
    if !super::publication::enabled(&a) {
        return Err(ServerFnError::new("Compras indisponíveis."));
    }
    let i = r.item(&a, id).map_err(ServerFnError::new)?;
    if !i.active || !i.published {
        return Err(ServerFnError::new("Item indisponível."));
    }
    Ok((a, i))
}
#[server]
pub async fn quote(slug: String, item: String) -> Result<Quote, ServerFnError> {
    let (a, i) = product(&slug, &item)?;
    let p = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.price(&a, &i.id))
        .map_err(ServerFnError::new)?
        .filter(|p| p.total() > 0)
        .ok_or_else(|| ServerFnError::new("Este item ainda não está disponível para compra."))?;
    Ok(Quote {
        name: i.name,
        amount: p.total(),
        token: numamatsu_finance::infrastructure::id(),
        kind: i.kind,
        mode: numamatsu_finance::inter::repository::Repository::configured()
            .and_then(|r| r.checkout_mode(&a))
            .map_err(ServerFnError::new)?,
    })
}
#[server]
pub async fn begin(
    slug: String,
    item: String,
    token: String,
    name: String,
    cpf: String,
    csrf: String,
    expected_mode: numamatsu_finance::inter::PaymentMode,
) -> Result<Payment, ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate_public(&c, &csrf)?;
    let (name, cpf) = buyer(&name, &cpf).map_err(ServerFnError::new)?;
    let (a, i) = product(&slug, &item)?;
    let repo = numamatsu_finance::inter::repository::Repository::configured()
        .map_err(ServerFnError::new)?;
    let mode = repo.checkout_mode(&a).map_err(ServerFnError::new)?;
    if mode != expected_mode {
        return Err(ServerFnError::new(
            "O modo de pagamento mudou. Recarregue a página antes de continuar.",
        ));
    }
    if mode == numamatsu_finance::inter::PaymentMode::Test {
        return Err(ServerFnError::new("Compras simuladas foram desativadas."));
    }
    let price = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.price(&a, &item))
        .map_err(ServerFnError::new)?
        .filter(|p| p.total() > 0)
        .ok_or_else(|| ServerFnError::new("Preço indisponível."))?;
    let input = numamatsu_finance::inter::CreateInput {
        request_id: token.clone(),
        item_id: item.clone(),
        payer_name: name,
        cpf,
    };
    let result = numamatsu_finance::inter::service::reserve_checkout(
        &a,
        input,
        &i.name,
        price.total(),
        &i.kind,
        price.cents - price.total(),
    );
    match repo.public_payment(&a, &token, &item) {
        Ok(payment) => Ok(payment),
        Err(error) => Err(ServerFnError::new(result.err().unwrap_or(error))),
    }
}
#[server]
pub async fn confirm(
    slug: String,
    item: String,
    token: String,
    csrf: String,
) -> Result<(), ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate_public(&c, &csrf)?;
    let _ = (slug, item, token);
    Err(ServerFnError::new(
        "Pagamentos são confirmados exclusivamente pelo Inter.",
    ))
}

#[server]
pub async fn payment_status(
    slug: String,
    item: String,
    token: String,
    csrf: String,
) -> Result<Payment, ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate_public(&c, &csrf)?;
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ServerFnError::new("Compra não encontrada."));
    }
    let (_, a, _) = crate::portfolio::api::publication(&slug)?;
    numamatsu_finance::inter::repository::Repository::configured()
        .and_then(|r| r.public_payment(&a, &token, &item))
        .map_err(|_| ServerFnError::new("Compra não encontrada."))
}
#[server]
pub async fn transactions() -> Result<Vec<numamatsu_finance::inter::PaymentOverview>, ServerFnError>
{
    let a = access(None)?;
    numamatsu_finance::inter::repository::Repository::configured()
        .and_then(|r| r.status_rows(&a))
        .map_err(ServerFnError::new)
}
