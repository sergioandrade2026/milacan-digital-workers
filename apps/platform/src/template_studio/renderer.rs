use dioxus::dioxus_core::{
    Attribute, DynamicNode, Template, TemplateAttribute, TemplateNode, VText,
};
use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::{attribute_name, Document, Node};
use numamatsu_portfolio::{
    catalog::domain::{Category, Item},
    publication::domain::Settings,
};

fn element_template(tag: &str) -> Option<Template> {
    macro_rules! element {
        ($tag:literal,$namespace:expr) => {
            Template {
                roots: &[TemplateNode::Element {
                    tag: $tag,
                    namespace: $namespace,
                    attrs: &[TemplateAttribute::Dynamic { id: 0 }],
                    children: &[TemplateNode::Dynamic { id: 0 }],
                }],
                node_paths: &[&[0, 0]],
                attr_paths: &[&[0]],
            }
        };
    }
    macro_rules! void_element {
        ($tag:literal) => {
            Template {
                roots: &[TemplateNode::Element {
                    tag: $tag,
                    namespace: None,
                    attrs: &[TemplateAttribute::Dynamic { id: 0 }],
                    children: &[],
                }],
                node_paths: &[],
                attr_paths: &[&[0]],
            }
        };
    }
    Some(match tag {
        "a" => element!("a", None),
        "abbr" => element!("abbr", None),
        "address" => element!("address", None),
        "article" => element!("article", None),
        "aside" => element!("aside", None),
        "b" => element!("b", None),
        "blockquote" => element!("blockquote", None),
        "br" => void_element!("br"),
        "button" => element!("button", None),
        "caption" => element!("caption", None),
        "code" => element!("code", None),
        "col" => void_element!("col"),
        "colgroup" => element!("colgroup", None),
        "dd" => element!("dd", None),
        "del" => element!("del", None),
        "details" => element!("details", None),
        "dfn" => element!("dfn", None),
        "div" => element!("div", None),
        "dl" => element!("dl", None),
        "dt" => element!("dt", None),
        "em" => element!("em", None),
        "fieldset" => element!("fieldset", None),
        "figcaption" => element!("figcaption", None),
        "figure" => element!("figure", None),
        "footer" => element!("footer", None),
        "form" => element!("form", None),
        "h1" => element!("h1", None),
        "h2" => element!("h2", None),
        "h3" => element!("h3", None),
        "h4" => element!("h4", None),
        "h5" => element!("h5", None),
        "h6" => element!("h6", None),
        "header" => element!("header", None),
        "hr" => void_element!("hr"),
        "i" => element!("i", None),
        "img" => void_element!("img"),
        "input" => void_element!("input"),
        "label" => element!("label", None),
        "legend" => element!("legend", None),
        "li" => element!("li", None),
        "link" => void_element!("link"),
        "main" => element!("main", None),
        "mark" => element!("mark", None),
        "nav" => element!("nav", None),
        "ol" => element!("ol", None),
        "option" => element!("option", None),
        "p" => element!("p", None),
        "picture" => element!("picture", None),
        "pre" => element!("pre", None),
        "q" => element!("q", None),
        "s" => element!("s", None),
        "section" => element!("section", None),
        "select" => element!("select", None),
        "small" => element!("small", None),
        "source" => void_element!("source"),
        "span" => element!("span", None),
        "strong" => element!("strong", None),
        "style" => element!("style", None),
        "sub" => element!("sub", None),
        "summary" => element!("summary", None),
        "sup" => element!("sup", None),
        "table" => element!("table", None),
        "tbody" => element!("tbody", None),
        "td" => element!("td", None),
        "textarea" => element!("textarea", None),
        "th" => element!("th", None),
        "thead" => element!("thead", None),
        "time" => element!("time", None),
        "tr" => element!("tr", None),
        "u" => element!("u", None),
        "ul" => element!("ul", None),
        "video" => element!("video", None),
        "wbr" => void_element!("wbr"),
        "svg" => element!("svg", Some("http://www.w3.org/2000/svg")),
        "path" => element!("path", Some("http://www.w3.org/2000/svg")),
        "circle" => element!("circle", Some("http://www.w3.org/2000/svg")),
        "rect" => element!("rect", Some("http://www.w3.org/2000/svg")),
        "line" => element!("line", Some("http://www.w3.org/2000/svg")),
        "polyline" => element!("polyline", Some("http://www.w3.org/2000/svg")),
        "polygon" => element!("polygon", Some("http://www.w3.org/2000/svg")),
        "ellipse" => element!("ellipse", Some("http://www.w3.org/2000/svg")),
        "g" => element!("g", Some("http://www.w3.org/2000/svg")),
        "defs" => element!("defs", Some("http://www.w3.org/2000/svg")),
        "linearGradient" => element!("linearGradient", Some("http://www.w3.org/2000/svg")),
        "radialGradient" => element!("radialGradient", Some("http://www.w3.org/2000/svg")),
        "stop" => element!("stop", Some("http://www.w3.org/2000/svg")),
        "clipPath" => element!("clipPath", Some("http://www.w3.org/2000/svg")),
        "title" => element!("title", None),
        _ => return None,
    })
}
fn text(value: &str) -> VNode {
    VNode::new(
        None,
        Template {
            roots: &[TemplateNode::Dynamic { id: 0 }],
            node_paths: &[&[0]],
            attr_paths: &[],
        },
        Box::new([DynamicNode::Text(VText::new(value))]),
        Box::new([]),
    )
}
fn render_node(
    node: &Node,
    document: &Document,
    settings: &Settings,
    categories: &[Category],
    items: &[Item],
    preview: &Option<String>,
) -> VNode {
    match node {
        Node::Text(value)=>text(value),
        Node::Catalog | Node::CategoryCatalog { .. }=>rsx!{
            section { class: "col-span-full min-w-0 w-full rounded-2xl bg-portfolio-surface text-portfolio-ink", style: "grid-column:1 / -1",
                crate::portfolio::public::PublicCatalog {
                    slug: settings.slug.clone(),
                    categories: categories.to_vec(),
                    items: items.to_vec(),
                    embedded: true,
                    category: match node {Node::CategoryCatalog{category}=>Some(category.clone()),_=>None},
                    preview: preview.is_some(),
                }
            }
        }.unwrap_or_default(),
        Node::ItemDetails=> {
            if let Some(item)=items.first() {
                rsx! {crate::portfolio::public::ItemDetails {settings:settings.clone(),item:item.clone()}}.unwrap_or_default()
            } else {VNode::placeholder()}
        },
        Node::Navigation=>rsx!{
            nav {
                class: "flex flex-wrap items-center gap-5",
                aria_label: "Páginas do site",
                for page in document.pages.iter().filter(|page|!page.item_detail) {
                    a {
                        key: "{page.id}",
                        href: if let Some(template) = preview { format!(
                            "/template-preview/{template}/{}",
                            if page.slug.is_empty() { "__home" } else { &page.slug },
                        ) } else if page.slug.is_empty() { crate::portfolio::domains::path(&format!("/p/{}", settings.slug)) } else { crate::portfolio::domains::path(&format!("/p/{}/{}", settings.slug, page.slug)) },
                        "{page.name}"
                    }
                }
            }
        }.unwrap_or_default(),
        Node::Element{tag,attrs,children}=>{
            let Some(template)=element_template(tag)else{return VNode::placeholder()};
            let attrs=attrs.iter().filter_map(|(name,value)|{
                let name=attribute_name(name)?;
                let mut value=value.clone();
                if name=="href"{
                    if let Some(key)=preview{
                        let base=format!("/p/{}",settings.slug);
                        if value==base {value=format!("/template-preview/{key}/__home");}
                        else if let Some(page)=value.strip_prefix(&(base+"/")){value=format!("/template-preview/{key}/{page}");}
                    }
                }
                if name=="href" && preview.is_none(){value=crate::portfolio::domains::path(&value);}
                Some(if matches!(name,"required"|"disabled"|"readonly"|"checked"|"selected"|"multiple"|"open"|"controls"|"muted"|"loop"|"playsinline"){
                    Attribute::new(name,true,None,false)
                }else{Attribute::new(name,value,None,false)})
            }).collect::<Vec<_>>().into_boxed_slice();
            let nodes=if numamatsu_portfolio::templates::domain::void_tag(tag){Vec::new()}else{
                let children=children.iter().map(|n|render_node(n,document,settings,categories,items,preview)).collect::<Vec<_>>();
                // Dioxus fragments must be nonempty: removing an empty fragment
                // during a search/suspense transition would panic in the VDOM.
                vec![if children.is_empty(){DynamicNode::Placeholder(Default::default())}else{DynamicNode::Fragment(children)}]
            };
            VNode::new(None,template,nodes.into_boxed_slice(),Box::new([attrs]))
        }
    }
}
#[component]
pub fn DesignPage(
    document: Document,
    settings: Settings,
    categories: Vec<Category>,
    items: Vec<Item>,
    #[props(default)] preview: Option<String>,
) -> Element {
    rsx! {
        document::Title { "{document.title}" }
        document::Meta {
            name: "robots",
            content: if preview.is_some() { "noindex,nofollow" } else { "index,follow" },
        }
        document::Script { src: asset!("/assets/template-tailwind.js") }
        div {
            class: "custom-portfolio min-h-dvh",
            style: match settings.palette.as_str() {
                "ocean" => "--accent:#0e7490;--portfolio-bg:#f4f9fc;--portfolio-text:#14283c",
                "champagne" => "--accent:#806039;--portfolio-bg:#faf7f1;--portfolio-text:#30261e",
                _ => "--accent:#111827;--portfolio-bg:#fafafa;--portfolio-text:#171717",
            },
            for node in &document.nodes {
                {render_node(node, &document, &settings, &categories, &items, &preview)}
            }
        }
    }
}
#[component]
pub fn TemplatePreview(template: String, page: String) -> Element {
    let data = use_server_future(use_reactive((&template, &page), |(template, page)| {
        super::api::preview_document(
            template,
            if page == "__home" {
                String::new()
            } else {
                page
            },
        )
    }))?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok((document, settings, categories, items)) => {
            rsx! {
                DesignPage {
                    document,
                    settings,
                    categories,
                    items,
                    preview: Some(template),
                }
            }
        }
        Err(error) => rsx! {
            p { class: "p-6 text-sm text-slate-600", "{error}" }
        },
    }
}
#[component]
pub fn CustomPublicPage(slug: String, page: String) -> Element {
    let data = use_server_future(use_reactive((&slug, &page), |(slug, page)| {
        super::api::public_document(slug, page)
    }))?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok(Some((document, settings, categories, items))) => {
            rsx! {
                DesignPage {
                    document,
                    settings,
                    categories,
                    items,
                }
            }
        }
        _ => {
            #[cfg(feature = "server")]
            if dioxus::fullstack::FullstackContext::current().is_some() {
                dioxus::fullstack::FullstackContext::commit_http_status(
                    http::StatusCode::NOT_FOUND,
                    None,
                );
            }
            rsx! {
                main { class: "mx-auto max-w-xl px-6 py-20",
                    h1 { "Página não encontrada" }
                    p { "Verifique o endereço ou volte ao início do portfólio." }
                    a { href: crate::portfolio::domains::path(&format!("/p/{slug}")), "Voltar ao início" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_template_elements_can_be_removed_and_restored() {
        fn example(show: std::rc::Rc<std::cell::Cell<bool>>) -> Element {
            if !show.get() {
                return rsx! { p { "Carregando catálogo" } };
            }
            let document = Document {
                title: "Empty template elements".into(),
                pages: vec![],
                nodes: vec![Node::Element {
                    tag: "main".into(),
                    attrs: Default::default(),
                    children: ["div", "span", "section", "svg"]
                        .into_iter()
                        .map(|tag| Node::Element {
                            tag: tag.into(),
                            attrs: Default::default(),
                            children: vec![],
                        })
                        .collect(),
                }],
            };
            Ok(render_node(
                &document.nodes[0],
                &document,
                &Settings::default(),
                &[],
                &[],
                &None,
            ))
        }
        let show = std::rc::Rc::new(std::cell::Cell::new(true));
        let mut dom = VirtualDom::new_with_props(example, show.clone());
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("<main"));
        for _ in 0..2 {
            show.set(false);
            dom.mark_dirty(ScopeId::APP);
            dom.render_immediate_to_vec();
            assert!(dioxus_ssr::render(&dom).contains("Carregando catálogo"));
            show.set(true);
            dom.mark_dirty(ScopeId::APP);
            dom.render_immediate_to_vec();
            assert!(dioxus_ssr::render(&dom).contains("<main"));
        }
    }
    #[test]
    fn compiled_html_renders_as_dioxus_and_customer_content_remains_text() {
        fn example() -> Element {
            let document = Document {
                title: "Template".into(),
                pages: vec![],
                nodes: vec![Node::Element {
                    tag: "h1".into(),
                    attrs: std::collections::BTreeMap::from([
                        ("id".into(), "titulo".into()),
                        ("class".into(), "text-3xl".into()),
                    ]),
                    children: vec![Node::Text("<script>alert(1)</script> & café".into())],
                }],
            };
            let settings = Settings::default();
            Ok(render_node(
                &document.nodes[0],
                &document,
                &settings,
                &[],
                &[],
                &None,
            ))
        }
        let mut dom = VirtualDom::new(example);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("<h1"));
        assert!(html.contains("id=\"titulo\""));
        assert!(html.contains("text-3xl"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&#60;script&#62;"), "{html}");
    }
}
