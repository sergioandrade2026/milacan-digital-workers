/// Referência de negócio sempre vinculada à conta; não é autorização por si só.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemReference {
    pub account_id: String,
    pub item_id: String,
}

/// Narrow catalog projection consumed by stock management; it carries no prices or supplier secrets.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StockProduct {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub stock: Option<i64>,
}
