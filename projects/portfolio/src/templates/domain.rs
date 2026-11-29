use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub source: String,
    pub required: bool,
    pub default_value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageInfo {
    #[serde(default)]
    pub item_detail: bool,
    #[serde(default)]
    pub revision: String,
    pub id: String,
    pub name: String,
    pub slug: String,
    pub file_name: String,
    pub ids: Vec<String>,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignInfo {
    pub design: Design,
    pub pages: Vec<PageInfo>,
    pub uses: i64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub info: PageInfo,
    pub html: String,
    pub nodes: Vec<Node>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Text(String),
    Element {
        tag: String,
        attrs: BTreeMap<String, String>,
        children: Vec<Node>,
    },
    Catalog,
    CategoryCatalog {
        category: String,
    },
    ItemDetails,
    Navigation,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    pub template: Option<String>,
    pub values: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub title: String,
    pub nodes: Vec<Node>,
    pub pages: Vec<PageInfo>,
}

macro_rules! names {
    ($function:ident, $($name:literal),+ $(,)?) => {
        pub fn $function(value: &str) -> Option<&'static str> {
            match value { $($name => Some($name),)+ _=>None }
        }
    };
}
names!(
    tag_name,
    "a",
    "abbr",
    "address",
    "article",
    "aside",
    "b",
    "blockquote",
    "br",
    "button",
    "caption",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "i",
    "img",
    "input",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "mark",
    "nav",
    "ol",
    "option",
    "p",
    "picture",
    "pre",
    "q",
    "s",
    "section",
    "select",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "textarea",
    "th",
    "thead",
    "time",
    "tr",
    "u",
    "ul",
    "video",
    "wbr",
    "svg",
    "path",
    "circle",
    "rect",
    "line",
    "polyline",
    "polygon",
    "ellipse",
    "g",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "title"
);
names!(
    attribute_name,
    "id",
    "class",
    "style",
    "href",
    "src",
    "alt",
    "title",
    "width",
    "height",
    "loading",
    "decoding",
    "target",
    "rel",
    "type",
    "name",
    "value",
    "placeholder",
    "required",
    "disabled",
    "readonly",
    "checked",
    "selected",
    "multiple",
    "rows",
    "cols",
    "colspan",
    "rowspan",
    "scope",
    "for",
    "role",
    "aria-label",
    "aria-labelledby",
    "aria-describedby",
    "aria-hidden",
    "aria-expanded",
    "aria-current",
    "aria-controls",
    "aria-live",
    "aria-pressed",
    "tabindex",
    "open",
    "datetime",
    "min",
    "max",
    "step",
    "minlength",
    "maxlength",
    "pattern",
    "autocomplete",
    "dir",
    "lang",
    "controls",
    "muted",
    "loop",
    "playsinline",
    "poster",
    "media",
    "sizes",
    "viewBox",
    "xmlns",
    "d",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "fill-rule",
    "clip-rule",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "x",
    "y",
    "x1",
    "x2",
    "y1",
    "y2",
    "points",
    "transform",
    "opacity",
    "offset",
    "stop-color",
    "stop-opacity",
    "gradientUnits",
    "gradientTransform",
    "clip-path",
    "preserveAspectRatio"
);
pub fn void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "br" | "hr" | "img" | "input" | "col" | "source" | "link" | "wbr"
    )
}

pub fn slug(value: &str) -> Result<String, String> {
    let value = value.trim().trim_matches('/');
    if value.len() > 60
        || value.starts_with('-')
        || value.ends_with('-')
        || !value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || matches!(value, "produtos" | "servicos")
    {
        return Err(
            "Use letras minúsculas, números e hífens no slug. Deixe vazio para a página inicial."
                .into(),
        );
    }
    Ok(value.into())
}
pub fn safe_url(value: &str) -> bool {
    let value = value.trim();
    !value.bytes().any(|b| b < 32 || b == 127)
        && !value.contains('\\')
        && (value.is_empty()
            || value.starts_with('#')
            || (value.starts_with('/') && !value.starts_with("//"))
            || value.starts_with("https://")
            || value.starts_with("mailto:")
            || value.starts_with("tel:"))
}
impl Design {
    pub fn validate(mut self) -> Result<Self, String> {
        use crate::catalog::domain::text;
        self.name = text(&self.name, 100, "Nome do template", true)?;
        self.description = text(&self.description, 1000, "Descrição", false)?;
        let mut seen = std::collections::BTreeSet::new();
        for field in &mut self.fields {
            field.id = field.id.trim().into();
            if field.id.is_empty()
                || field.id.len() > 128
                || !field
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
                || !seen.insert(field.id.clone())
            {
                return Err(
                    "Cada campo precisa de um ID único, sem espaços, igual ao ID usado no HTML."
                        .into(),
                );
            }
            field.label = text(&field.label, 150, "Nome do campo", true)?;
            if !matches!(field.kind.as_str(), "text" | "multiline" | "image" | "link")
                || !matches!(
                    field.source.as_str(),
                    "custom"
                        | "title"
                        | "about"
                        | "contact"
                        | "whatsapp"
                        | "catalog"
                        | "category_catalog"
                        | "navigation"
                        | "item"
                )
            {
                return Err("Tipo de campo ou origem inválidos.".into());
            }
            field.default_value = text(&field.default_value, 12000, "Valor inicial", false)?;
            if field.source == "category_catalog" {
                field.kind = "text".into();
                if !field.default_value.is_empty() {
                    crate::catalog::domain::valid_id(&field.default_value)?;
                }
            }
            if field.source != "category_catalog"
                && matches!(field.kind.as_str(), "image" | "link")
                && !safe_url(&field.default_value)
            {
                return Err(
                    "Use um endereço HTTPS ou um caminho interno nas imagens e links.".into(),
                );
            }
        }
        Ok(self)
    }
}

pub fn populate(
    nodes: &mut [Node],
    design: &Design,
    values: &BTreeMap<String, String>,
    settings: &crate::publication::domain::Settings,
    pages: &[PageInfo],
) {
    fn link(value: &str, base: &str, pages: &[PageInfo]) -> String {
        let value = value.trim();
        if safe_url(value)
            && (value.contains(':') || value.starts_with('#') || value.starts_with("/p/"))
        {
            return value.into();
        }
        let (path, anchor) = value.split_once('#').unwrap_or((value, ""));
        let path = path.trim_start_matches("./").trim_matches('/');
        if let Some(page) = pages.iter().find(|p| {
            p.file_name == path
                || p.slug == path
                || p.slug
                    == path
                        .strip_suffix(".html")
                        .or_else(|| path.strip_suffix(".htm"))
                        .unwrap_or(path)
                || (p.slug.is_empty() && matches!(path, "" | "index.html"))
        }) {
            let target = if page.slug.is_empty() {
                base.to_owned()
            } else {
                format!("{base}/{}", page.slug)
            };
            return if anchor.is_empty() {
                target
            } else {
                format!("{target}#{anchor}")
            };
        }
        "#".into()
    }
    let fields: BTreeMap<_, _> = design.fields.iter().map(|f| (f.id.as_str(), f)).collect();
    fn walk(
        nodes: &mut [Node],
        fields: &BTreeMap<&str, &Field>,
        values: &BTreeMap<String, String>,
        settings: &crate::publication::domain::Settings,
        pages: &[PageInfo],
    ) {
        for node in nodes {
            if let Node::Element {
                tag,
                attrs,
                children,
            } = node
            {
                if let Some(field) = attrs.get("id").and_then(|id| fields.get(id.as_str())) {
                    let whatsapp_link = settings.whatsapp_contact_link().unwrap_or_default();
                    let value = match field.source.as_str() {
                        "title" => &settings.logo,
                        "about" => &settings.about,
                        "contact" => &settings.contact,
                        "whatsapp" if field.kind == "link" => &whatsapp_link,
                        "whatsapp" => &settings.whatsapp,
                        _ => values.get(&field.id).unwrap_or(&field.default_value),
                    };
                    match field.source.as_str() {
                        "catalog" => *children = vec![Node::Catalog],
                        "category_catalog" => {
                            let category = values
                                .get(&field.id)
                                .filter(|value| crate::catalog::domain::valid_id(value).is_ok())
                                .unwrap_or(&field.default_value);
                            *children = vec![Node::CategoryCatalog {
                                category: category.clone(),
                            }];
                        }
                        "item" => *children = vec![Node::ItemDetails],
                        "navigation" => *children = vec![Node::Navigation],
                        _ => match field.kind.as_str() {
                            "image" if tag == "img" && safe_url(value) => {
                                if value.is_empty() {
                                    attrs.remove("src");
                                } else {
                                    attrs.insert("src".into(), value.clone());
                                }
                            }
                            "link" if tag == "a" && safe_url(value) => {
                                if value.is_empty() {
                                    attrs.remove("href");
                                } else {
                                    attrs.insert("href".into(), value.clone());
                                }
                            }
                            "text" | "multiline" if tag == "input" || tag == "textarea" => {
                                attrs.insert("value".into(), value.clone());
                            }
                            "text" | "multiline" => *children = vec![Node::Text(value.clone())],
                            _ => {}
                        },
                    }
                }
                if tag == "a" {
                    if let Some(href) = attrs.get_mut("href") {
                        *href = link(href, &format!("/p/{}", settings.slug), pages);
                    }
                }
                walk(children, fields, values, settings, pages);
            }
        }
    }
    walk(nodes, &fields, values, settings, pages);
}
