use dioxus::prelude::*;
use numamatsu_portfolio::{
    catalog::domain::{Category, Item},
    publication::domain::Settings,
};

#[component]
pub fn Portfolio(#[props(default="items".to_owned())] initial_tab: String) -> Element {
    let access = use_server_future(crate::modules::api::list)?;
    let mut tab = use_signal(|| initial_tab);
    let loaded = access.suspend()?;
    if !loaded().as_ref().is_ok_and(|ms| {
        ms.iter()
            .any(|m| m.manifest.key == "portfolio" && m.usable())
    }) {
        return rsx! {
            numamatsu_ui::Empty {
                title: "Portfólio indisponível",
                description: "Selecione um plano compatível e ative o módulo na página Módulos.",
            }
        };
    }
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "PORTFÓLIO" }
            h1 { "Seu catálogo. Sua identidade." }
            p { "Organize produtos e serviços e escolha o que apresentar ao público." }
        }
        nav { class: "module-tabs", aria_label: "Portfólio",
            for (key, label) in [
                ("items", "Catálogo"),
                ("categories", "Categorias"),
                ("settings", "Site e configurações"),
            ]
            {
                button {
                    class: if tab() == key { "button primary" } else { "button secondary" },
                    onclick: move |_| tab.set(key.into()),
                    "{label}"
                }
            }
        }
        if tab() == "items" {
            Catalog {}
        } else if tab() == "categories" {
            Categories {}
        } else {
            Configuration {}
        }
    }
}
#[component]
pub fn PortfolioSettings() -> Element {
    rsx! {
        Portfolio { initial_tab: "settings" }
    }
}
#[component]
fn Catalog() -> Element {
    let mut data = use_server_future(super::api::items)?;
    let categories = use_server_future(super::api::categories)?;
    let mut editing = use_signal(|| None::<Item>);
    let mut message = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut deleting = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let cats = categories
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {
        div { class: "row-heading section-heading",
            h2 { "Produtos e serviços" }
            button {
                class: "button primary",
                onclick: move |_| editing.set(Some(Item::new())),
                "Adicionar item"
            }
        }
        numamatsu_ui::Notice { message: message() }
        label { class: "search",
            "Buscar no catálogo"
            input {
                r#type: "search",
                value: search(),
                oninput: move |e| search.set(e.value()),
            }
        }
        match &*data.read() {
            Some(Ok(items)) => rsx! {
                if items.is_empty() {
                    numamatsu_ui::Empty {
                        title: "Comece seu catálogo",
                        description: "Crie uma categoria e adicione seu primeiro produto ou serviço.",
                    }
                }
                div { class: "catalog-grid",
                    for item in items.iter().filter(|i| i.name.to_lowercase().contains(&search().to_lowercase())) {
                        article { class: "card product-card",
                            if let Some(image) = item.images.first() {
                                Photo { id: image.clone() }
                            }
                            div { class: "product-copy",
                                span { class: "badge",
                                    if item.kind == "service" {
                                        "Serviço"
                                    } else {
                                        "Produto"
                                    }
                                }
                                h2 { "{item.name}" }
                                p { class: "clamp-description", "{item.description}" }
                                small {
                                    if item.active {
                                        "Ativo"
                                    } else {
                                        "Inativo"
                                    }
                                    " · "
                                    if item.published {
                                        "Selecionado para o site"
                                    } else {
                                        "Somente interno"
                                    }
                                }
                                div { class: "actions",
                                    button {
                                        class: "button secondary",
                                        onclick: {
                                            let i = item.clone();
                                            move |_| editing.set(Some(i.clone()))
                                        },
                                        "Editar"
                                    }
                                    button {
                                        class: "button danger",
                                        onclick: {
                                            let id = item.id.clone();
                                            move |_| deleting.set(Some(id.clone()))
                                        },
                                        "Excluir"
                                    }
                                }
                            }
                        }
                    }
                }
            },
            Some(Err(e)) => rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            },
            None => rsx! {
                p { "Carregando catálogo…" }
            },
        }
        if let Some(id) = deleting() {
            div {
                class: "card confirmation",
                role: "alertdialog",
                aria_label: "Excluir item",
                p { "Excluir este item e suas imagens? Essa ação não pode ser desfeita." }
                div { class: "actions",
                    button {
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| deleting.set(None),
                        "Cancelar"
                    }
                    button {
                        class: "button danger",
                        disabled: busy(),
                        onclick: move |_| {
                            let id = id.clone();
                            async move {
                                busy.set(true);
                                let result = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::remove_item(id, csrf).await
                                }
                                    .await;
                                match result {
                                    Ok(()) => {
                                        deleting.set(None);
                                        data.restart();
                                    }
                                    Err(e) => message.set(e.to_string()),
                                }
                                busy.set(false);
                            }
                        },
                        "Confirmar exclusão"
                    }
                }
            }
        }
        if let Some(item) = editing() {
            ItemForm {
                key: "{item.id}",
                initial: item,
                categories: cats,
                onclose: move |_| editing.set(None),
                onsaved: move |_| {
                    editing.set(None);
                    data.restart();
                },
            }
        }
    }
}
#[component]
fn Photo(id: String) -> Element {
    let data = use_server_future(move || super::api::photo(id.clone()))?;
    rsx! {
        if let Some(Ok(photo)) = &*data.read() {
            img {
                class: "product-image",
                src: photo.preview.clone(),
                alt: "Imagem do produto ou serviço",
                loading: "lazy",
            }
        } else {
            div { class: "image-placeholder", "Imagem" }
        }
    }
}
#[component]
fn ItemForm(
    initial: Item,
    categories: Vec<Category>,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let mut item = use_signal(|| initial);
    let mut price = use_signal(|| {
        item()
            .price
            .map(|p| format!("{}.{:02}", p / 100, p % 100))
            .unwrap_or_default()
    });
    let mut stock = use_signal(|| item().stock.map(|v| v.to_string()).unwrap_or_default());
    let mut busy = use_signal(|| false);
    let mut uploading = use_signal(|| false);
    let mut message = use_signal(String::new);
    rsx! {
        div { class: "modal-backdrop",
            div {
                class: "modal wide-modal",
                role: "dialog",
                aria_modal: true,
                aria_label: "Editar item",
                div { class: "row-heading",
                    h2 {
                        if item().id.is_empty() {
                            "Adicionar item"
                        } else {
                            "Editar item"
                        }
                    }
                    button {
                        class: "button secondary",
                        disabled: busy() || uploading(),
                        onclick: move |_| onclose.call(()),
                        "Fechar"
                    }
                }
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        async move {
                            busy.set(true);
                            message.set(String::new());
                            let result = async {
                                let mut draft = item();
                                draft.price = if price().trim().is_empty() {
                                    None
                                } else {
                                    Some(parse_price(&price()).map_err(ServerFnError::new)?)
                                };
                                draft.stock = if stock().trim().is_empty() {
                                    None
                                } else {
                                    Some(
                                        stock()
                                            .parse::<i64>()
                                            .map_err(|_| ServerFnError::new("Estoque inválido."))?,
                                    )
                                };
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::save_item(draft, csrf).await
                            }
                                .await;
                            match result {
                                Ok(()) => onsaved.call(()),
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    fieldset { disabled: busy() || uploading(),
                        legend { "Dados principais" }
                        div { class: "form-grid",
                            label {
                                "Nome *"
                                input {
                                    required: true,
                                    maxlength: 200,
                                    value: item().name,
                                    oninput: move |e| item.write().name = e.value(),
                                }
                            }
                            label {
                                "Tipo"
                                select {
                                    value: item().kind,
                                    onchange: move |e| item.write().kind = e.value(),
                                    option { value: "product", "Produto" }
                                    option { value: "service", "Serviço" }
                                }
                            }
                            label {
                                "Categoria *"
                                select {
                                    required: true,
                                    value: item().category_id,
                                    onchange: move |e| {
                                        let mut i = item.write();
                                        i.category_id = e.value();
                                        i.subcategory_id = None;
                                    },
                                    option { value: "", "Selecione" }
                                    for c in categories.iter().filter(|c| c.parent_id.is_none()) {
                                        option { value: "{c.id}", "{c.name}" }
                                    }
                                }
                            }
                            label {
                                "Subcategoria"
                                select {
                                    value: item().subcategory_id.unwrap_or_default(),
                                    onchange: move |e| {
                                        item.write().subcategory_id = if e.value().is_empty() {
                                            None
                                        } else {
                                            Some(e.value())
                                        };
                                    },
                                    option { value: "", "Sem subcategoria" }
                                    for c in categories
                                        .iter()
                                        .filter(|c| c.parent_id.as_deref() == Some(item().category_id.as_str()))
                                    {
                                        option { value: "{c.id}", "{c.name}" }
                                    }
                                }
                            }
                        }
                        label {
                            "Descrição *"
                            textarea {
                                required: true,
                                maxlength: 12000,
                                rows: 5,
                                value: item().description,
                                oninput: move |e| item.write().description = e.value(),
                            }
                        }
                    }
                    fieldset { disabled: busy() || uploading(),
                        legend { "Imagens *" }
                        small { "PNG, JPEG ou WebP · até 5 MB por imagem · até 4096 × 4096 pixels" }
                        input {
                            r#type: "file",
                            accept: "image/png,image/jpeg,image/webp",
                            multiple: true,
                            onchange: move |e| async move {
                                let files = e.files();
                                uploading.set(true);
                                message.set(String::new());
                                for file in files {
                                    let result = async {
                                        if file.size() > 5 * 1024 * 1024 {
                                            return Err(ServerFnError::new("Cada imagem deve ter até 5 MB."));
                                        }
                                        let bytes = file
                                            .read_bytes()
                                            .await
                                            .map_err(|_| ServerFnError::new(
                                                "Não foi possível ler a imagem.",
                                            ))?;
                                        if bytes.is_empty() || bytes.len() > 5 * 1024 * 1024 {
                                            return Err(ServerFnError::new("Cada imagem deve ter até 5 MB."));
                                        }
                                        let csrf = crate::identity::api::csrf().await?;
                                        let mut upload = None;
                                        let total = bytes.len().div_ceil(64 * 1024);
                                        for (index, chunk) in bytes.chunks(64 * 1024).enumerate() {
                                            let id = super::api::upload(
                                                    upload,
                                                    chunk.to_vec(),
                                                    index + 1 == total,
                                                    csrf.clone(),
                                                )
                                                .await?;
                                            upload = Some(id);
                                        }
                                        Ok::<String, ServerFnError>(upload.unwrap_or_default())
                                    }
                                        .await;
                                    match result {
                                        Ok(id) => item.write().images.push(id),
                                        Err(e) => {
                                            message.set(e.to_string());
                                            break;
                                        }
                                    }
                                }
                                uploading.set(false);
                            },
                        }
                        if uploading() {
                            p { "Enviando e processando imagens…" }
                        }
                        div { class: "image-grid",
                            for id in item().images {
                                div { class: "image-tile",
                                    Photo { id: id.clone() }
                                    button {
                                        r#type: "button",
                                        class: "button secondary",
                                        onclick: move |_| item.write().images.retain(|i| i != &id),
                                        "Remover imagem"
                                    }
                                }
                            }
                        }
                    }
                    fieldset { disabled: busy() || uploading(),
                        legend { "Informações opcionais" }
                        div { class: "form-grid",
                            label {
                                "SKU"
                                input {
                                    maxlength: 100,
                                    value: item().sku,
                                    oninput: move |e| item.write().sku = e.value(),
                                }
                            }
                            label {
                                "Cores"
                                input {
                                    maxlength: 500,
                                    value: item().colors,
                                    oninput: move |e| item.write().colors = e.value(),
                                }
                            }
                            label {
                                "Preço (R$)"
                                input {
                                    inputmode: "decimal",
                                    placeholder: "Opcional",
                                    value: price(),
                                    oninput: move |e| price.set(e.value()),
                                }
                            }
                            if item().kind == "product" {
                                label {
                                    "Unidades em estoque"
                                    input {
                                        r#type: "number",
                                        min: 0,
                                        value: stock(),
                                        oninput: move |e| stock.set(e.value()),
                                    }
                                }
                            }
                        }
                        label {
                            "Tipos, medidas e outros atributos"
                            textarea {
                                maxlength: 4000,
                                rows: 3,
                                value: item().variants,
                                oninput: move |e| item.write().variants = e.value(),
                            }
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: item().active,
                                onchange: move |e| item.write().active = e.checked(),
                            }
                            "Item ativo"
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: item().published,
                                onchange: move |e| item.write().published = e.checked(),
                            }
                            "Exibir no site público"
                        }
                    }
                    numamatsu_ui::Notice { message: message() }
                    button {
                        class: "button primary full",
                        disabled: busy() || uploading() || item().images.is_empty(),
                        if busy() {
                            "Salvando…"
                        } else {
                            "Salvar item"
                        }
                    }
                }
            }
        }
    }
}
fn parse_price(raw: &str) -> Result<i64, String> {
    let normalized = raw.trim().replace(',', ".");
    let parts: Vec<_> = normalized.split('.').collect();
    if parts.len() > 2
        || parts[0].is_empty()
        || !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
        || parts.get(1).is_some_and(|p| p.len() > 2)
    {
        return Err("Preço inválido. Use até duas casas decimais.".into());
    }
    let whole = parts[0].parse::<i64>().map_err(|_| "Preço inválido.")?;
    let cents = parts
        .get(1)
        .map(|p| format!("{p:0<2}").parse::<i64>().unwrap_or(0))
        .unwrap_or(0);
    whole
        .checked_mul(100)
        .and_then(|v| v.checked_add(cents))
        .ok_or_else(|| "Preço inválido.".into())
}
#[component]
fn Categories() -> Element {
    let mut data = use_server_future(super::api::categories)?;
    let mut category = use_signal(Category::default);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut deleting = use_signal(|| None::<String>);
    let cats = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {
        div { class: "split-grid",
            form {
                class: "card",
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        busy.set(true);
                        let r = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::api::save_category(category(), csrf).await
                        }
                            .await;
                        match r {
                            Ok(()) => {
                                category.set(Category::default());
                                data.restart();
                                message.set(String::new());
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    }
                },
                h2 {
                    if category().id.is_empty() {
                        "Nova categoria"
                    } else {
                        "Editar categoria"
                    }
                }
                label {
                    "Nome"
                    input {
                        required: true,
                        maxlength: 120,
                        value: category().name,
                        oninput: move |e| category.write().name = e.value(),
                    }
                }
                label {
                    "Categoria principal"
                    select {
                        value: category().parent_id.unwrap_or_default(),
                        onchange: move |e| {
                            category.write().parent_id = if e.value().is_empty() {
                                None
                            } else {
                                Some(e.value())
                            };
                        },
                        option { value: "", "Nenhuma — categoria principal" }
                        for c in cats.iter().filter(|c| c.parent_id.is_none() && c.id != category().id) {
                            option { value: "{c.id}", "{c.name}" }
                        }
                    }
                }
                div { class: "actions",
                    button { class: "button primary", disabled: busy(), "Salvar categoria" }
                    button {
                        r#type: "button",
                        class: "button secondary",
                        onclick: move |_| category.set(Category::default()),
                        "Limpar"
                    }
                }
            }
            div { class: "card",
                h2 { "Categorias e subcategorias" }
                for c in &cats {
                    div { class: if c.parent_id.is_some() { "category-row subcategory-row" } else { "category-row" },
                        span { "{c.name}" }
                        div { class: "actions",
                            button {
                                class: "button secondary",
                                onclick: {
                                    let c = c.clone();
                                    move |_| category.set(c.clone())
                                },
                                "Editar"
                            }
                            button {
                                class: "button danger",
                                onclick: {
                                    let id = c.id.clone();
                                    move |_| deleting.set(Some(id.clone()))
                                },
                                "Excluir"
                            }
                        }
                    }
                }
                if cats.is_empty() {
                    p { class: "muted", "Você ainda não criou categorias." }
                }
            }
        }
        if let Some(id) = deleting() {
            div { class: "card confirmation",
                p {
                    "Excluir esta categoria? Categorias com itens ou subcategorias precisam ser reorganizadas antes."
                }
                div { class: "actions",
                    button {
                        class: "button secondary",
                        onclick: move |_| deleting.set(None),
                        "Cancelar"
                    }
                    button {
                        class: "button danger",
                        disabled: busy(),
                        onclick: move |_| {
                            let id = id.clone();
                            async move {
                                busy.set(true);
                                let r = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::remove_category(id, csrf).await
                                }
                                    .await;
                                match r {
                                    Ok(()) => {
                                        deleting.set(None);
                                        data.restart();
                                    }
                                    Err(e) => message.set(e.to_string()),
                                }
                                busy.set(false);
                            }
                        },
                        "Confirmar exclusão"
                    }
                }
            }
        }
        numamatsu_ui::Notice { message: message() }
        if let Some(Err(e)) = &*data.read() {
            numamatsu_ui::Notice { message: e.to_string() }
        }
    }
}
#[component]
fn Configuration() -> Element {
    let data = use_server_future(super::api::settings)?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok(s) => rsx! {
            SettingsForm { initial: s.clone() }
        },
        Err(e) => rsx! {
            numamatsu_ui::Notice { message: e.to_string() }
        },
    }
}
#[component]
fn SettingsForm(initial: Settings) -> Element {
    let mut s = use_signal(|| initial);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        form {
            class: "card",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_settings(s(), csrf).await
                    }
                        .await;
                    match r {
                        Ok(()) => message.set("Configurações salvas.".into()),
                        Err(e) => message.set(e.to_string()),
                    }
                    busy.set(false);
                }
            },
            h2 { "Identidade do seu site" }
            div { class: "form-grid",
                label {
                    "Nome da marca"
                    input {
                        required: true,
                        maxlength: 100,
                        value: s().logo,
                        oninput: move |e| s.write().logo = e.value(),
                    }
                }
                label {
                    "Endereço do Portfólio"
                    input {
                        required: true,
                        minlength: 3,
                        maxlength: 60,
                        pattern: "[a-z0-9-]+",
                        placeholder: "seu-negocio",
                        value: s().slug,
                        oninput: move |e| s.write().slug = e.value(),
                    }
                }
            }
            p { class: "public-url",
                "URL: "
                code { "/p/{s().slug}" }
            }
            if !s().slug.is_empty() {
                a {
                    href: format!("/p/{}", s().slug),
                    target: "_blank",
                    rel: "noopener",
                    class: "button secondary",
                    "Abrir Portfólio"
                }
            }
            div { class: "form-grid",
                label {
                    "Template"
                    select {
                        value: s().theme,
                        onchange: move |e| s.write().theme = e.value(),
                        option { value: "executive", "Executivo" }
                        option { value: "minimal", "Minimalista" }
                    }
                }
                label {
                    "Paleta profissional"
                    select {
                        value: s().palette,
                        onchange: move |e| s.write().palette = e.value(),
                        option { value: "graphite", "Grafite · branco e preto" }
                        option { value: "ocean", "Oceano · azul e ciano" }
                        option { value: "champagne", "Champagne · areia e dourado" }
                    }
                }
            }
            label {
                "Sobre"
                textarea {
                    maxlength: 6000,
                    rows: 4,
                    value: s().about,
                    oninput: move |e| s.write().about = e.value(),
                }
            }
            label {
                "Contato"
                textarea {
                    maxlength: 2000,
                    rows: 3,
                    value: s().contact,
                    oninput: move |e| s.write().contact = e.value(),
                }
            }
            fieldset {
                legend { "Privacidade dos dados" }
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: s().hide_price,
                        onchange: move |e| s.write().hide_price = e.checked(),
                    }
                    "Ocultar preços"
                }
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: s().hide_stock,
                        onchange: move |e| s.write().hide_stock = e.checked(),
                    }
                    "Ocultar estoque"
                }
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: s().hide_sku,
                        onchange: move |e| s.write().hide_sku = e.checked(),
                    }
                    "Ocultar SKU"
                }
            }
            numamatsu_ui::Notice {
                message: message(),
                success: message() == "Configurações salvas.",
            }
            button { class: "button primary", disabled: busy(), "Salvar configurações" }
        }
    }
}

#[component]
pub fn PublicPortfolio(slug: String) -> Element {
    let request_slug = slug.clone();
    let data = use_server_future(move || super::api::public_site(request_slug.clone()))?;
    let mut selected = use_signal(String::new);
    let loaded = data.suspend()?;
    match loaded() {
        Ok((settings, categories, items)) => rsx! {
            document::Title { "{settings.logo} · Portfólio" }
            div { class: format!("portfolio-site theme-{} palette-{}", settings.theme, settings.palette),
                header { class: "portfolio-header",
                    a { href: format!("/p/{slug}"), class: "brand", "{settings.logo}" }
                    nav {
                        a { href: "#catalogo", "Catálogo" }
                        a { href: "#sobre", "Sobre" }
                        a { href: "#contato", "Contato" }
                    }
                }
                section { class: "portfolio-hero",
                    p { class: "eyebrow", "PRODUTOS E SERVIÇOS" }
                    h1 { "Design, qualidade e possibilidades." }
                    p { "Conheça o que {settings.logo} oferece." }
                }
                main { id: "catalogo", class: "portfolio-content",
                    nav { class: "module-tabs", aria_label: "Categorias",
                        button {
                            class: if selected().is_empty() { "button primary" } else { "button secondary" },
                            onclick: move |_| selected.set(String::new()),
                            "Todos"
                        }
                        for c in categories {
                            button {
                                class: if selected() == c.id { "button primary" } else { "button secondary" },
                                onclick: {
                                    let id = c.id.clone();
                                    move |_| selected.set(id.clone())
                                },
                                "{c.name}"
                            }
                        }
                    }
                    div { class: "catalog-grid",
                        for item in items
                            .iter()
                            .filter(|i| {
                                selected().is_empty() || i.category_id == selected()
                                    || i.subcategory_id.as_deref() == Some(selected().as_str())
                            })
                        {
                            article { class: "card product-card",
                                if let Some(image) = item.images.first() {
                                    PublicPhoto {
                                        slug: slug.clone(),
                                        item: item.id.clone(),
                                        image: image.clone(),
                                    }
                                }
                                div { class: "product-copy",
                                    h2 { "{item.name}" }
                                    p { "{item.description}" }
                                    if let Some(price) = item.price {
                                        p { class: "product-price", "R$ {price/100},{price%100:02}" }
                                    }
                                    if let Some(stock) = item.stock {
                                        small { "Estoque: {stock}" }
                                    }
                                    if !item.sku.is_empty() {
                                        small { "SKU: {item.sku}" }
                                    }
                                    if !item.colors.is_empty() {
                                        p { "Cores: {item.colors}" }
                                    }
                                    if !item.variants.is_empty() {
                                        p { "{item.variants}" }
                                    }
                                    if item.images.len() > 1 {
                                        details {
                                            summary { "Ver mais imagens" }
                                            div { class: "image-grid",
                                                for image in item.images.iter().skip(1) {
                                                    PublicPhoto {
                                                        slug: slug.clone(),
                                                        item: item.id.clone(),
                                                        image: image.clone(),
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if items.is_empty() {
                        p { class: "muted", "Novidades em breve." }
                    }
                    section { id: "sobre", class: "card public-section",
                        h2 { "Sobre" }
                        p { "{settings.about}" }
                    }
                    section { id: "contato", class: "card public-section",
                        h2 { "Contato" }
                        p { "{settings.contact}" }
                    }
                }
                footer { class: "portfolio-footer", "{settings.logo}" }
            }
        },
        Err(_) => {
            rsx! {
                main { class: "auth-page",
                    h1 { "Portfólio indisponível" }
                    p { "Este endereço não está publicado no momento." }
                }
            }
        }
    }
}
#[component]
fn PublicPhoto(slug: String, item: String, image: String) -> Element {
    let data = use_server_future(move || {
        super::api::public_photo(slug.clone(), item.clone(), image.clone())
    })?;
    rsx! {
        if let Some(Ok(photo)) = &*data.read() {
            img {
                class: "product-image",
                src: photo.preview.clone(),
                alt: "Produto ou serviço",
                loading: "lazy",
            }
        }
    }
}
