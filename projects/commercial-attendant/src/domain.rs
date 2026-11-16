use numamatsu_portfolio::{
    catalog::domain::Item, publication::domain::Settings as PortfolioSettings,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub name: String,
    pub whatsapp: String,
    pub all_categories: bool,
    pub categories: Vec<String>,
    pub description: bool,
    pub images: bool,
    pub characteristics: bool,
    pub price: bool,
    pub stock: bool,
    pub excluded_items: std::collections::BTreeSet<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            name: "Atendente Comercial".into(),
            whatsapp: String::new(),
            all_categories: true,
            categories: vec![],
            description: true,
            images: true,
            characteristics: true,
            price: false,
            stock: false,
            excluded_items: Default::default(),
        }
    }
}
impl Settings {
    pub fn validate(mut self) -> Result<Self, String> {
        use numamatsu_portfolio::catalog::domain::{text, valid_id};
        self.name = text(&self.name, 80, "Nome do atendente", true)?;
        if self.whatsapp.len() > 40
            || self
                .whatsapp
                .chars()
                .any(|c| !c.is_ascii_digit() && !"+()- ".contains(c))
        {
            return Err("Informe um WhatsApp com código do país e DDD.".into());
        }
        self.whatsapp = self.whatsapp.chars().filter(char::is_ascii_digit).collect();
        if !self.whatsapp.is_empty()
            && (!(8..=15).contains(&self.whatsapp.len()) || self.whatsapp.starts_with('0'))
        {
            return Err("WhatsApp inválido.".into());
        }
        if self.enabled && self.whatsapp.is_empty() {
            return Err(
                "Cadastre o WhatsApp de contato nas configurações do Portfólio antes de iniciar."
                    .into(),
            );
        }
        if self.categories.len() > 200 {
            return Err("Selecione até 200 categorias.".into());
        }
        for id in &self.categories {
            valid_id(id)?;
        }
        if self.excluded_items.len() > 100_000 {
            return Err("Muitos itens selecionados.".into());
        }
        for id in &self.excluded_items {
            valid_id(id)?;
        }
        self.categories.sort();
        self.categories.dedup();
        Ok(self)
    }
    pub fn allows(&self, item: &Item) -> bool {
        item.active
            && item.published
            && !self.excluded_items.contains(&item.id)
            && (self.all_categories || self.categories.contains(&item.category_id))
    }
    pub fn project(&self, portfolio: &PortfolioSettings, item: &Item) -> Option<CatalogItem> {
        if !self.allows(item) {
            return None;
        }
        Some(CatalogItem {
            uuid: item.id.clone(),
            id: item.display_id().into(),
            name: item.name.clone(),
            kind: item.kind.clone(),
            category_id: item.category_id.clone(),
            description: self.description.then(|| item.description.clone()),
            images: self.images.then(|| {
                item.images
                    .iter()
                    .map(|image| ImageRef {
                        item: item.id.clone(),
                        image: image.clone(),
                    })
                    .collect()
            }),
            colors: self.characteristics.then(|| item.colors.clone()),
            attributes: self.characteristics.then(|| item.variants.clone()),
            price_cents: (self.price && !portfolio.hide_price)
                .then_some(item.price)
                .flatten(),
            stock: (self.stock && !portfolio.hide_stock)
                .then_some(item.stock.clone())
                .flatten(),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageRef {
    pub item: String,
    pub image: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CatalogItem {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    pub category_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<ImageRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attributes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<serde_json::Number>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Query {
    pub id: String,
    pub search: String,
    pub offset: u32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Catalog {
    pub items: Vec<CatalogItem>,
    pub next_offset: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Question {
    pub text: String,
    pub id: String,
    pub topic: Topic,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    #[default]
    Auto,
    Details,
    Price,
    Stock,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub status: String,
    pub message: String,
    pub items: Vec<CatalogItem>,
}

pub fn catalog(
    settings: &Settings,
    portfolio: &PortfolioSettings,
    items: &[Item],
    q: &Query,
) -> Result<Catalog, String> {
    if q.id.len() > 100 || q.search.len() > 200 || q.offset > 100_000 {
        return Err("Consulta inválida.".into());
    }
    let search = q.search.trim().to_lowercase();
    let mut permitted: Vec<_> = items
        .iter()
        .filter_map(|i| settings.project(portfolio, i))
        .collect();
    // Exact code wins over all fuzzy/name matching. Never search blocked descriptions.
    if !q.id.trim().is_empty() {
        permitted.retain(|i| i.id == q.id.trim());
    } else if !search.is_empty() {
        if permitted.iter().any(|i| i.id.to_lowercase() == search) {
            permitted.retain(|i| i.id.to_lowercase() == search);
        } else {
            permitted.retain(|i| i.name.to_lowercase().contains(&search));
        }
    }
    let offset = q.offset as usize;
    let more = permitted.len() > offset + 20;
    Ok(Catalog {
        items: permitted.into_iter().skip(offset).take(20).collect(),
        next_offset: more.then_some(q.offset + 20),
    })
}
fn folded(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}
pub fn answer(
    settings: &Settings,
    portfolio: &PortfolioSettings,
    items: &[Item],
    question: &Question,
) -> Result<Answer, String> {
    if question.text.len() > 2000 || question.id.len() > 100 {
        return Err("Mensagem muito longa.".into());
    }
    let text = folded(&question.text);
    let price = question.topic == Topic::Price
        || ["preco", "valor", "custa", "custo", "price"]
            .iter()
            .any(|w| text.contains(w));
    let stock = question.topic == Topic::Stock
        || ["estoque", "disponiv", "quantidade", "stock"]
            .iter()
            .any(|w| text.contains(w));
    // Refusals include no item data and never suggest contacting a third party.
    if (price && (!settings.price || portfolio.hide_price))
        || (stock && (!settings.stock || portfolio.hide_stock))
    {
        return Ok(Answer {
            status: "blocked".into(),
            message: "Essa informação não está disponível neste atendimento.".into(),
            items: vec![],
        });
    }
    let mut id = question.id.trim().to_owned();
    if id.is_empty() {
        if let Some((_, rest)) = question.text.rsplit_once("(ID: ") {
            id = rest.trim_end_matches(')').trim().into();
        } else if let Some(found) = items
            .iter()
            .filter(|i| settings.allows(i))
            .find(|i| !i.display_id().is_empty() && folded(i.display_id()) == text.trim())
        {
            id = found.display_id().into();
        }
    }
    let mut query = Query {
        id,
        search: question.text.clone(),
        ..Query::default()
    };
    if query.search.len() > 200 {
        query.search.clear();
    }
    if query.id.is_empty() {
        let matches: Vec<_> = items
            .iter()
            .filter(|i| settings.allows(i) && !i.name.is_empty() && text.contains(&folded(&i.name)))
            .collect();
        if matches.len() == 1 {
            query.id = matches[0].display_id().into();
        }
    }
    let result = catalog(settings, portfolio, items, &query)?;
    let (status, message) = match result.items.as_slice() {
        [] => ("not_found", "Não encontrei um item autorizado com essa identificação. Informe o nome ou o ID do produto ou serviço.".into()),
        [item] => {
            let mut message = format!("{} (ID: {})", item.name, item.id);
            if price {
                message.push_str(&item.price_cents.map(|p| format!("\nPreço: R$ {},{:02}",p/100,p%100)).unwrap_or_else(|| "\nPreço não informado.".into()));
            }
            if stock {
                message.push_str(&item.stock.as_ref().map(|s|format!("\nEstoque: {s}")).unwrap_or_else(||"\nEstoque não informado.".into()));
            }
            if !price && !stock {
                if let Some(description) = &item.description {
                    if !description.is_empty() { message.push_str(&format!("\n{description}")); }
                }
                if let Some(attributes) = &item.attributes {
                    if !attributes.is_empty() { message.push_str(&format!("\n{attributes}")); }
                }
            }
            ("answered",message)
        },
        many => ("choose_item",format!("Encontrei mais de um item. Informe o ID desejado:\n{}",many.iter().map(|i|format!("{} — ID: {}",i.name,i.id)).collect::<Vec<_>>().join("\n"))),
    };
    Ok(Answer {
        status: status.into(),
        message,
        items: result.items,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub operation: String,
    pub outcome: String,
    pub created: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub settings: Settings,
    pub key_expires: Option<i64>,
    pub observed_at: i64,
    pub events: Vec<Event>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub name: String,
    pub whatsapp: String,
    pub price: bool,
    pub stock: bool,
    pub instructions: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Context {
    #[serde(default)]
    pub revision: String,
    #[serde(default)]
    pub company_id: String,
    pub version: u32,
    pub business: String,
    pub instructions: String,
    pub categories: Vec<Category>,
    pub items: Vec<CatalogItem>,
}
pub fn build_context(
    settings: &Settings,
    portfolio: &PortfolioSettings,
    items: &[Item],
    categories: &[numamatsu_portfolio::catalog::domain::Category],
) -> Context {
    let items: Vec<_> = items
        .iter()
        .filter_map(|item| settings.project(portfolio, item))
        .collect();
    let category_ids: std::collections::HashSet<_> =
        items.iter().map(|item| item.category_id.as_str()).collect();
    let categories = categories
        .iter()
        .filter(|category| category_ids.contains(category.id.as_str()))
        .map(|category| Category {
            id: category.id.clone(),
            name: category.name.clone(),
        })
        .collect();
    Context { revision:String::new(), company_id: String::new(), version: 1, business: portfolio.logo.clone(), instructions: "Você é o atendente comercial da Milacan, única empresa desta instalação. Use apenas este catálogo autorizado. Informações ausentes estão bloqueadas ou não foram informadas: não invente, não infira estoque ou preços e não encaminhe para terceiros. Consulte novamente antes de responder; não reutilize um contexto antigo.".into(), categories, items }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedItem {
    pub uuid: String,
    pub id: String,
    pub name: String,
    pub kind: String,
}
