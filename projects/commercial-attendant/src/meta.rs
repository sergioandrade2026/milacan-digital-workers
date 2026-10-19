use serde::{Deserialize, Serialize};

/// Public connection status. Never includes provider credentials.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectionStatus {
    pub available: bool,
    pub display_phone: Option<String>,
    pub expired: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Signup {
    pub app_id: String,
    pub config_id: String,
    pub version: String,
    pub nonce: String,
}
#[derive(Deserialize)]
pub struct SignupResult {
    pub code: String,
    pub phone_id: String,
    pub waba_id: String,
}
