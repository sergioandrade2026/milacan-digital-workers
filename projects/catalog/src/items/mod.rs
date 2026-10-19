/// Referência de negócio sempre vinculada à conta; não é autorização por si só.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemReference {
    pub account_id: String,
    pub item_id: String,
}
