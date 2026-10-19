use serde::{Deserialize, Serialize};
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub id: String,
    pub preview: String,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category_id: String,
    pub subcategory_id: Option<String>,
    pub kind: String,
    pub sku: String,
    pub colors: String,
    pub variants: String,
    pub price: Option<i64>,
    pub stock: Option<i64>,
    pub active: bool,
    pub published: bool,
    pub images: Vec<String>,
}
impl Item {
    pub fn new() -> Self {
        Self {
            kind: "product".into(),
            active: true,
            published: true,
            ..Self::default()
        }
    }
    pub fn display_id(&self) -> &str {
        if self.sku.trim().is_empty() {
            &self.id
        } else {
            &self.sku
        }
    }
    pub fn with_display_id(mut self) -> Self {
        if self.sku.trim().is_empty() {
            self.sku = self.id.clone();
        }
        self
    }
    pub fn validate(mut self) -> Result<Self, String> {
        self.name = text(&self.name, 200, "Nome", true)?;
        self.description = text(&self.description, 12000, "Descrição", true)?;
        valid_id(&self.category_id)?;
        if let Some(id) = &self.subcategory_id {
            valid_id(id)?;
        }
        if !self.id.is_empty() {
            valid_id(&self.id)?;
        }
        if !matches!(self.kind.as_str(), "product" | "service") {
            return Err("Tipo inválido.".into());
        }
        self.sku = text(&self.sku, 100, "ID", true)?;
        self.colors = text(&self.colors, 500, "Cores", false)?;
        self.variants = text(&self.variants, 4000, "Tipos e atributos", false)?;
        if self.price.is_some_and(|v| v < 0) || self.stock.is_some_and(|v| v < 0) {
            return Err("Preço e estoque não podem ser negativos.".into());
        }
        if self.kind == "service" {
            self.stock = None;
        }
        for id in &self.images {
            valid_id(id)?;
        }
        let mut seen = std::collections::HashSet::new();
        self.images.retain(|id| seen.insert(id.clone()));
        Ok(self)
    }
}
pub fn text(raw: &str, max: usize, label: &str, required: bool) -> Result<String, String> {
    let s = raw.trim();
    if (required && s.is_empty())
        || s.chars().count() > max
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(format!(
            "{label}: conteúdo inválido ou maior que {max} caracteres."
        ));
    }
    Ok(s.into())
}
pub fn valid_id(id: &str) -> Result<(), String> {
    if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err("Identificador inválido.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_and_services_require_id_but_not_images() {
        for kind in ["product", "service"] {
            let item = Item {
                name: "Item sem foto".into(),
                sku: "ITEM-001".into(),
                kind: kind.into(),
                description: "Descrição do item".into(),
                category_id: "a".repeat(32),
                ..Item::new()
            };
            assert!(item.clone().validate().unwrap().images.is_empty());
            assert!(Item {
                sku: String::new(),
                ..item.clone()
            }
            .validate()
            .is_err());
            assert!(Item {
                name: String::new(),
                ..item.clone()
            }
            .validate()
            .is_err());
            assert!(Item {
                description: String::new(),
                ..item.clone()
            }
            .validate()
            .is_err());
            assert!(Item {
                category_id: String::new(),
                ..item.clone()
            }
            .validate()
            .is_err());
            assert!(Item {
                kind: String::new(),
                ..item.clone()
            }
            .validate()
            .is_err());
            assert!(Item {
                images: vec!["inválida".into()],
                ..item
            }
            .validate()
            .is_err());
        }
    }
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;
    #[test]
    fn existing_items_keep_codes_and_empty_legacy_codes_use_the_item_identifier() {
        let item = Item {
            id: "a".repeat(32),
            ..Item::new()
        };
        assert_eq!(item.display_id(), item.id);
        assert_eq!(item.clone().with_display_id().sku, item.id);
        assert_eq!(
            Item {
                sku: "CODE-1".into(),
                ..item
            }
            .with_display_id()
            .display_id(),
            "CODE-1"
        );
    }
}
