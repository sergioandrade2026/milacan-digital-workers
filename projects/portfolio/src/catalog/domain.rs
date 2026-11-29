use serde::{Deserialize, Serialize};
pub const MAX_ITEM_IMAGES: usize = 12;
pub const CATALOG_PAGE_SIZE: u32 = 12;
pub const PUBLIC_CATALOG_PAGE_SIZE: u32 = 24;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PageQuery {
    pub cursor: Option<String>,
    pub category: Option<String>,
    pub search: String,
    pub id: String,
    pub limit: u32,
    pub offset: u32,
}
impl Default for PageQuery {
    fn default() -> Self {
        Self {
            cursor: None,
            category: None,
            search: String::new(),
            id: String::new(),
            limit: CATALOG_PAGE_SIZE,
            offset: 0,
        }
    }
}
impl PageQuery {
    pub fn validate(&self) -> Result<(i64, String), String> {
        if self.offset > 100_000
            || (self.offset > 0 && self.cursor.is_some())
            || self.limit == 0
            || self.limit > 100
            || self.search.len() > 200
            || self.id.len() > 100
        {
            return Err("Consulta de catálogo inválida.".into());
        }
        if let Some(category) = &self.category {
            valid_id(category)?;
        }
        match &self.cursor {
            None => Ok((i64::MAX, "~".into())),
            Some(cursor) => {
                if cursor.len() > 64 {
                    return Err("Cursor inválido.".into());
                }
                let (sequence, id) = cursor.split_once(':').ok_or("Cursor inválido.")?;
                let sequence = sequence.parse::<i64>().map_err(|_| "Cursor inválido.")?;
                if sequence < 0 {
                    return Err("Cursor inválido.".into());
                }
                valid_id(id)?;
                Ok((sequence, id.into()))
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemPage {
    pub items: Vec<Item>,
    pub next_cursor: Option<String>,
}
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    /// Read-only publication value populated exclusively from WMS. Never saved by the catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<serde_json::Number>,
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
        &self.id
    }
    pub fn with_display_id(mut self) -> Self {
        self.sku = self.id.clone();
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
        self.sku = self.id.clone();
        self.colors = text(&self.colors, 500, "Cores", false)?;
        self.variants = text(&self.variants, 4000, "Tipos e atributos", false)?;
        if self.price.is_some_and(|v| v < 0) {
            return Err("Preço não pode ser negativo.".into());
        }
        if self.kind == "service" {
            self.stock = None;
        }
        for id in &self.images {
            valid_id(id)?;
        }
        let mut seen = std::collections::HashSet::new();
        self.images.retain(|id| seen.insert(id.clone()));
        if self.images.len() > MAX_ITEM_IMAGES {
            return Err(format!("Use até {MAX_ITEM_IMAGES} imagens por item."));
        }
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
    fn products_and_services_get_their_id_on_the_server_and_do_not_require_images() {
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
            .is_ok());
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
    fn display_always_uses_the_server_identifier_even_with_legacy_or_forged_codes() {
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
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    }
}
