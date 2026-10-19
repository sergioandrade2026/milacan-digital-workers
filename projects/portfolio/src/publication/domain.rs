use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub slug: String,
    pub logo: String,
    pub about: String,
    pub contact: String,
    pub theme: String,
    pub palette: String,
    pub hide_price: bool,
    pub hide_stock: bool,
    pub hide_sku: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            slug: String::new(),
            logo: String::new(),
            about: String::new(),
            contact: String::new(),
            theme: "executive".into(),
            palette: "graphite".into(),
            hide_price: true,
            hide_stock: true,
            hide_sku: true,
        }
    }
}
impl Settings {
    pub fn validate(mut self) -> Result<Self, String> {
        use crate::catalog::domain::text;
        if self.slug.len() < 3
            || self.slug.len() > 60
            || !self
                .slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || self.slug.starts_with('-')
            || self.slug.ends_with('-')
        {
            return Err("Use um endereço com 3 a 60 letras minúsculas, números e hífens.".into());
        }
        self.logo = text(&self.logo, 100, "Marca", true)?;
        self.about = text(&self.about, 6000, "Sobre", false)?;
        self.contact = text(&self.contact, 2000, "Contato", false)?;
        if !matches!(self.theme.as_str(), "executive" | "minimal")
            || !matches!(self.palette.as_str(), "graphite" | "ocean" | "champagne")
        {
            return Err("Tema ou paleta inválidos.".into());
        }
        Ok(self)
    }
}
