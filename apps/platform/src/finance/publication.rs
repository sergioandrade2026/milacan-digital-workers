use numamatsu_portfolio::{catalog::domain::Item, publication::domain::Settings};
pub fn enabled(account: &str) -> bool {
    numamatsu_core::runtime::database::Database::configured()
        .and_then(|db| numamatsu_core::module_registry::public_access(&db, account, "finance"))
        .is_ok()
}
pub fn apply(account: &str, settings: &mut Settings, items: &mut [Item]) {
    apply_for(account, settings, items, false)
}
pub fn apply_for(account: &str, settings: &mut Settings, items: &mut [Item], attendant: bool) {
    for item in items.iter_mut() {
        item.price = None;
    }
    settings.finance_enabled = enabled(account);
    settings.hide_price = true;
    if !settings.finance_enabled {
        return;
    }
    let Ok(prices) =
        numamatsu_finance::infrastructure::Repository::configured().and_then(|r| r.prices(account))
    else {
        settings.finance_enabled = false;
        return;
    };
    settings.hide_price = false;
    for item in items.iter_mut().filter(|i| i.active && i.published) {
        if let Some(p) = prices
            .get(&item.id)
            .filter(|p| p.show_price && (!attendant || p.share_price))
        {
            item.price = Some(p.total());
        }
    }
}
