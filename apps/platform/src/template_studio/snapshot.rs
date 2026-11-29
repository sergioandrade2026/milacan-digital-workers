//! Small, isolated preview documents. No application shell or WebAssembly per card.
use super::api::Rendered;
use numamatsu_portfolio::templates::domain::Node;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
};
const BUDGET: usize = 16 * 1024 * 1024;
const CAPACITY: usize = 64;
#[derive(Default)]
struct Cache {
    entries: VecDeque<(String, Arc<OnceLock<String>>)>,
    bytes: usize,
}
impl Cache {
    fn slot(&mut self, key: String) -> Arc<OnceLock<String>> {
        if let Some(index) = self.entries.iter().position(|(k, _)| k == &key) {
            let entry = self.entries.remove(index).unwrap();
            let value = entry.1.clone();
            self.entries.push_back(entry);
            return value;
        }
        // Account for both input and maximum output; skip caching unusually large pages.
        let size = key.len().saturating_mul(8);
        if size > BUDGET {
            return Arc::default();
        }
        while self.entries.len() >= CAPACITY || self.bytes + size > BUDGET {
            if let Some((old, _)) = self.entries.pop_front() {
                self.bytes -= old.len().saturating_mul(8);
            } else {
                break;
            }
        }
        self.bytes += size;
        let value = Arc::default();
        self.entries.push_back((key, value));
        self.entries.back().unwrap().1.clone()
    }
}
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn render(
    data: &Rendered,
    photos: &[String],
    script: &str,
) -> Result<String, dioxus::prelude::ServerFnError> {
    // Exact content keys avoid hash collisions and invalidate after any page/data edit.
    let key = serde_json::to_string(&(data, photos, script))
        .map_err(dioxus::prelude::ServerFnError::new)?;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let slot = CACHE
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| dioxus::prelude::ServerFnError::new("Prévia indisponível."))?
        .slot(key);
    Ok(slot.get_or_init(|| build(data, photos, script)).clone())
}
fn build(data: &Rendered, photos: &[String], script: &str) -> String {
    fn nodes(input: &[Node], data: &Rendered, photos: &[String], out: &mut String) {
        for node in input {
            match node {
                Node::Text(text) => out.push_str(&escape(text)),
                Node::Element {
                    tag,
                    attrs,
                    children,
                } => {
                    out.push('<');
                    out.push_str(tag);
                    for (key, value) in attrs {
                        out.push(' ');
                        out.push_str(key);
                        out.push_str("=\"");
                        out.push_str(&escape(value));
                        out.push('"');
                    }
                    out.push('>');
                    // CSS was validated by the compiler; text escaping would alter selectors.
                    if tag == "style" {
                        for child in children {
                            if let Node::Text(css) = child {
                                out.push_str(&css.replace('<', "\\3c "));
                            }
                        }
                    } else {
                        nodes(children, data, photos, out);
                    }
                    if !matches!(
                        tag.as_str(),
                        "img"
                            | "br"
                            | "hr"
                            | "input"
                            | "meta"
                            | "link"
                            | "source"
                            | "wbr"
                            | "col"
                            | "area"
                    ) {
                        out.push_str("</");
                        out.push_str(tag);
                        out.push('>');
                    }
                }
                Node::Navigation => {
                    out.push_str("<nav class=\"flex flex-wrap gap-6 text-sm\">");
                    for page in data.0.pages.iter().filter(|page| !page.item_detail) {
                        out.push_str("<span>");
                        out.push_str(&escape(&page.name));
                        out.push_str("</span>");
                    }
                    out.push_str("</nav>");
                }
                Node::ItemDetails => {
                    if let Some(item) = data.3.first() {
                        let image=photos.first().filter(|s|!s.is_empty()).map(|p|format!("<img src=\"{}\" class=\"aspect-[4/3] w-full object-contain\" alt=\"{}\">",escape(p),escape(&item.name))).unwrap_or_else(||"<div class=\"grid aspect-[4/3] place-items-center rounded-2xl bg-slate-100 text-slate-400\">Imagem do item</div>".into());
                        out.push_str(&format!("<main class=\"mx-auto max-w-6xl px-6 py-12 text-slate-900\"><div class=\"grid gap-10 md:grid-cols-2\">{image}<article><p class=\"text-xs uppercase\">{}</p><h1 class=\"mt-3 text-4xl font-semibold\">{}</h1><p class=\"mt-6 whitespace-pre-line leading-7\">{}</p>",if item.kind=="service" {"Serviço"} else {"Produto"},escape(&item.name),escape(&item.description)));
                        if let Some(price) = item.price {
                            out.push_str(&format!(
                                "<p class=\"mt-4 text-xl font-semibold\">R$ {},{:02}</p>",
                                price / 100,
                                price % 100
                            ));
                        }
                        if let Some(stock) = item.stock.as_ref().filter(|_| !data.1.hide_stock) {
                            out.push_str(&format!("<p class=\"mt-4\">Estoque: {stock}</p>"));
                        }
                        for (label, value) in [
                            ("ID", item.display_id()),
                            ("Cores", item.colors.as_str()),
                            ("Detalhes", item.variants.as_str()),
                        ] {
                            if !value.is_empty() {
                                out.push_str(&format!(
                                    "<p class=\"mt-4 break-words\"><b>{label}:</b> {}</p>",
                                    escape(value)
                                ));
                            }
                        }
                        out.push_str(&format!("<span class=\"mt-8 inline-block rounded-xl bg-slate-900 px-6 py-4 text-white\">{}</span></article></div></main>",if data.1.finance_enabled {"Comprar"}else{"Entrar em contato →"}));
                    }
                }
                Node::CategoryCatalog { category } => {
                    let mut allowed = std::collections::BTreeSet::from([category.clone()]);
                    loop {
                        let previous = allowed.len();
                        for child in &data.2 {
                            if child
                                .parent_id
                                .as_ref()
                                .is_some_and(|parent| allowed.contains(parent))
                            {
                                allowed.insert(child.id.clone());
                            }
                        }
                        if previous == allowed.len() {
                            break;
                        }
                    }
                    out.push_str("<div class=\"grid gap-5 sm:grid-cols-2 lg:grid-cols-3\">");
                    for item in data
                        .3
                        .iter()
                        .filter(|item| {
                            allowed.contains(&item.category_id)
                                || item
                                    .subcategory_id
                                    .as_ref()
                                    .is_some_and(|id| allowed.contains(id))
                        })
                        .take(3)
                    {
                        out.push_str(&format!("<article class=\"rounded-2xl border bg-white p-5 text-slate-900\"><h3>{}</h3></article>",escape(&item.name)));
                    }
                    out.push_str("</div>");
                }
                Node::Catalog => {
                    out.push_str("<div class=\"grid gap-5 sm:grid-cols-2 lg:grid-cols-3\">");
                    let names: Vec<&str> = data.3.iter().take(3).map(|i| i.name.as_str()).collect();
                    let demo = [
                        "Produto em destaque",
                        "Serviço personalizado",
                        "Nova coleção",
                    ];
                    let names = if names.is_empty() {
                        demo.to_vec()
                    } else {
                        names
                    };
                    for (i, name) in names.iter().enumerate() {
                        let image=photos.get(i).filter(|p|!p.is_empty()).map(|p|format!("<img src=\"{}\" alt=\"{}\" class=\"h-full w-full object-contain\" loading=\"lazy\" decoding=\"async\">",escape(p),escape(name))).unwrap_or_else(||format!("<div class=\"h-20 w-20 rotate-12 rounded-2xl bg-{}-200\"></div>",if i%2==0 {"cyan"} else {"amber"}));
                        out.push_str(&format!("<article class=\"overflow-hidden rounded-2xl border border-slate-200 bg-white text-slate-900\"><div class=\"flex aspect-[4/3] items-center justify-center bg-slate-100\">{image}</div><div class=\"p-5\"><p class=\"text-xs text-slate-500\">{}</p><h3 class=\"mt-2 text-lg font-semibold\">{}</h3><p class=\"mt-3 text-sm text-slate-500\">Conheça os detalhes →</p></div></article>",if data.3.is_empty() {"Exemplo ilustrativo"} else {"Catálogo"},escape(name)));
                    }
                    out.push_str("</div>");
                }
            }
        }
    }
    let mut body = String::new();
    nodes(&data.0.nodes, data, photos, &mut body);
    format!("<!doctype html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"referrer\" content=\"no-referrer\"><title>{}</title><style>body{{margin:0;font-family:Arial,sans-serif;--portfolio-bg:#f8fafc;--portfolio-ink:#14283c;--portfolio-surface:#fff;--portfolio-accent:#0e7490}}*{{box-sizing:border-box}}img{{max-width:100%;height:auto}}a,button{{pointer-events:none}}</style><script src=\"{}\"></script></head><body>{body}</body></html>",escape(&data.0.title),escape(script))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_escapes_customer_text_and_css_cannot_break_out_of_style() {
        use numamatsu_portfolio::templates::domain::Document;
        let data = (
            Document {
                title: "Preview".into(),
                pages: vec![],
                nodes: vec![
                    Node::Text("<script>unsafe()</script>".into()),
                    Node::Element {
                        tag: "style".into(),
                        attrs: Default::default(),
                        children: vec![Node::Text("</style><script>unsafe()</script>".into())],
                    },
                ],
            },
            Default::default(),
            vec![],
            vec![],
        );
        let html = build(&data, &[], "/assets/template-tailwind.js");
        assert!(!html.contains("<script>unsafe()"));
        assert!(html.contains("&lt;script&gt;unsafe()"));
        assert!(html.contains("\\3c /style>"));
        assert!(!html.contains(".wasm"));
    }
    #[test]
    fn bounded_single_flight_and_content_invalidation() {
        let mut cache = Cache::default();
        let first = cache.slot("account-a/page-a/v1".into());
        let hit = cache.slot("account-a/page-a/v1".into());
        assert!(Arc::ptr_eq(&first, &hit));
        assert!(!Arc::ptr_eq(
            &first,
            &cache.slot("account-b/page-a/v1".into())
        ));
        assert!(!Arc::ptr_eq(
            &first,
            &cache.slot("account-a/page-a/v2".into())
        ));
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let slot = first.clone();
                let count = count.clone();
                scope.spawn(move || {
                    slot.get_or_init(|| {
                        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        "render".into()
                    });
                });
            }
        });
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 1);
        for i in 0..100 {
            cache.slot(format!("page-{i}"));
        }
        assert!(cache.entries.len() <= CAPACITY && cache.bytes <= BUDGET);
        assert_eq!(escape("<script>\"'&"), "&lt;script&gt;&quot;&#39;&amp;");
    }
    #[test]
    fn stock_cache_changes_with_balance_and_visibility() {
        let mut data = (
            numamatsu_portfolio::templates::domain::Document {
                title: "Produto".into(),
                pages: vec![],
                nodes: vec![Node::ItemDetails],
            },
            numamatsu_portfolio::publication::domain::Settings {
                hide_stock: false,
                ..Default::default()
            },
            vec![],
            vec![numamatsu_portfolio::catalog::domain::Item {
                name: "Produto".into(),
                stock: Some(serde_json::from_str("1.125").unwrap()),
                ..Default::default()
            }],
        );
        assert!(render(&data, &[], "/assets/template-tailwind.js")
            .unwrap()
            .contains("Estoque: 1.125"));
        data.3[0].stock = Some(2.into());
        assert!(render(&data, &[], "/assets/template-tailwind.js")
            .unwrap()
            .contains("Estoque: 2"));
        data.1.hide_stock = true;
        assert!(!render(&data, &[], "/assets/template-tailwind.js")
            .unwrap()
            .contains("Estoque:"));
        data.3[0].stock = None;
        data.1.hide_stock = false;
        assert!(!render(&data, &[], "/assets/template-tailwind.js")
            .unwrap()
            .contains("Estoque:"));
    }
}
