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
                description: "Solicite a liberação ao administrador e ative o módulo na página Módulos.",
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
                    key: "{key}",
                    r#type: "button",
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
    let mut cursor = use_signal(|| None::<String>);
    let mut previous = use_signal(Vec::<Option<String>>::new);
    let mut search = use_signal(String::new);
    let mut data = use_server_future(move || {
        super::api::items(numamatsu_portfolio::catalog::domain::PageQuery {
            cursor: cursor(),
            search: search(),
            ..Default::default()
        })
    })?;
    let categories = use_server_future(super::api::categories)?;
    let mut editing = use_signal(|| None::<Item>);
    let mut message = use_signal(String::new);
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
                oninput: move |e| { previous.write().clear(); cursor.set(None); search.set(e.value()); },
            }
        }
        match &*data.read() {
            Some(Ok(page)) => rsx! {
                if page.items.is_empty() {
                    numamatsu_ui::Empty {
                        title: "Comece seu catálogo",
                        description: "Crie uma categoria e adicione seu primeiro produto ou serviço.",
                    }
                }
                div { class: "catalog-grid",
                    for item in &page.items {
                        article { key: "{item.id}", class: "card product-card",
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
                nav { class: "actions", aria_label: "Páginas do catálogo",
                    button { class: "button secondary", disabled: previous.read().is_empty(), onclick: move |_| {
                        let prior = previous.write().pop();
                        if let Some(prior) = prior { cursor.set(prior); }
                    }, "Anterior" }
                    button { class: "button secondary", disabled: page.next_cursor.is_none(), onclick: {
                        let next = page.next_cursor.clone();
                        move |_| { if let Some(next) = next.clone() { previous.write().push(cursor()); cursor.set(Some(next)); } }
                    }, "Próxima" }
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
    let data = use_resource(use_reactive((&id,), |(id,)| super::api::photo(id)));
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
    let original_images = use_signal(|| initial.images.clone());
    let mut item = use_signal(|| initial);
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
                        onclick: move |_|async move {busy.set(true);let unused:Vec<_>=item().images.into_iter().filter(|id|!original_images().contains(id)).collect();if !unused.is_empty(){if let Ok(csrf)=crate::identity::api::csrf().await{let _=super::api::discard_images(unused,csrf).await;}}onclose.call(());},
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
                                let draft = item();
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
                                "ID automático"
                                input {
                                    readonly: true,
                                    value: if item().id.is_empty() { "Gerado automaticamente ao salvar".to_owned() } else { item().id },
                                    class: "font-mono text-xs",
                                }
                                small { "Identificador único gerado pela plataforma. Não pode ser alterado." }
                            }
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
                                "Tipo *"
                                select {
                                    required: true,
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
                        legend { "Imagens (opcional)" }
                        small { "Até 12 imagens · PNG, JPEG ou WebP · até 5 MB · até 4096 × 4096 pixels" }
                        input {
                            r#type: "file",
                            accept: "image/png,image/jpeg,image/webp",
                            multiple: true,
                            onchange: move |e| async move {
                                let files = e.files();
                                uploading.set(true);
                                message.set(String::new());
                                for file in files {
                                    if item().images.len()>=numamatsu_portfolio::catalog::domain::MAX_ITEM_IMAGES{message.set("Use até 12 imagens por item.".into());break}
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
                                div { key: "{id}", class: "image-tile",
                                    Photo { id: id.clone() }
                                    button {
                                        r#type: "button",
                                        class: "button secondary",
                                        onclick: move |_| {let id=id.clone();async move {item.write().images.retain(|i|i!=&id);if !original_images().contains(&id){if let Ok(csrf)=crate::identity::api::csrf().await{let _=super::api::discard_images(vec![id],csrf).await;}}}},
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
                                "Cores"
                                input {
                                    maxlength: 500,
                                    value: item().colors,
                                    oninput: move |e| item.write().colors = e.value(),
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
                        disabled: busy() || uploading(),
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
            super::domains::DomainManager {}
        },
        Err(e) => rsx! {
            numamatsu_ui::Notice { message: e.to_string() }
        },
    }
}
#[component]
fn SettingsForm(initial: Settings) -> Element {
    let custom_selected = use_signal(|| None::<String>);
    let custom_pages = use_signal(Vec::<numamatsu_portfolio::templates::domain::PageInfo>::new);
    let mut ready = use_signal(|| !initial.slug.is_empty() && !initial.logo.is_empty());
    let mut revision = use_signal(|| 0_u32);
    let mut s = use_signal(|| initial);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        crate::template_studio::client::CustomerTemplates { selected: custom_selected, pages:custom_pages, ready: ready(), revision:revision() }
        if !s().slug.is_empty() {
            a {href:format!("/p/{}",s().slug),target:"_blank",rel:"noopener noreferrer",class:"button secondary mb-5","Visualizar portfólio"}
        }
        form {
            class: "card mt-6",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    message.set(String::new());
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_settings(s(), csrf).await
                    }
                        .await;
                    match r {
                        Ok(()) => {
                            message.set("Configurações salvas.".into());
                            ready.set(true);
                            revision.set(revision() + 1);
                        }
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
            div { class: "public-url space-y-2",
                p { class: "m-0 text-sm font-medium", "Páginas do seu Portfólio" }
                if custom_selected().is_some(){
                    for page in custom_pages().into_iter().filter(|page|!page.item_detail){
                        p {key:"{page.id}",class:"m-0 flex flex-wrap gap-x-2 gap-y-1 text-sm",
                            span{"{page.name}:"}
                            code{if page.slug.is_empty(){"/p/{s().slug}"}else{"/p/{s().slug}/{page.slug}"}}
                        }
                    }
                }else{
                for (label, suffix) in [("Início", ""), ("Sobre", "/sobre"), ("Contato", "/contato")] {
                    p { class: "m-0 flex flex-wrap gap-x-2 gap-y-1 text-sm",
                        span { "{label}:" }
                        code { "/p/{s().slug}{suffix}" }
                    }
                }
                }
                p { class: "m-0 text-xs text-slate-500",
                    "Produtos e serviços publicados ganham uma página própria com todos os detalhes."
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
            label {
                "WhatsApp de contato"
                input {
                    r#type: "tel",
                    maxlength: 40,
                    placeholder: "5511999999999",
                    value: s().whatsapp,
                    oninput: move |e| s.write().whatsapp = e.value(),
                }
                small {
                    "Informe o código do país, DDD e número. Exemplo: 5511999999999. Aparece na página Contato e nos botões de WhatsApp dos produtos e serviços."
                }
            }
            numamatsu_ui::Notice {
                message: message(),
                success: message() == "Configurações salvas.",
            }
            button { class: "button primary", disabled: busy(), if busy() {"Salvando…"} else {"Salvar configurações"} }
        }
    }
}
