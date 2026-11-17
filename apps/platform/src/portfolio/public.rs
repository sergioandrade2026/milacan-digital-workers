use crate::application::Route;
use dioxus::prelude::*;
use numamatsu_portfolio::{
    catalog::domain::{Category, Item},
    publication::domain::Settings,
};

fn item_route(slug: &str, item: &Item) -> String {
    super::domains::route(if item.kind == "service" {
        Route::PublicService {
            slug: slug.into(),
            item: item.id.clone(),
        }
    } else {
        Route::PublicProduct {
            slug: slug.into(),
            item: item.id.clone(),
        }
    })
}

#[component]
fn PortfolioSeo(logo: String, title: String, description: String, path: String) -> Element {
    let summary: String = description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect();
    let canonical = if let Some(site) = super::domains::site() {
        format!("https://{}{}", site.host, super::domains::path(&path))
    } else {
        format!("https://numamatsu.site{path}")
    };
    rsx! {
        document::Title { "{title}" }
        document::Meta { name: "description", content: summary.clone() }
        document::Meta { name: "robots", content: "index,follow,max-image-preview:large" }
        document::Meta { property: "og:site_name", content: logo }
        document::Meta { property: "og:title", content: title }
        document::Meta { property: "og:description", content: summary }
        document::Meta { property: "og:type", content: "website" }
        document::Meta { property: "og:locale", content: "pt_BR" }
        document::Meta { property: "og:url", content: canonical.clone() }
        document::Link { rel: "canonical", href: canonical }
    }
}

#[component]
fn PortfolioFrame(settings: Settings, active: String, children: Element) -> Element {
    rsx! {
        div { class: format!("portfolio-site theme-{} palette-{} flex min-h-dvh flex-col", settings.theme, settings.palette),
            header { class: "border-b border-black/10 bg-white",
                div { class: "site-container flex flex-col gap-2 pt-5 sm:flex-row sm:items-center sm:justify-between sm:gap-6 sm:py-5",
                    Link { to: super::domains::route(Route::PublicPortfolio { slug: settings.slug.clone() }), class: "min-w-0 break-words text-xl font-semibold tracking-tight text-portfolio-ink sm:text-2xl", "{settings.logo}" }
                    nav { class: "flex gap-6", aria_label: "Páginas do Portfólio",
                        for (key, label, to) in [
                            ("home", "Início", Route::PublicPortfolio { slug: settings.slug.clone() }),
                            ("about", "Sobre", Route::PublicAbout { slug: settings.slug.clone() }),
                            ("contact", "Contato", Route::PublicContact { slug: settings.slug.clone() }),
                        ] {
                            Link { to: super::domains::route(to), class: if active == key { "site-nav-link site-nav-active" } else { "site-nav-link" }, "{label}" }
                        }
                    }
                }
            }
            div { class: "flex-1", {children} }
            footer { class: "mt-12 bg-portfolio-accent py-6 text-white sm:mt-20 sm:py-8",
                div { class: "site-container text-center",
                    p { class: "m-0 text-sm leading-6 break-words", "© {settings.logo}. Todos os direitos reservados." }
                }
            }
        }
    }
}

#[component]
fn PortfolioHero(eyebrow: String, title: String, description: String) -> Element {
    rsx! {
        section { class: "site-hero",
            div { class: "site-container py-10 sm:py-16 lg:py-20",
                p { class: "site-eyebrow", "{eyebrow}" }
                h1 { class: "site-title mb-4 max-w-4xl text-3xl leading-tight tracking-tight break-words sm:text-4xl lg:text-5xl", "{title}" }
                p { class: "site-intro m-0 max-w-2xl text-sm leading-7 sm:text-base", "{description}" }
            }
        }
    }
}

#[component]
pub fn PublicPortfolio(slug: String) -> Element {
    let custom = use_server_future(use_reactive((&slug,), |(slug,)| {
        crate::template_studio::api::public_document(slug, String::new())
    }))?;

    let data = use_server_future(use_reactive((&slug,), |(slug,)| {
        super::api::public_site(slug)
    }))?;
    let loaded = data.suspend()?;
    let custom_loaded = custom.suspend()?;
    if let Ok(Some((document, settings, categories, items))) = custom_loaded() {
        return rsx! {crate::template_studio::renderer::DesignPage{document,settings,categories,items}};
    }
    match loaded() {
        Ok((settings, categories, items)) => rsx! {
            PortfolioFrame { key: "{slug}", settings: settings.clone(), active: "home",
                PortfolioSeo { logo: settings.logo.clone(), title: format!("{} · Produtos e serviços", settings.logo), description: if settings.about.trim().is_empty() { format!("Conheça os produtos e serviços de {}.", settings.logo) } else { settings.about.clone() }, path: format!("/p/{}", settings.slug) }
                PortfolioHero { eyebrow: "PRODUTOS E SERVIÇOS", title: settings.logo.clone(), description: format!("Explore nosso catálogo e conheça o que {} oferece.", settings.logo) }
                PublicCatalog { slug, categories, items }
            }
        },
        Err(_) => rsx! { Unavailable {} },
    }
}

#[component]
pub(crate) fn PublicCatalog(
    slug: String,
    categories: Vec<Category>,
    items: Vec<Item>,
    #[props(default = false)] preview: bool,
    #[props(default = false)] embedded: bool,
) -> Element {
    let mut cursor = use_signal(|| None::<String>);
    let mut previous = use_signal(Vec::<Option<String>>::new);
    let mut search = use_signal(String::new);
    let data = use_server_future(use_reactive(
        (&slug, &items, &preview),
        move |(slug, items, preview)| {
            let query = numamatsu_portfolio::catalog::domain::PageQuery {
                cursor: cursor(),
                search: search(),
                ..Default::default()
            };
            async move {
                if preview {
                    Ok(numamatsu_portfolio::catalog::domain::ItemPage {
                        items,
                        next_cursor: None,
                    })
                } else {
                    super::api::public_items(slug, query).await
                }
            }
        },
    ))?;
    let loaded = data.suspend()?;
    let page = match loaded() {
        Ok(page) => page,
        Err(error) => return rsx! { numamatsu_ui::Notice { message: error.to_string() } },
    };
    let items = page.items;
    let groups: Vec<_> = categories
        .iter()
        .filter(|category| category.parent_id.is_none())
        .map(|category| {
            let category_items: Vec<_> = items
                .iter()
                .filter(|item| item.category_id == category.id)
                .cloned()
                .collect();
            (category, category_items)
        })
        .filter(|(_, category_items)| !category_items.is_empty())
        .collect();
    rsx! {
        main { id: if embedded { None } else { Some("catalogo") }, class: "site-container min-w-0 py-8 sm:py-12",
            div { class: "mb-8 flex flex-wrap items-end justify-between gap-3",
                div {
                    p { class: "site-eyebrow text-portfolio-accent", "CONHEÇA NOSSO TRABALHO" }
                    h2 { class: "site-title m-0 text-2xl tracking-tight text-portfolio-ink sm:text-3xl", "Nosso catálogo" }
                }
                span { class: "text-xs text-portfolio-ink/60", if items.len() == 1 { "1 item" } else { "{items.len()} itens" } }
            }
            if !preview {
                label { "Buscar produtos e serviços"
                    input { r#type: "search", value: search(), oninput: move |e| {
                        cursor.set(None); previous.write().clear(); search.set(e.value());
                    } }
                }
            }
            div { class: "min-w-0 space-y-10 sm:space-y-14",
                for (category, category_items) in groups {
                    section { key: "{category.id}", class: "min-w-0", aria_label: category.name.clone(),
                        div { class: "mb-4 flex flex-wrap items-baseline justify-between gap-2",
                            h2 { class: "site-title m-0 text-xl tracking-tight text-portfolio-ink sm:text-2xl", "{category.name}" }
                            span { class: "text-xs text-portfolio-ink/60", if category_items.len() == 1 { "1 item" } else { "{category_items.len()} itens · Deslize para ver mais" } }
                        }
                        div {
                            class: "grid min-w-0 snap-x snap-mandatory auto-cols-[85%] grid-flow-col gap-4 overflow-x-auto overscroll-x-contain rounded-sm px-1 pt-1 pb-5 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-portfolio-accent sm:auto-cols-[45%] sm:gap-5 lg:auto-cols-[31%] lg:gap-6",
                            role: "region",
                            aria_label: format!("Itens de {}", category.name),
                            tabindex: 0,
                            for item in category_items {
                                div { key: "{item.id}", class: "flex min-w-0 snap-start *:w-full",
                                    PublicItemCard { slug: slug.clone(), item, preview }
                                }
                            }
                        }
                    }
                }
            }
            if !preview {
                nav { class: "actions", aria_label: "Páginas do catálogo",
                    button { class: "button secondary", disabled: previous.read().is_empty(), onclick: move |_| {
                        if let Some(prior) = previous.write().pop() { cursor.set(prior); }
                    }, "Anterior" }
                    button { class: "button secondary", disabled: page.next_cursor.is_none(), onclick: {
                        let next = page.next_cursor.clone();
                        move |_| { if let Some(next) = next.clone() { previous.write().push(cursor()); cursor.set(Some(next)); } }
                    }, "Próxima" }
                }
            }
            if items.is_empty() {
                p { class: "site-panel py-12 text-center text-sm text-portfolio-ink/60", "Novidades em breve." }
            }
        }
    }
}

#[component]
fn PublicItemCard(slug: String, item: Item, #[props(default = false)] preview: bool) -> Element {
    let href = item_route(&slug, &item).to_string();
    rsx! {
        article {class:"site-catalog-card group flex min-w-0 flex-col overflow-hidden",
            a {href,aria_label:format!("Ver detalhes de {}",item.name),class:"flex h-full flex-1 flex-col",
                if let Some(image)=item.images.first() {
                    if preview {PreviewPhoto {image:image.clone(),alt:item.name.clone()}}
                    else {PublicPhoto {slug:slug.clone(),item:item.id.clone(),image:image.clone(),alt:item.name.clone()}}
                } else {div {class:"grid aspect-[4/3] place-items-center bg-black/5 text-sm text-portfolio-ink/50","Sem imagem"}}
                div {class:"flex flex-1 flex-col p-5 sm:p-6",
                    p {class:"site-eyebrow text-portfolio-accent",if item.kind=="service" {"SERVIÇO"} else {"PRODUTO"}}
                    h3 {class:"site-title mb-2 text-xl leading-7 tracking-tight break-words text-portfolio-ink group-hover:underline","{item.name}"}
                    p {class:"mb-5 line-clamp-3 text-sm leading-6 text-portfolio-ink/65","{item.description}"}
                    if let Some(price)=item.price {p {class:"mb-5 text-lg font-semibold text-portfolio-ink","R$ {price/100},{price%100:02}"}}
                    span {class:"mt-auto inline-flex min-h-11 items-center justify-between gap-3 border-t border-black/10 pt-4 text-sm font-semibold text-portfolio-accent","Ver detalhes" numamatsu_ui::Icon {name:"right",class:"size-4"}}
                }
            }
        }
    }
}

#[component]
pub fn PublicAbout(slug: String) -> Element {
    rsx! { PortfolioInformation { slug, page: "about" } }
}

#[component]
pub fn PublicContact(slug: String) -> Element {
    rsx! { PortfolioInformation { slug, page: "contact" } }
}

#[component]
fn PortfolioInformation(slug: String, page: String) -> Element {
    let custom_slug = if page == "about" { "sobre" } else { "contato" }.to_owned();
    let custom = use_server_future(use_reactive((&slug, &custom_slug), |(slug, page)| {
        crate::template_studio::api::public_document(slug, page)
    }))?;

    let data = use_server_future(use_reactive((&slug,), |(slug,)| {
        super::api::public_information(slug)
    }))?;
    let loaded = data.suspend()?;
    let custom_loaded = custom.suspend()?;
    if let Ok(Some((document, settings, categories, items))) = custom_loaded() {
        return rsx! {crate::template_studio::renderer::DesignPage{document,settings,categories,items}};
    }
    match loaded() {
        Ok((settings, account)) => {
            let about = page == "about";
            let label = if about { "Sobre" } else { "Contato" };
            let content = if about {
                settings.about.clone()
            } else {
                settings.contact.clone()
            };
            rsx! {
                PortfolioFrame { settings: settings.clone(), active: page,
                    PortfolioSeo { logo: settings.logo.clone(), title: format!("{label} · {}", settings.logo), description: if content.trim().is_empty() { format!("{label} — {}", settings.logo) } else { content.clone() }, path: format!("/p/{}/{}", settings.slug, if about { "sobre" } else { "contato" }) }
                    PortfolioHero { eyebrow: label.to_uppercase(), title: if about { format!("Sobre {}", settings.logo) } else { format!("Fale com {}", settings.logo) }, description: if about { "Conheça um pouco mais sobre nosso trabalho." } else { "Encontre abaixo nossos canais de contato." } }
                    main { class: "site-container py-8 sm:py-12",
                        article { class: "site-panel max-w-3xl",
                            h2 { class: "site-title mb-5 text-xl text-portfolio-ink", if about { "Nossa história" } else { "Informações de contato" } }
                            if content.trim().is_empty() {
                                p { class: "m-0 text-sm leading-7 text-portfolio-ink/65", if about { "As informações sobre nosso trabalho serão publicadas em breve." } else if settings.whatsapp.is_empty() { "Os canais de contato serão publicados em breve." } else { "Use o WhatsApp abaixo para falar com a nossa empresa." } }
                            } else {
                                p { class: "m-0 text-base leading-8 whitespace-pre-line break-words text-portfolio-ink/80", "{content}" }
                            }
                        }
                        if !about {
                            if let Some(url) = settings.whatsapp_company_link(&account) {
                                div { class: "site-panel mt-5 max-w-3xl",
                                    h2 { class: "site-title mb-2 text-xl text-portfolio-ink", "WhatsApp" }
                                    p { class: "mb-4 text-base text-portfolio-ink/80", "+{settings.whatsapp}" }
                                    a { href: url, class: "site-action", "Entrar em contato" }
                                }
                            }
                        }
                        div { class: "mt-8 flex flex-wrap gap-3",
                            if about { Link { to: super::domains::route(Route::PublicContact { slug: settings.slug.clone() }), class: "site-action", "Entre em contato" } }
                            Link { to: super::domains::route(Route::PublicPortfolio { slug: settings.slug.clone() }), class: "site-action-secondary", "Explorar catálogo" }
                        }
                    }
                }
            }
        }
        Err(_) => rsx! { Unavailable {} },
    }
}

#[component]
pub fn PublicProduct(slug: String, item: String) -> Element {
    rsx! { PortfolioItem { slug, item, kind: "product" } }
}

#[component]
pub fn PublicService(slug: String, item: String) -> Element {
    rsx! { PortfolioItem { slug, item, kind: "service" } }
}

#[component]
fn PortfolioItem(slug: String, item: String, kind: String) -> Element {
    let data = use_server_future(use_reactive((&slug, &item, &kind), |(slug, item, kind)| {
        super::api::public_item_view(slug, item, kind)
    }))?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok((Some(document), settings, item)) => rsx! {
            PortfolioSeo {logo:settings.logo.clone(),title:format!("{} · {}",item.name,settings.logo),description:item.description.clone(),path:format!("/p/{}/{}/{}",settings.slug,if item.kind=="service" {"servicos"} else {"produtos"},item.id)}
            crate::template_studio::renderer::DesignPage {document,settings,categories:vec![],items:vec![item]}
        },
        Ok((None, settings, item)) => rsx! {
            PortfolioFrame { key: "{slug}", settings: settings.clone(), active: "home",
                PortfolioSeo { logo: settings.logo.clone(), title: format!("{} · {}", item.name, settings.logo), description: item.description.clone(), path: format!("/p/{}/{}/{}", settings.slug, if item.kind == "service" { "servicos" } else { "produtos" }, item.id) }
                ItemDetails {settings:settings.clone(),item:item.clone()}
            }
        },
        Err(_) => rsx! { Unavailable {} },
    }
}

#[component]
pub(crate) fn ItemDetails(settings: Settings, item: Item) -> Element {
    let slug = settings.slug.clone();
    rsx! {
                main { class: "site-container py-6 sm:py-10 lg:py-14",
                    nav { class: "mb-7 flex min-w-0 items-center gap-2 text-xs text-portfolio-ink/60", aria_label: "Localização",
                        Link { to: super::domains::route(Route::PublicPortfolio { slug: settings.slug.clone() }), class: "inline-flex min-h-11 shrink-0 items-center gap-1 hover:underline",
                            numamatsu_ui::Icon { name: "left", class: "size-3.5" }
                            "Catálogo"
                        }
                        span { " / " }
                        span { class: "truncate", "{item.name}" }
                    }
                    div { class: "grid min-w-0 gap-8 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)] lg:gap-14",
                        ProductGallery { key: "{slug}-{item.id}", slug: slug.clone(), item: item.clone() }
                        article { class: "min-w-0 lg:py-3",
                            p { class: "site-eyebrow text-portfolio-accent", if item.kind == "service" { "SERVIÇO" } else { "PRODUTO" } }
                            h1 { class: "site-title mb-5 text-3xl leading-tight tracking-tight break-words text-portfolio-ink sm:text-4xl", "{item.name}" }
                            if let Some(price) = item.price { p { class: "mb-5 text-2xl font-semibold text-portfolio-ink", "R$ {price/100},{price%100:02}" } }
                            p { class: "mb-6 text-base leading-8 whitespace-pre-line break-words text-portfolio-ink/75", "{item.description}" }
                            if item.stock.is_some() || !item.sku.is_empty() || !item.colors.is_empty() || !item.variants.is_empty() {
                                dl { class: "mb-7 space-y-4 border-y border-black/10 py-5 text-sm",
                                    if let Some(stock) = item.stock.as_ref().filter(|_|!settings.hide_stock) { div { dt { class: "mb-1 font-semibold", "Estoque" } dd { class: "m-0 text-portfolio-ink/65", "{stock}" } } }
                                    if !item.sku.is_empty() { div { dt { class: "mb-1 font-semibold", "ID" } dd { class: "m-0 break-words text-portfolio-ink/65", "{item.sku}" } } }
                                    if !item.colors.is_empty() { div { dt { class: "mb-1 font-semibold", "Cores" } dd { class: "m-0 whitespace-pre-line break-words text-portfolio-ink/65", "{item.colors}" } } }
                                    if !item.variants.is_empty() { div { dt { class: "mb-1 font-semibold", "Detalhes" } dd { class: "m-0 whitespace-pre-line break-words text-portfolio-ink/65", "{item.variants}" } } }
                                }
                            }
                            if settings.finance_enabled {
                                Link {to: super::domains::route(Route::Checkout {slug:settings.slug.clone(),item:item.id.clone()}),class:"site-action w-full sm:w-auto","Comprar"}
                            } else if let Some(url) = settings.whatsapp_product_link(&item.name, item.display_id(), &item.id) {
                                a { href: url, class: "site-action w-full sm:w-auto", "Entrar em contato" }
                            } else {
                                Link { to: super::domains::route(Route::PublicContact { slug: settings.slug.clone() }), class: "site-action w-full sm:w-auto", "Entrar em contato" }
                            }
                        }
                    }
                }
    }
}

#[component]
fn ProductGallery(slug: String, item: Item) -> Element {
    let mut selected = use_signal(|| 0usize);
    rsx! {
        div { class: "min-w-0",
            if let Some(image) = item.images.get(selected()).or_else(|| item.images.first()) {
                PublicPhoto { slug: slug.clone(), item: item.id.clone(), image: image.clone(), alt: format!("{} — imagem {}", item.name, selected()+1), eager: true, class: "aspect-[4/3] w-full rounded-2xl bg-white object-contain ring-1 ring-black/5" }
            } else {
                div { class: "grid aspect-[4/3] place-items-center rounded-2xl bg-black/5 text-sm text-portfolio-ink/50", "Sem imagem" }
            }
            if item.images.len() > 1 {
                div { class: "mt-4 flex gap-3 overflow-x-auto p-1", role: "group", aria_label: "Galeria de imagens",
                    for (index, image) in item.images.iter().enumerate() {
                        button { class: if selected() == index { "site-thumbnail border-portfolio-accent" } else { "site-thumbnail border-transparent hover:border-black/20" }, aria_label: format!("Ver imagem {}", index+1), aria_pressed: selected() == index, onclick: move |_| selected.set(index),
                            PublicPhoto { slug: slug.clone(), item: item.id.clone(), image: image.clone(), alt: format!("Miniatura {} de {}", index+1, item.name), class: "aspect-square h-full w-full rounded object-contain" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PublicPhoto(
    slug: String,
    item: String,
    image: String,
    alt: String,
    #[props(default = false)] eager: bool,
    #[props(default = "aspect-[4/3] w-full bg-white object-contain".into())] class: String,
) -> Element {
    let data = use_server_future(use_reactive(
        (&slug, &item, &image),
        |(slug, item, image)| super::api::public_photo(slug, item, image),
    ))?;
    rsx! {
        match &*data.read() {
            Some(Ok(photo)) => rsx! { img { class, src: photo.preview.clone(), alt, loading: if eager { "eager" } else { "lazy" }, decoding: "async" } },
            _ => rsx! { div { class: "grid place-items-center bg-black/5 {class}", span { class: "p-3 text-center text-xs text-portfolio-ink/50", "Imagem indisponível" } } },
        }
    }
}

#[component]
fn Unavailable() -> Element {
    #[cfg(feature = "server")]
    dioxus::fullstack::FullstackContext::commit_http_status(http::StatusCode::NOT_FOUND, None);
    rsx! {
        document::Title { "Página não encontrada" }
        document::Meta { name: "robots", content: "noindex,nofollow" }
        main { class: "auth-page",
            h1 { "Página não encontrada" }
            p { "Este conteúdo não está disponível no momento." }
            Link { to: Route::Home {}, class: "button secondary", "Ir para a Milacan" }
        }
    }
}

/// Private visual proof using the same components/styles as the published home page.
#[component]
pub fn PortfolioPreview(theme: String, palette: String) -> Element {
    let data = use_server_future(use_reactive((&theme, &palette), |(theme, palette)| {
        super::api::preview_site(theme, palette)
    }))?;
    let loaded = data.suspend()?;
    rsx! {
        document::Title { "Pré-visualização do Portfólio" }
        document::Meta { name: "robots", content: "noindex,nofollow" }
        match loaded() {
            Ok((mut settings, mut categories, mut items)) => {
                let example = items.is_empty();
                if settings.logo.trim().is_empty() {
                    settings.logo = "Sua marca".into();
                }
                if example {
                    categories = vec![
                        Category {
                            id: "preview-example".into(),
                            name: "Peças e experiências".into(),
                            parent_id: None,
                        },
                    ];
                    items = [
                        (
                            "Peça autoral",
                            "Design que traz personalidade para o seu espaço.",
                            "vase",
                        ),
                        (
                            "Mesa de trabalho",
                            "Detalhes pensados para o seu dia a dia.",
                            "desk",
                        ),
                    ]
                        .into_iter()
                        .map(|(name, description, art)| Item {
                            id: format!("preview-{art}"),
                            name: name.into(),
                            description: description.into(),
                            category_id: "preview-example".into(),
                            kind: "product".into(),
                            active: true,
                            published: true,
                            images: vec![format!("preview-art-{art}")],
                            ..Item::default()
                        })
                        .collect();
                }
                rsx! {
                    if example {
                        p { class: "m-0 bg-slate-100 px-4 py-2 text-center text-xs text-slate-500",
                            "Exemplo ilustrativo · Seus produtos e serviços aparecerão aqui"
                        }
                    }
                    div { inert: true,
                        PortfolioFrame { settings: settings.clone(), active: "home",
                            PortfolioHero {
                                eyebrow: "PRODUTOS E SERVIÇOS",
                                title: settings.logo.clone(),
                                description: format!("Explore nosso catálogo e conheça o que {} oferece.", settings.logo),
                            }
                            PublicCatalog {
                                slug: settings.slug,
                                categories,
                                items,
                                preview: true,
                            }
                        }
                    }
                }
            }
            Err(_) => rsx! {
                main { class: "p-6 text-center text-sm text-slate-500",
                    "Entre na sua conta para visualizar este template."
                }
            },
        }
    }
}
#[component]
fn PreviewPhoto(image: String, alt: String) -> Element {
    if image.starts_with("preview-art-") {
        return rsx! {
            ExampleArt { desk: image.ends_with("desk"), alt }
        };
    }
    let data = use_server_future(use_reactive((&image,), |(image,)| super::api::photo(image)))?;
    rsx! {
        match &*data.read() {
            Some(Ok(photo)) => rsx! {
                img {
                    src: photo.preview.clone(),
                    alt,
                    class: "aspect-[4/3] w-full bg-white object-contain",
                    decoding: "async",
                }
            },
            _ => rsx! {
                div { class: "grid aspect-[4/3] place-items-center bg-black/5 text-xs text-portfolio-ink/50",
                    "Carregando imagem…"
                }
            },
        }
    }
}
#[component]
fn ExampleArt(desk: bool, alt: String) -> Element {
    rsx! {
        svg {
            view_box: "0 0 400 300",
            role: "img",
            "aria-label": alt,
            class: "aspect-[4/3] w-full bg-portfolio-surface",
            ellipse {
                cx: "200",
                cy: "253",
                rx: "108",
                ry: "14",
                fill: "var(--accent)",
                opacity: ".08",
            }
            if desk {
                path {
                    d: "M112 140 L112 245 M284 140 L284 245 M118 238 L112 245 M278 238 L284 245",
                    stroke: "var(--portfolio-text)",
                    stroke_width: "12",
                    stroke_linecap: "round",
                }
                path {
                    d: "M80 122 L270 104 L320 140 L120 163 Z",
                    fill: "var(--accent)",
                    opacity: ".85",
                }
                path {
                    d: "M120 163 L320 140 L320 151 L120 174 L80 133 L80 122 Z",
                    fill: "var(--accent)",
                }
            } else {
                path {
                    d: "M200 139 Q175 87 146 68 M199 143 Q214 84 248 48 M200 147 L203 48",
                    fill: "none",
                    stroke: "var(--accent)",
                    stroke_width: "5",
                    opacity: ".7",
                }
                ellipse {
                    cx: "153",
                    cy: "77",
                    rx: "30",
                    ry: "12",
                    transform: "rotate(30 153 77)",
                    fill: "var(--accent)",
                    opacity: ".65",
                }
                ellipse {
                    cx: "239",
                    cy: "67",
                    rx: "31",
                    ry: "12",
                    transform: "rotate(-42 239 67)",
                    fill: "var(--accent)",
                    opacity: ".45",
                }
                path {
                    d: "M160 143 Q136 180 150 228 Q153 248 200 250 Q247 248 250 228 Q264 180 240 143 Z",
                    fill: "var(--accent)",
                    opacity: ".8",
                }
                ellipse {
                    cx: "200",
                    cy: "143",
                    rx: "40",
                    ry: "10",
                    fill: "var(--accent)",
                }
            }
        }
    }
}
