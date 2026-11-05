use numamatsu_portfolio::infrastructure::database::Repository as Catalog;
use numamatsu_wms::infrastructure::Repository as Stock;
/// Authenticated WMS access grants a narrow product projection, not catalog editing access.
pub fn sync(account: &str) -> Result<(), String> {
    let products = Catalog::configured()?.stock_products(account)?;
    Stock::configured()?.sync_catalog(account, &products)
}
pub fn active(account: &str, id: &str) -> bool {
    Catalog::configured()
        .and_then(|r| r.stock_product_active(account, id))
        .unwrap_or(false)
}
