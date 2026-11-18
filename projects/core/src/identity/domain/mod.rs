use crate::{
    accounts::domain::{AccountKind, AccountSummary},
    memberships::domain::MemberRole,
};
use numamatsu_contracts::access::Permission;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub platform_admin: bool,
    #[serde(default)]
    pub must_change_password: bool,
    pub active: bool,
    pub verified: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    pub template_editor: bool,
    pub user: User,
    pub accounts: Vec<AccountSummary>,
    pub account_id: Option<String>,
    pub role: Option<MemberRole>,
    pub permissions: Vec<Permission>,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub name: String,
    pub email: String,
    pub password: String,
    pub kind: AccountKind,
    pub account_name: String,
    #[serde(default)]
    pub profile: crate::accounts::domain::Profile,
}

pub fn email(raw: &str) -> Result<String, String> {
    let value = raw.trim().to_lowercase();
    let (local, host) = value.split_once('@').ok_or("Informe um e-mail válido.")?;
    if value.len() > 254
        || local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
        || host.len() > 253
        || !host.contains('.')
        || host.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || s.starts_with('-')
                || s.ends_with('-')
                || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err("Informe um e-mail válido.".into());
    }
    Ok(value)
}
pub fn password(value: &str) -> Result<(), String> {
    if !(8..=128).contains(&value.chars().count())
        || !value.chars().any(|c| c.is_ascii_uppercase())
        || !value.chars().any(|c| c.is_ascii_digit())
        || !value.chars().any(|c| c.is_ascii_punctuation())
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("Use de 8 a 128 caracteres, com uma letra maiúscula, um número e um símbolo, sem espaços.".into());
    }
    Ok(())
}
pub fn person_name(raw: &str, max: usize, label: &str) -> Result<String, String> {
    let value = text(raw, max, label)?;
    if !value.chars().any(char::is_alphabetic)
        || !value
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '\'' | '’' | '-'))
    {
        return Err(format!(
            "{label} deve conter apenas letras, espaços, apóstrofos ou hífens."
        ));
    }
    Ok(value.split_whitespace().collect::<Vec<_>>().join(" "))
}
pub fn text(raw: &str, max: usize, label: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(format!(
            "{label} é obrigatório e deve ter até {max} caracteres."
        ));
    }
    Ok(value.into())
}
impl Registration {
    pub fn validate(mut self) -> Result<Self, String> {
        self.name = person_name(
            &self.name,
            120,
            if self.kind == AccountKind::Organization {
                "Nome do responsável"
            } else {
                "Nome completo"
            },
        )?;
        self.email = email(&self.email)?;
        if self.email == "admin@numamatsu.local" {
            return Err("Esse endereço é reservado. Informe outro e-mail.".into());
        }
        password(&self.password)?;
        if self.kind == AccountKind::Individual {
            self.account_name = self.name.clone();
        }
        self.account_name = text(&self.account_name, 200, "Nome da conta")?;
        self.profile.name = self.account_name.clone();
        self.profile.responsible = self.name.clone();
        for (value, max, label) in [
            (&mut self.profile.document, 24, "CPF/CNPJ"),
            (&mut self.profile.phone, 40, "Telefone"),
            (&mut self.profile.responsible, 120, "Responsável"),
            (&mut self.profile.country, 80, "País"),
            (&mut self.profile.postal_code, 20, "CEP"),
            (&mut self.profile.street, 200, "Rua"),
            (&mut self.profile.number, 30, "Número"),
            (&mut self.profile.district, 100, "Bairro"),
            (&mut self.profile.city, 100, "Cidade"),
            (&mut self.profile.region, 80, "Estado"),
        ] {
            *value = text(value, max, label)?;
        }
        self.profile = self.profile.validate(self.kind)?;
        if self.profile.document.is_empty() {
            return Err("Informe um CPF/CNPJ válido.".into());
        }
        Ok(self)
    }
}
