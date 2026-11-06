use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    #[default]
    Sandbox,
    Production,
}
impl Environment {
    pub fn base(self) -> &'static str {
        match self {
            Self::Sandbox => "https://cdpj-sandbox.partners.uatinter.co",
            Self::Production => "https://cdpj.partners.bancointer.com.br",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Sandbox => "sandbox",
            Self::Production => "production",
        }
    }
}
/// Intentionally does not implement Debug. Blank secret fields preserve saved values.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Configuration {
    pub environment: Environment,
    pub client_id: String,
    pub client_secret: String,
    pub certificate_pem: String,
    pub private_key_pem: String,
    pub pix_key: String,
    pub bank_account: String,
}
impl Configuration {
    pub fn validate(&self) -> Result<(), String> {
        if self.client_id.trim() != self.client_id
            || self.client_id.is_empty()
            || self.client_id.len() > 256
            || !self.client_id.bytes().all(|c| c.is_ascii_graphic())
            || self.client_secret.is_empty()
            || self.client_secret.len() > 4096
            || !self.client_secret.bytes().all(|c| c.is_ascii_graphic())
        {
            return Err("Preencha o Client ID e o Client Secret do Inter.".into());
        }
        if self.pix_key.is_empty()
            || self.pix_key.len() > 77
            || self.pix_key.chars().any(char::is_whitespace)
            || self.pix_key.chars().any(char::is_control)
        {
            return Err("Informe uma chave Pix válida da conta recebedora.".into());
        }
        if self.bank_account.len() > 20 || !self.bank_account.bytes().all(|b| b.is_ascii_digit()) {
            return Err("A conta corrente deve conter somente números.".into());
        }
        if self.certificate_pem.len() > 65536
            || self.private_key_pem.len() > 65536
            || !self.certificate_pem.contains("-----BEGIN CERTIFICATE-----")
            || self.private_key_pem.contains("ENCRYPTED")
            || !self.private_key_pem.contains("PRIVATE KEY-----")
        {
            return Err(
                "Informe o certificado e a chave privada PEM sem senha fornecidos pelo Inter."
                    .into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConnectionStatus {
    pub configured: bool,
    pub environment: Environment,
    pub client_id: String,
    pub pix_key_masked: String,
    pub bank_account_masked: String,
    pub updated: i64,
    pub public_checkout_simulated: bool,
    pub production_charges_enabled: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Charge {
    pub id: String,
    pub item_id: String,
    pub txid: String,
    pub environment: Environment,
    pub amount_cents: i64,
    pub state: String,
    pub bank_status: String,
    pub pix_copy_paste: String,
    pub qr_data_uri: String,
    pub received_cents: i64,
    pub paid: bool,
    pub expires_at: i64,
    pub updated: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateInput {
    pub request_id: String,
    pub item_id: String,
    pub payer_name: String,
    pub cpf: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Configuration,
    Unauthorized,
    RateLimited,
    Unavailable,
    Rejected,
    NotFound,
    InvalidResponse,
    Busy,
    Conflict,
    ProductionDisabled,
    Storage,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Configuration => "Revise as credenciais e o certificado da integração Inter.",
            Self::Unauthorized => {
                "O Inter não autorizou a integração. Confira as credenciais e permissões."
            }
            Self::RateLimited => {
                "Limite de consultas do Inter atingido. Tente novamente mais tarde."
            }
            Self::Unavailable => {
                "O Inter não confirmou a operação. Consulte a cobrança antes de tentar novamente."
            }
            Self::Rejected => "O Inter recusou a solicitação.",
            Self::NotFound => "Cobrança não encontrada.",
            Self::InvalidResponse => "A resposta do Inter não pôde ser validada.",
            Self::Busy => "Esta cobrança já está sendo processada.",
            Self::Conflict => {
                "O identificador pertence a outra solicitação ou a conexão bancária foi alterada."
            }
            Self::ProductionDisabled => {
                "A criação de cobranças reais do Inter ainda está desativada."
            }
            Self::Storage => "Não foi possível salvar a operação do Inter.",
        })
    }
}
impl std::error::Error for Error {}
