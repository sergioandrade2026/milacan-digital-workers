use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    #[default]
    Individual,
    Organization,
}
impl AccountKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Individual => "individual",
            Self::Organization => "organization",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Individual => "Individual",
            Self::Organization => "Organização",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub active: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AccountType {
    pub kind: AccountKind,
    pub label: String,
    pub enabled: bool,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub trade_name: String,
    pub document: String,
    pub phone: String,
    pub responsible: String,
    pub country: String,
    pub postal_code: String,
    pub street: String,
    pub number: String,
    pub complement: String,
    pub district: String,
    pub city: String,
    pub region: String,
}
impl Profile {
    pub fn validate(mut self, kind: AccountKind) -> Result<Self, String> {
        self.name = if kind == AccountKind::Individual {
            crate::identity::domain::person_name(&self.name, 200, "Nome completo")?
        } else {
            crate::identity::domain::text(&self.name, 200, "Razão social")?
        };
        for (v, max) in [
            (&mut self.trade_name, 200),
            (&mut self.phone, 40),
            (&mut self.responsible, 120),
            (&mut self.country, 80),
            (&mut self.postal_code, 20),
            (&mut self.street, 200),
            (&mut self.number, 30),
            (&mut self.complement, 100),
            (&mut self.district, 100),
            (&mut self.city, 100),
            (&mut self.region, 80),
        ] {
            *v = v.trim().into();
            if v.chars().count() > max || v.chars().any(char::is_control) {
                return Err("Um campo do perfil ultrapassa o limite permitido.".into());
            }
        }
        if self.document.len() > 24
            || !self
                .document
                .bytes()
                .all(|c| c.is_ascii_digit() || b".-/ ".contains(&c))
        {
            return Err("Documento inválido.".into());
        }
        self.document.retain(|c| c.is_ascii_digit());
        if !valid_document(&self.document, kind) {
            return Err(match kind {
                AccountKind::Individual => "CPF inválido.",
                AccountKind::Organization => "CNPJ inválido.",
            }
            .into());
        }
        if kind == AccountKind::Individual {
            self.trade_name.clear();
            self.responsible = self.name.clone();
        } else {
            self.responsible =
                crate::identity::domain::person_name(&self.responsible, 120, "Responsável")?;
        }
        for (value, max, label) in [
            (&mut self.country, 80, "País"),
            (&mut self.city, 100, "Cidade"),
            (&mut self.region, 80, "Estado"),
        ] {
            *value = crate::identity::domain::person_name(value, max, label)?;
        }
        self.street = crate::identity::domain::text(&self.street, 200, "Rua")?;
        self.district = crate::identity::domain::text(&self.district, 100, "Bairro")?;
        if self.number.is_empty() || !self.number.bytes().all(|c| c.is_ascii_digit()) {
            return Err("Número do endereço deve conter apenas números.".into());
        }
        if !self
            .postal_code
            .bytes()
            .all(|c| c.is_ascii_digit() || c == b'-')
        {
            return Err("CEP deve conter apenas números.".into());
        }
        self.postal_code.retain(|c| c.is_ascii_digit());
        if self.postal_code.len() != 8 {
            return Err("Informe um CEP com 8 números.".into());
        }
        if !self
            .phone
            .bytes()
            .all(|c| c.is_ascii_digit() || b"+()- ".contains(&c))
        {
            return Err("Telefone deve conter apenas números e formatação telefônica.".into());
        }
        self.phone.retain(|c| c.is_ascii_digit());
        if !(10..=15).contains(&self.phone.len()) {
            return Err("Informe um telefone com DDD, entre 10 e 15 números.".into());
        }
        Ok(self)
    }
}
fn valid_document(value: &str, kind: AccountKind) -> bool {
    let digits: Vec<u32> = value.bytes().map(|c| u32::from(c - b'0')).collect();
    let expected = if kind == AccountKind::Individual {
        11
    } else {
        14
    };
    if digits.len() != expected || digits.iter().all(|v| *v == digits[0]) {
        return false;
    }
    let check = |weights: &[u32]| {
        let sum: u32 = digits.iter().zip(weights).map(|(d, w)| d * w).sum();
        let rest = sum % 11;
        if rest < 2 {
            0
        } else {
            11 - rest
        }
    };
    match kind {
        AccountKind::Individual => {
            check(&[10, 9, 8, 7, 6, 5, 4, 3, 2]) == digits[9]
                && check(&[11, 10, 9, 8, 7, 6, 5, 4, 3, 2]) == digits[10]
        }
        AccountKind::Organization => {
            check(&[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == digits[12]
                && check(&[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]) == digits[13]
        }
    }
}
