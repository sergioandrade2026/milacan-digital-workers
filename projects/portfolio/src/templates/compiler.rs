use super::domain::{attribute_name, safe_url, tag_name, Node};
use scraper::{Html, Selector};
use std::collections::{BTreeMap, BTreeSet};

pub struct Compiled {
    pub nodes: Vec<Node>,
    pub ids: Vec<String>,
    pub warnings: Vec<String>,
}
fn safe_css(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !value.contains('\\')
        && !value.contains("/*")
        && !["@import", "url(", "expression(", "-moz-binding", "</style"]
            .iter()
            .any(|s| lower.contains(s))
}
pub fn compile(html: &str) -> Result<Compiled, String> {
    if html.is_empty() || html.len() > 1024 * 1024 {
        return Err("Envie uma página HTML de até 1 MB.".into());
    }
    let parsed = Html::parse_document(html);
    for (count, node) in parsed.root_element().descendants().enumerate() {
        if count > 40000 || node.ancestors().take(69).count() > 68 {
            return Err("Simplifique o HTML: a página tem elementos ou níveis demais.".into());
        }
    }
    let mut ids = BTreeSet::new();
    let mut warnings = BTreeSet::new();
    if parsed
        .select(&Selector::parse("script,iframe,object,embed,base").unwrap())
        .next()
        .is_some()
    {
        warnings.insert("Scripts e elementos executáveis foram ignorados na importação.".into());
    }
    let mut count = 0usize;
    fn visit(
        element: scraper::ElementRef<'_>,
        depth: usize,
        count: &mut usize,
        ids: &mut BTreeSet<String>,
        warnings: &mut BTreeSet<String>,
    ) -> Result<Option<Node>, String> {
        *count += 1;
        if depth > 64 || *count > 20000 {
            return Err("Simplifique o HTML: a página tem elementos ou níveis demais.".into());
        }
        let name = element.value().name();
        if tag_name(name).is_none() {
            warnings.insert(format!(
                "Elemento <{name}> ignorado. Scripts e conteúdo executável não são importados."
            ));
            return Ok(None);
        }
        let mut attrs = BTreeMap::new();
        for (key, value) in element.value().attrs() {
            if attribute_name(key).is_none() {
                warnings.insert(format!("Atributo {key} ignorado."));
                continue;
            }
            if key == "style" && !safe_css(value) {
                warnings.insert("CSS externo ou executável ignorado.".into());
                continue;
            }
            if matches!(key, "href" | "src" | "poster") && !safe_url(value) {
                // Relative HTML navigation is rewritten after binding to a tenant.
                if key != "href"
                    || value.contains(':')
                    || value.starts_with("//")
                    || value.contains('\\')
                    || value.bytes().any(|b| b < 32)
                {
                    warnings.insert(format!("Endereço inseguro em {key} ignorado."));
                    continue;
                }
            }
            if key == "id" && !ids.insert(value.to_owned()) {
                return Err(format!(
                    "O ID {value} aparece mais de uma vez nesta página. Use IDs únicos."
                ));
            }
            attrs.insert(key.into(), value.into());
        }
        if name == "a" && attrs.get("target").is_some_and(|v| v == "_blank") {
            attrs.insert("rel".into(), "noopener noreferrer".into());
        }
        if name == "link" && attrs.get("rel").is_none_or(|r| r != "stylesheet") {
            return Ok(None);
        }
        if name == "style" && !safe_css(&element.text().collect::<String>()) {
            warnings.insert("Bloco de CSS externo ou executável ignorado.".into());
            return Ok(None);
        }
        let mut children = Vec::new();
        for child in element.children() {
            if let Some(text) = child.value().as_text() {
                children.push(Node::Text(text.text.to_string()));
            } else if let Some(child) = scraper::ElementRef::wrap(child) {
                if let Some(node) = visit(child, depth + 1, count, ids, warnings)? {
                    children.push(node);
                }
            }
        }
        Ok(Some(Node::Element {
            tag: name.into(),
            attrs,
            children,
        }))
    }
    let mut nodes = Vec::new();
    for element in parsed.select(&Selector::parse("head > style, head > link").unwrap()) {
        if let Some(node) = visit(element, 0, &mut count, &mut ids, &mut warnings)? {
            nodes.push(node);
        }
    }
    let body = parsed
        .select(&Selector::parse("body").unwrap())
        .next()
        .ok_or("HTML sem conteúdo.")?;
    // Render the body as a div so uploaded pages do not nest HTML documents.
    let mut body_html = String::from("<div");
    for (key, value) in body.value().attrs() {
        if attribute_name(key).is_some() {
            body_html.push_str(&format!(
                " {key}=\"{}\"",
                value
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;")
            ));
        }
    }
    body_html.push('>');
    body_html.push_str(&body.inner_html());
    body_html.push_str("</div>");
    let fragment = Html::parse_fragment(&body_html);
    let wrapper = fragment
        .select(&Selector::parse("div").unwrap())
        .next()
        .ok_or("HTML sem conteúdo.")?;
    if let Some(node) = visit(wrapper, 0, &mut count, &mut ids, &mut warnings)? {
        nodes.push(node);
    }
    Ok(Compiled {
        nodes,
        ids: ids.into_iter().collect(),
        warnings: warnings.into_iter().collect(),
    })
}
