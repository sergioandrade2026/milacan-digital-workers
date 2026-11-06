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
pub async fn prices() -> Result<Vec<PricedItem>, ServerFnError> {
    let a = access(None)?;
    let prices = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.prices(&a))
        .map_err(ServerFnError::new)?;
    let items = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .and_then(|r| r.items(&a))
        .map_err(ServerFnError::new)?;
    Ok(items
        .into_iter()
        .map(|item| {
            let price = prices.get(&item.id).cloned().unwrap_or_else(|| Price {
                id: item.id.clone(),
                ..Price::default()
            });
            PricedItem { item, price }
        })
        .collect())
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
pub async fn report(days: u32) -> Result<Report, ServerFnError> {
    let a = access(None)?;
    let mut report = numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|r| r.report(&a, days))
        .map_err(ServerFnError::new)?;
    let items = numamatsu_portfolio::infrastructure::database::Repository::configured()
        .and_then(|r| r.items(&a))
        .map_err(ServerFnError::new)?;
    let sold: std::collections::HashSet<_> = report.ranking.iter().map(|m| m.id.as_str()).collect();
    let unsold: Vec<_> = items
        .iter()
        .filter(|i| i.active && !sold.contains(i.id.as_str()))
        .collect();
    if !unsold.is_empty() {
        report.insights.push(format!(
            "{} itens não tiveram vendas no período. Destaque {} no seu portfólio.",
            unsold.len(),
            unsold
                .iter()
                .take(3)
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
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
) -> Result<Payment, ServerFnError> {
    let c = crate::transport::security::context()?;
    crate::transport::security::validate_public(&c, &csrf)?;
    let (name, _cpf) = buyer(&name, &cpf).map_err(ServerFnError::new)?;
    let (a, i) = product(&slug, &item)?;
    numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|mut r| r.create_order(&a, &token, &i.id, &i.name, &i.kind, &name))
        .map_err(ServerFnError::new)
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
    let (a, i) = product(&slug, &item)?;
    numamatsu_finance::infrastructure::Repository::configured()
        .and_then(|mut r| r.confirm_simulation(&a, &token, &i.id))
        .map_err(ServerFnError::new)
}
