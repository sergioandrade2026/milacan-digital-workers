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
    #[serde(default)]
    pub progress: bool,
    #[serde(default)]
    pub diagnostic: Option<SignupDiagnostic>,
    #[serde(default)]
    pub error: String,
    pub code: String,
    pub phone_id: String,
    pub waba_id: String,
}

/// Presence flags only: never include OAuth codes, tokens, IDs or provider payloads.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SignupDiagnostic {
    pub ready_to_launch: bool,
    pub login_started: bool,
    pub sdk_callback: bool,
    pub auth_response: bool,
    pub access_token: bool,
    pub sdk_status: String,
    pub user_activation: Option<bool>,
    pub authorization: bool,
    pub signup_event: bool,
    pub completion: bool,
    pub facebook_message: bool,
    pub other_facebook_origin: bool,
    pub browser_blocked: bool,
}

/// Write-only secrets. Never return this DTO from a server function.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IntegrationInput {
    pub enabled: bool,
    pub app_id: String,
    pub config_id: String,
    pub version: String,
    pub n8n_url: String,
    pub app_secret: String,
    pub verify_token: String,
    pub n8n_key: String,
}
impl Default for IntegrationInput {
    fn default() -> Self {
        Self {
            enabled: false,
            app_id: String::new(),
            config_id: String::new(),
            version: "v23.0".into(),
            n8n_url: "https://n8n.numamatsu.site/webhook/numamatsu-whatsapp".into(),
            app_secret: String::new(),
            verify_token: String::new(),
            n8n_key: String::new(),
        }
    }
}
/// Administrative read projection deliberately has no secret values.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct IntegrationOverview {
    pub enabled: bool,
    pub app_id: String,
    pub config_id: String,
    pub version: String,
    pub n8n_url: String,
    pub app_secret_set: bool,
    pub verify_token_set: bool,
    pub n8n_key_set: bool,
    pub saved: bool,
}
impl IntegrationInput {
    pub fn redacted(&self, saved: bool) -> IntegrationOverview {
        IntegrationOverview {
            enabled: self.enabled,
            app_id: self.app_id.clone(),
            config_id: self.config_id.clone(),
            version: self.version.clone(),
            n8n_url: self.n8n_url.clone(),
            app_secret_set: !self.app_secret.is_empty(),
            verify_token_set: !self.verify_token.is_empty(),
            n8n_key_set: !self.n8n_key.is_empty(),
            saved,
        }
    }
}
