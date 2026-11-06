use numamatsu_portfolio::{catalog::domain::Item, publication::domain::Settings};
pub fn enabled(account: &str) -> bool {
    numamatsu_core::runtime::database::Database::configured()
        .and_then(|db| numamatsu_core::module_registry::public_access(&db, account, "wms"))
        .is_ok()
}
/// One source for public templates, product pages and authorized attendant contexts.
/// No unavailable/hidden balance may survive in a DTO or cache payload.
pub fn apply(account: &str, settings: &mut Settings, items: &mut [Item]) {
    apply_for(account, settings, items, false)
}
pub fn apply_for(account: &str, settings: &mut Settings, items: &mut [Item], attendant: bool) {
    for item in items.iter_mut() {
        item.stock = None;
    }
    if !enabled(account) {
        settings.hide_stock = true;
        return;
    }
    settings.hide_stock = false;
    let ids: Vec<_> = items
        .iter()
        .filter(|i| i.kind == "product" && i.active && i.published)
        .map(|i| i.id.clone())
        .collect();
    // Public reads never create stock records or take a stock-mutation lock.
    let balances = numamatsu_wms::infrastructure::Repository::configured()
        .and_then(|r| r.balances_for(account, &ids, attendant));
    let Ok(balances) = balances else {
        settings.hide_stock = true;
        return;
    };
    for item in items.iter_mut().filter(|i| i.kind == "product" && i.active) {
        item.stock = balances.get(&item.id).and_then(|value| {
            serde_json::from_str(&numamatsu_wms::domain::display_quantity(*value)).ok()
        });
    }
}
