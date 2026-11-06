use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub finance_enabled: bool,
    pub slug: String,
    pub logo: String,
    pub about: String,
    pub contact: String,
    #[serde(default)]
    pub whatsapp: String,
    pub theme: String,
    pub palette: String,
    pub hide_price: bool,
    pub hide_stock: bool,
    // Retained for compatibility with saved settings; item IDs are always public.
    pub hide_sku: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            finance_enabled: false,
            slug: String::new(),
            logo: String::new(),
            about: String::new(),
            contact: String::new(),
            whatsapp: String::new(),
            theme: "executive".into(),
            palette: "graphite".into(),
            hide_price: true,
            hide_stock: true,
            hide_sku: true,
        }
    }
}
impl Settings {
    pub fn whatsapp_link(&self, item_name: &str, item_id: &str) -> Option<String> {
        self.whatsapp_message(&format!(
            "Olá! Gostaria de tirar dúvidas sobre {item_name} (ID: {item_id})"
        ))
    }
    pub fn whatsapp_product_link(
        &self,
        item_name: &str,
        item_id: &str,
        _uuid: &str,
    ) -> Option<String> {
        self.whatsapp_message(&format!(
            "Olá! Gostaria de tirar dúvidas sobre {item_name} (ID: {item_id})"
        ))
    }
    pub fn whatsapp_company_link(&self, _company: &str) -> Option<String> {
        self.whatsapp_message("Olá! Gostaria de obter mais informações.")
    }
    pub fn whatsapp_contact_link(&self) -> Option<String> {
        self.whatsapp_message("Olá! Gostaria de obter mais informações.")
    }
    fn whatsapp_message(&self, message: &str) -> Option<String> {
        if self.whatsapp.is_empty() {
            return None;
        }
        let encoded: String = message
            .bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect();
        Some(format!("https://wa.me/{}?text={encoded}", self.whatsapp))
    }

    /// Publish identity fields and only the commercial fields the account exposes.
    pub fn public_item(
        &self,
        mut item: crate::catalog::domain::Item,
    ) -> Option<crate::catalog::domain::Item> {
        if !item.active || !item.published {
            return None;
        }
        if self.hide_price {
            item.price = None;
        }
        if self.hide_stock {
            item.stock = None;
        }
        item = item.with_display_id();
        Some(item)
    }

    pub fn validate_appearance(theme: &str, palette: &str) -> Result<(), String> {
        if !matches!(theme, "executive" | "minimal")
            || !matches!(palette, "graphite" | "ocean" | "champagne")
        {
            return Err("Tema ou paleta inválidos.".into());
        }
        Ok(())
    }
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
        if self.whatsapp.len() > 40
            || self
                .whatsapp
                .chars()
                .any(|c| !c.is_ascii_digit() && !"+()- ".contains(c))
        {
            return Err("Informe um WhatsApp válido com código do país e DDD.".into());
        }
        self.whatsapp = self.whatsapp.chars().filter(char::is_ascii_digit).collect();
        if !self.whatsapp.is_empty()
            && (!(8..=15).contains(&self.whatsapp.len()) || self.whatsapp.starts_with('0'))
        {
            return Err(
                "Informe um WhatsApp válido com código do país e DDD. Exemplo: 5511999999999."
                    .into(),
            );
        }
        Self::validate_appearance(&self.theme, &self.palette)?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::domain::Item;

    #[test]
    fn whatsapp_normalizes_phone_and_encodes_item_message() {
        let settings = Settings {
            slug: "loja".into(),
            logo: "Loja".into(),
            whatsapp: "+55 (11) 99999-9999".into(),
            ..Settings::default()
        }
        .validate()
        .unwrap();
        assert_eq!(settings.whatsapp, "5511999999999");
        assert_eq!(settings.whatsapp_link("Mesa & café #1", "MESA-01"), Some("https://wa.me/5511999999999?text=Ol%C3%A1%21%20Gostaria%20de%20tirar%20d%C3%BAvidas%20sobre%20Mesa%20%26%20caf%C3%A9%20%231%20%28ID%3A%20MESA-01%29".into()));
        assert!(Settings::default()
            .whatsapp_link("Serviço", "SERV-01")
            .is_none());
        let generic = settings.whatsapp_contact_link().unwrap();
        assert!(generic.starts_with("https://wa.me/5511999999999?text="));
        assert!(!generic.contains("MESA-01"));
        assert!(generic.contains("informa%C3%A7%C3%B5es"));
        for phone in [
            "123",
            "05511999999999",
            "5511999999999&text=outro",
            "1234567890123456",
        ] {
            assert!(Settings {
                whatsapp: phone.into(),
                ..settings.clone()
            }
            .validate()
            .is_err());
        }
        let mut old = serde_json::to_value(&settings).unwrap();
        old.as_object_mut().unwrap().remove("whatsapp");
        assert_eq!(
            serde_json::from_value::<Settings>(old).unwrap().whatsapp,
            ""
        );
    }

    #[test]
    fn public_projection_excludes_private_and_inactive_items() {
        let settings = Settings::default();
        let item = Item {
            price: Some(12345),
            stock: Some(7.into()),
            sku: "PRIVATE-SKU".into(),
            ..Item::new()
        };
        let public = settings.public_item(item.clone()).unwrap();
        assert_eq!(public.price, None);
        assert_eq!(public.stock, None);
        assert_eq!(public.sku, public.id);
        assert!(settings
            .public_item(Item {
                active: false,
                ..item.clone()
            })
            .is_none());
        assert!(settings
            .public_item(Item {
                published: false,
                ..item
            })
            .is_none());
    }

    #[test]
    fn item_id_is_public_while_price_and_stock_require_explicit_visibility() {
        for mask in 0..8 {
            let settings = Settings {
                hide_price: mask & 1 == 0,
                hide_stock: mask & 2 == 0,
                hide_sku: mask & 4 == 0,
                ..Settings::default()
            };
            let public = settings
                .public_item(Item {
                    price: Some(12345),
                    stock: Some(7.into()),
                    sku: "SKU1".into(),
                    ..Item::new()
                })
                .unwrap();
            assert_eq!(
                public.price,
                if settings.hide_price {
                    None
                } else {
                    Some(12345)
                }
            );
            assert_eq!(
                public.stock,
                if settings.hide_stock {
                    None
                } else {
                    Some(7.into())
                }
            );
            assert_eq!(public.sku, public.id);
        }
    }
}
