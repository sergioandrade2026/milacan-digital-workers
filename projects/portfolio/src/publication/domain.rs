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
    /// Project only published items and fields that the account explicitly exposes.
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
        if self.hide_sku {
            item.sku.clear();
        }
        Some(item)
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
        if !matches!(self.theme.as_str(), "executive" | "minimal")
            || !matches!(self.palette.as_str(), "graphite" | "ocean" | "champagne")
        {
            return Err("Tema ou paleta inválidos.".into());
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::domain::Item;

    #[test]
    fn public_projection_excludes_private_and_inactive_items() {
        let settings = Settings::default();
        let item = Item {
            price: Some(12345),
            stock: Some(7),
            sku: "PRIVATE-SKU".into(),
            ..Item::new()
        };
        let public = settings.public_item(item.clone()).unwrap();
        assert_eq!(public.price, None);
        assert_eq!(public.stock, None);
        assert!(public.sku.is_empty());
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
    fn each_public_field_requires_its_own_explicit_visibility_setting() {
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
                    stock: Some(7),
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
                if settings.hide_stock { None } else { Some(7) }
            );
            assert_eq!(public.sku, if settings.hide_sku { "" } else { "SKU1" });
        }
    }
}
