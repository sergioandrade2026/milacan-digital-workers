use crate::{
    accounts::domain::{AccountSummary, Profile},
    plans::domain::Subscription,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountOverview {
    pub account: AccountSummary,
    pub owner_email: String,
    pub subscription: Option<Subscription>,
    pub profile: Profile,
}
