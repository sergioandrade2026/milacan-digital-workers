use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::{Design, DesignInfo, Field, Page};

#[component]
pub fn AdminTemplates() -> Element {
    let session: numamatsu_core::identity::domain::Session = use_context();
    let initial = use_server_future(super::api::admin_templates)?;
    let mut data = use_signal(|| {
        initial
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .cloned()
            .unwrap_or_default()
    });
    let mut selected = use_signal(|| None::<String>);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut deleting = use_signal(|| None::<String>);
    let mut search = use_signal(String::new);
    let mut new_name = use_signal(String::new);
    let mut new_description = use_signal(String::new);
    let designs = data();
    rsx! {
        if session.user.platform_admin { Link {
            to: crate::application::Route::AdminModules {
            },
            class: "mb-5 inline-flex min-h-11 items-center text-sm font-medium text-indigo-700",
            "← Módulos da plataforma"
        } }
        div { class: "page-heading",
            p { class: "eyebrow", "CONFIGURAÇÕES · PORTFÓLIO" }
            h1 { "Templates do Portfólio" }
            p { "Crie modelos com páginas HTML e campos que cada cliente pode personalizar." }
        }
        numamatsu_ui::Notice { message: message() }
        form {
            class: "mb-7 rounded-3xl border border-indigo-100 bg-white p-5 shadow-xs sm:p-7",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    let result = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_design(
                                Design {
                                    name: new_name().trim().to_owned(),
                                    description: new_description().trim().to_owned(),
                                    ..Default::default()
                                },
                                csrf,
                            )
                            .await
                    }
                        .await;
                    match result {
                        Ok(id) => {
                            selected.set(Some(id));
                            new_name.set(String::new());
                            new_description.set(String::new());
                            match super::api::admin_templates().await { Ok(items)=>data.set(items),Err(e)=>message.set(e.to_string()) }
                        }
                        Err(e) => message.set(e.to_string()),
                    }
                    busy.set(false);
                }
            },

            div { class: "mb-5 flex items-start gap-3",
                span { class: "flex size-11 shrink-0 items-center justify-center rounded-2xl bg-indigo-50 text-xl text-indigo-600",
                    "+"
                }
                div {
                    h2 { class: "!mb-1 !text-lg", "Criar novo template" }
                    p { class: "m-0 text-sm text-slate-500",
                        "Comece pelo nome. Depois adicione páginas e escolha os campos personalizáveis."
                    }
                }
            }
            div { class: "grid gap-4 sm:grid-cols-2",
                label {
                    "Nome do novo template"
                    input {
                        required: true,
                        maxlength: 100,
                        placeholder: "Ex.: Coleção contemporânea",
                        value: new_name(),
                        oninput: move |e| new_name.set(e.value()),
                    }
                }
                label {
                    "Descrição (opcional)"
                    input {
                        maxlength: 1000,
                        placeholder: "Uma breve apresentação do modelo",
                        value: new_description(),
                        oninput: move |e| new_description.set(e.value()),
                    }
                }
            }
            button {
                r#type: "submit",
                class: "button primary mt-5 min-h-11",
                disabled: busy() || new_name().trim().is_empty(),
                "Criar template"
            }
        }
        section {
            class: "min-w-0 overflow-hidden rounded-3xl border border-slate-200 bg-white shadow-xs",
            aria_label: "Modelos da plataforma",
            header { class: "flex flex-col gap-4 border-b border-slate-100 p-5 sm:flex-row sm:items-center sm:justify-between sm:p-6",
                div {
                    h2 { class: "!mb-1 !text-lg", "Biblioteca de templates" }
                    p { class: "m-0 text-sm text-slate-500",
                        "{designs.len()} modelos · Escolha uma página para conferir a prévia."
                    }
                }
                label { class: "w-full sm:max-w-64",
                    span { class: "sr-only", "Buscar template" }
                    input {
                        r#type: "search",
                        placeholder: "Buscar template…",
                        value: search(),
                        oninput: move |e| search.set(e.value()),
                    }
                }
            }
            div {
                class: "grid max-h-[80dvh] min-w-0 grid-cols-1 gap-5 overflow-y-auto overscroll-contain p-4 [scrollbar-gutter:stable] lg:grid-cols-2 sm:p-6",
                "data-template-gallery": "admin",
                for info in designs
                    .iter()
                    .filter(|i| {
                        search().is_empty()
                            || format!("{} {}", i.design.name, i.design.description)
                                .to_lowercase()
                                .contains(&search().to_lowercase())
                    })
                {
                    {
                        let id = info.design.id.clone();
                        let edit = id.clone();
                        let remove = id.clone();
                        let confirm = id.clone();
                        let design = info.design.clone();
                        rsx! {
                            article {
                                key: "{id}",
                                class: "min-w-0 self-start overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xs transition-shadow hover:shadow-md",
                                super::gallery::PagesPreview { info: info.clone() }
                                div { class: "p-5 sm:p-6",
                                    div { class: "flex flex-wrap items-center gap-2",
                                        h3 { class: "m-0 min-w-0 break-words text-lg font-semibold", "{info.design.name}" }
                                        span { class: "badge",
                                            if info.design.enabled {
                                                "Disponível"
                                            } else {
                                                "Indisponível"
                                            }
                                        }
                                    }
                                    p { class: "mt-2 text-sm text-slate-500", "{info.design.description}" }
                                    p { class: "text-xs text-slate-500",
                                        "{info.pages.len()} páginas · {info.design.fields.len()} campos · {info.uses} portfólios"
                                    }
                                    div { class: "mt-4 flex flex-wrap gap-2",
                                        button {
                                            r#type: "button",
                                            class: "button secondary",
                                            onclick: move |_| selected.set(Some(edit.clone())),
                                            "Editar e configurar"
                                        }
                                        button {
                                            r#type: "button",
                                            class: "button secondary",
                                            disabled: busy(),
                                            onclick: move |_| {
                                                let design = design.clone();
                                                async move {
                                                    busy.set(true);
                                                    let result = async {
                                                        let csrf = crate::identity::api::csrf().await?;
                                                        super::api::set_available(design.id, !design.enabled, csrf).await
                                                    }
                                                        .await;
                                                    match result {
                                                        Ok(_) => { match super::api::admin_templates().await { Ok(items)=>data.set(items),Err(e)=>message.set(e.to_string()) } },
                                                        Err(e) => message.set(e.to_string()),
                                                    }
                                                    busy.set(false);
                                                }
                                            },
                                            if info.design.enabled {
                                                "Indisponibilizar"
                                            } else {
                                                "Disponibilizar"
                                            }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "button danger",
                                            disabled: busy(),
                                            onclick: move |_| deleting.set(Some(remove.clone())),
                                            "Excluir"
                                        }
                                    }
                                    if deleting().as_deref() == Some(id.as_str()) {
                                        p { class: "mt-4 text-sm text-rose-700",
                                            "Excluir todas as páginas e campos deste template? Os portfólios que o usam voltarão ao modelo padrão."
                                        }
                                        div { class: "flex flex-wrap gap-2",
                                            button {
                                                r#type: "button",
                                                class: "button danger",
                                                disabled: busy(),
                                                onclick: move |_| {
                                                    let id = confirm.clone();
                                                    async move {
                                                        busy.set(true);
                                                        let result = async {
                                                            let csrf = crate::identity::api::csrf().await?;
                                                            super::api::delete_design(id.clone(), csrf).await
                                                        }
                                                            .await;
                                                        match result {
                                                            Ok(()) => {
                                                                if selected().as_ref() == Some(&id) {
                                                                    selected.set(None);
                                                                }
                                                                deleting.set(None);
                                                                match super::api::admin_templates().await { Ok(items)=>data.set(items),Err(e)=>message.set(e.to_string()) }
                                                            }
                                                            Err(e) => message.set(e.to_string()),
                                                        }
                                                        busy.set(false);
                                                    }
                                                },
                                                "Confirmar exclusão"
                                            }
                                            button {
                                                r#type: "button",
                                                class: "button secondary",
                                                onclick: move |_| deleting.set(None),
                                                "Cancelar"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if designs.is_empty() {
            p { class: "card text-sm text-slate-500",
                "Nenhum template criado. Os modelos Executivo e Minimalista continuam disponíveis."
            }
        }
        if let Some(info) = designs.iter().find(|d| Some(&d.design.id) == selected().as_ref()) {
            super::gallery::EditorWindow {
                title: info.design.name.clone(),
                onclose: move |_| selected.set(None),
                DesignEditor {
                    key: "{info.design.id}",
                    initial: info.clone(),
                    onchanged: move |_| { spawn(async move { match super::api::admin_templates().await { Ok(items)=>data.set(items),Err(e)=>message.set(e.to_string()) } }); },
                }
            }
        }
    }
}

#[component]
fn DesignEditor(initial: DesignInfo, onchanged: EventHandler<()>) -> Element {
    let category_data = use_server_future(|| super::api::catalog_categories(true))?;
    let category_options = category_data
        .read()
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let mut design = use_signal(|| initial.design.clone());
    let mut editing = use_signal(|| None::<Page>);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut deleting = use_signal(|| None::<String>);
    let mut tab = use_signal(|| "general".to_owned());
    let ids: std::collections::BTreeSet<String> =
        initial.pages.iter().flat_map(|p| p.ids.clone()).collect();
    rsx! {
        section { class: "min-w-0 space-y-5", aria_label: "Editor de template",
            nav {
                class: "flex gap-1 rounded-2xl border border-slate-200 bg-white p-1.5",
                aria_label: "Seções do editor",
                for (key, label) in [("general", "Apresentação"), ("pages", "Páginas"), ("fields", "Campos")] {
                    button {
                        r#type: "button",
                        class: if tab() == key { "min-h-11 flex-1 rounded-xl bg-indigo-600 px-2 py-2 text-sm font-semibold text-white shadow-sm" } else { "min-h-11 flex-1 rounded-xl px-2 py-2 text-sm font-medium text-slate-500 hover:bg-slate-50" },
                        aria_pressed: tab() == key,
                        onclick: move |_| tab.set(key.to_owned()),
                        "{label}"
                    }
                }
            }
            if tab() == "general" {
                details { class: "card mb-6",
                    summary { class: "cursor-pointer font-semibold", "Como preparar um template" }
                    ol { class: "mt-4 list-decimal space-y-2 pl-5 text-sm leading-6 text-slate-600",
                        li {
                            "Crie o template. Adicione uma página HTML por vez, com nome e slug. Deixe o slug vazio para a página inicial."
                        }
                        li {
                            "Use HTML com classes Tailwind. Dê um ID único aos elementos que serão preenchidos, por exemplo: <h1 id=\"titulo\">Minha empresa</h1>."
                        }
                        li {
                            "Cadastre os campos com o mesmo ID do HTML. Escolha se o valor vem do Portfólio ou será preenchido pelo cliente."
                        }
                        li {
                            "Para links entre páginas, use o nome do arquivo, como sobre.html, ou o slug, como /sobre. A plataforma ajusta o endereço para cada cliente."
                        }
                        li {
                            "A origem Catálogo mostra todos os produtos e serviços publicados. Lista por categoria exige selecionar a categoria, como Mesas ou Cadeiras. Cada lista carrega 24 itens por vez ao rolar. Use um ID em um contêiner, como div ou section. Menu de páginas cria os links de navegação."
                        }
                        li {
                            "Confira a prévia e disponibilize. IDs ausentes são ignorados e aparecem como aviso. Scripts enviados no HTML não são importados."
                        }
                    }
                }
            }
            if tab() != "pages" {
                form {
                    class: "card",
                    onsubmit: move |e| {
                        e.prevent_default();
                        async move {
                            busy.set(true);
                            let result = async {
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::save_design(design(), csrf).await
                            }
                                .await;
                            match result {
                                Ok(_) => {
                                    message.set("Template salvo.".into());
                                    onchanged.call(());
                                }
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    if tab() == "general" {
                        h2 { "Apresentação do modelo" }
                        p { class: "mb-5 text-sm text-slate-500",
                            "Essas informações aparecem na biblioteca dos clientes."
                        }
                        div { class: "form-grid",
                            label {
                                "Nome do template"
                                input {
                                    required: true,
                                    maxlength: 100,
                                    value: design().name,
                                    oninput: move |e| design.write().name = e.value(),
                                }
                            }
                            label {
                                "Descrição"
                                input {
                                    maxlength: 1000,
                                    value: design().description,
                                    oninput: move |e| design.write().description = e.value(),
                                }
                            }
                        }
                    }
                    if tab() == "fields" {
                        h2 { "Campos personalizáveis" }
                        p { class: "mt-4 text-sm text-slate-500",
                            "Cada campo usa o ID exato do elemento HTML. Você pode usar o mesmo campo em várias páginas."
                        }
                        for (index, field) in design().fields.into_iter().enumerate() {
                            details {
                                key: "field-{index}",
                                class: "mt-4 rounded-xl border border-slate-200 p-4",
                                summary { class: "cursor-pointer text-sm font-semibold",
                                    "{index+1}. "
                                    if field.label.is_empty() {
                                        "Novo campo"
                                    } else {
                                        "{field.label}"
                                    }
                                    span { class: "ml-2 font-mono text-xs font-normal text-slate-400",
                                        "{field.id}"
                                    }
                                }
                                div { class: "mt-5",
                                    div { class: "form-grid",
                                        label {
                                            "Nome para o cliente"
                                            input {
                                                required: true,
                                                maxlength: 150,
                                                value: field.label,
                                                oninput: move |e| design.write().fields[index].label = e.value(),
                                            }
                                        }
                                        label {
                                            "ID no HTML"
                                            input {
                                                required: true,
                                                maxlength: 128,
                                                value: field.id.clone(),
                                                oninput: move |e| design.write().fields[index].id = e.value(),
                                            }
                                        }
                                        label {
                                            "Tipo"
                                            select {
                                                value: field.kind,
                                                onchange: move |e| design.write().fields[index].kind = e.value(),
                                                option { value: "text", "Texto curto" }
                                                option { value: "multiline", "Texto longo" }
                                                option { value: "image", "Endereço de imagem" }
                                                option { value: "link", "Endereço de link" }
                                            }
                                        }
                                        label {
                                            "Preenchimento"
                                            select {
                                                value: field.source,
                                                onchange: move |e| {
                                                    let source = e.value();
                                                    let mut draft = design.write();
                                                    let field = &mut draft.fields[index];
                                                    if field.source == "category_catalog" || source == "category_catalog" { field.default_value.clear(); }
                                                    if source == "category_catalog" { field.kind = "text".into(); }
                                                    field.source = source;
                                                },
                                                option { value: "custom", "Preenchido pelo cliente" }
                                                option { value: "title", "Nome do Portfólio" }
                                                option { value: "about", "Sobre do Portfólio" }
                                                option { value: "contact", "Contato do Portfólio" }
                                                option { value: "whatsapp", "Número do WhatsApp" }
                                                option { value: "catalog",
                                                    "Catálogo de produtos e serviços"
                                                }
                                                option { value: "category_catalog", "Lista de produtos e serviços por categoria" }
                                                option { value: "navigation", "Menu de páginas" }
                                                option { value: "item", "Dados do produto ou serviço" }
                                            }
                                        }
                                        if field.source == "category_catalog" {
                                            label { class: "sm:col-span-2", "Categoria da lista"
                                                select { value: field.default_value.clone(), onchange: move |e| design.write().fields[index].default_value = e.value(),
                                                    option { value: "", "Selecione a categoria" }
                                                    for category in &category_options { option { value: category.id.clone(), "{category.name}" } }
                                                }
                                                span { class: "text-xs text-slate-500", "Inclui produtos e serviços publicados da categoria e de suas subcategorias. O cliente também pode definir essa categoria ao personalizar o template." }
                                            }
                                        } else { label { class: "sm:col-span-2",
                                            "Valor inicial (opcional)"
                                            textarea {
                                                rows: 2,
                                                maxlength: 12000,
                                                value: field.default_value,
                                                oninput: move |e| design.write().fields[index].default_value = e.value(),
                                            }
                                        } }
                                    }
                                    div { class: "mt-3 flex flex-wrap items-center justify-between gap-3",
                                        label { class: "check",
                                            input {
                                                r#type: "checkbox",
                                                checked: field.required,
                                                onchange: move |e| design.write().fields[index].required = e.checked(),
                                            }
                                            "Preenchimento obrigatório"
                                        }
                                        button {
                                            r#type: "button",
                                            class: "button danger",
                                            onclick: move |_| {
                                                design.write().fields.remove(index);
                                            },
                                            "Remover campo"
                                        }
                                    }
                                    if !ids.contains(&field.id) {
                                        p { class: "mt-2 text-xs text-amber-700",
                                            "ID ainda não encontrado nas páginas salvas. Será ignorado onde não existir."
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "mt-4 flex flex-wrap gap-3",
                        if tab() == "fields" {
                            button {
                                r#type: "button",
                                class: "button secondary",
                                onclick: move |_| {
                                    design
                                        .write()
                                        .fields
                                        .push(Field {
                                            kind: "text".into(),
                                            source: "custom".into(),
                                            ..Default::default()
                                        })
                                },
                                "Adicionar campo"
                            }
                        }
                        button {
                            r#type: "submit",
                            class: "button primary",
                            disabled: busy(),
                            "Salvar alterações"
                        }
                    }
                    numamatsu_ui::Notice { message: message() }
                }
            }
            if tab() == "pages" && editing().is_none() {
                section { class: "card min-w-0",
                    div { class: "flex flex-wrap items-center justify-between gap-3",
                        h2 { "Páginas HTML" }
                        button {
                            r#type: "button",
                            class: "button secondary",
                            onclick: move |_| editing.set(Some(Page::default())),
                            "Adicionar página"
                        }
                    }
                    div { class: "grid min-w-0 gap-5 lg:grid-cols-2",
                        for page in &initial.pages {
                            {
                                let id = page.id.clone();
                                let load = id.clone();
                                let remove = id.clone();
                                let confirm = id.clone();
                                let key = initial.design.id.clone();
                                let remove_key = key.clone();
                                rsx! {
                                    article {
                                        key: "{id}",
                                        class: "mt-5 min-w-0 overflow-hidden rounded-2xl border border-slate-200",
                                        super::gallery::Preview {
                                            template: initial.design.id.clone(),
                                            page: page.slug.clone(),
                                            revision: format!("{:?}", page),
                                        }
                                        div { class: "p-5",
                                            h3 { class: "m-0 text-base font-semibold", "{page.name}" }
                                            p { class: "mt-1 break-all text-xs text-slate-500",
                                                if page.slug.is_empty() {
                                                    "Página inicial · /"
                                                } else {
                                                    "/{page.slug}"
                                                }
                                            }
                                            div { class: "mt-3 flex flex-wrap gap-2",
                                                button {
                                                    r#type: "button",
                                                    class: "button secondary",
                                                    disabled: busy(),
                                                    onclick: move |_| {
                                                        let key = key.clone();
                                                        let id = load.clone();
                                                        async move {
                                                            busy.set(true);
                                                            match super::api::admin_page(key, id).await {
                                                                Ok(page) => editing.set(Some(page)),
                                                                Err(e) => message.set(e.to_string()),
                                                            }
                                                            busy.set(false);
                                                        }
                                                    },
                                                    "Editar HTML"
                                                }
                                                a {
                                                    class: "button secondary",
                                                    href: format!(
                                                        "/template-preview/{}/{}",
                                                        initial.design.id,
                                                        if page.slug.is_empty() { "__home" } else { &page.slug },
                                                    ),
                                                    target: "_blank",
                                                    rel: "noopener noreferrer",
                                                    "Pré-visualizar"
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "button danger",
                                                    onclick: move |_| deleting.set(Some(remove.clone())),
                                                    "Excluir página"
                                                }
                                            }
                                            if deleting().as_ref() == Some(&id) {
                                                div { class: "mt-3 flex flex-wrap gap-2",
                                                    button {
                                                        r#type: "button",
                                                        class: "button danger",
                                                        disabled: busy(),
                                                        onclick: move |_| {
                                                            let key = remove_key.clone();
                                                            let id = confirm.clone();
                                                            async move {
                                                                busy.set(true);
                                                                let result = async {
                                                                    let csrf = crate::identity::api::csrf().await?;
                                                                    super::api::delete_page(key, id, csrf).await
                                                                }
                                                                    .await;
                                                                match result {
                                                                    Ok(()) => {
                                                                        deleting.set(None);
                                                                        onchanged.call(());
                                                                    }
                                                                    Err(e) => message.set(e.to_string()),
                                                                }
                                                                busy.set(false);
                                                            }
                                                        },
                                                        "Confirmar exclusão da página"
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "button secondary",
                                                        onclick: move |_| deleting.set(None),
                                                        "Cancelar"
                                                    }
                                                }
                                            }
                                            p { class: "mt-3 text-xs font-medium text-slate-500", "IDs encontrados" }
                                            div { class: "flex flex-wrap gap-2",
                                                for id in &page.ids {
                                                    button {
                                                        key: "{id}",
                                                        r#type: "button",
                                                        class: "rounded-lg bg-slate-100 px-2 py-1 font-mono text-xs text-slate-600",
                                                        title: "Criar campo para este ID",
                                                        onclick: {
                                                            let id = id.clone();
                                                            move |_| {
                                                                if !design().fields.iter().any(|f| f.id == id) {
                                                                    design
                                                                        .write()
                                                                        .fields
                                                                        .push(Field {
                                                                            id: id.clone(),
                                                                            label: id.clone(),
                                                                            kind: "text".into(),
                                                                            source: match id.as_str() {
                                                                                "titulo" | "title" => "title",
                                                                                "sobre" | "about" => "about",
                                                                                "contato" | "contact" => "contact",
                                                                                "catalogo" | "catalog" => "catalog",
                                                                                "menu" => "navigation",
                                                                                _ => "custom",
                                                                            }
                                                                                .into(),
                                                                            ..Default::default()
                                                                        });
                                                                }
                                                                tab.set("fields".into());
                                                            }
                                                        },
                                                        "{id}"
                                                    }
                                                }
                                            }
                                            for warning in &page.warnings {
                                                p { class: "mt-2 break-words text-xs text-amber-700", "{warning}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if initial.pages.is_empty() {
                        p { class: "mt-4 text-sm text-slate-500",
                            "Adicione primeiro sua página inicial. O slug dela deve ficar vazio."
                        }
                    }
                }
            }
            if let Some(page) = editing() {
                PageEditor {
                    key: "{page.info.id}",
                    template: initial.design.id.clone(),
                    initial: page,
                    onsaved: move |_| {
                        editing.set(None);
                        onchanged.call(());
                    },
                    oncancel: move |_| editing.set(None),
                }
            }
        }
    }
}
#[component]
fn PageEditor(
    template: String,
    initial: Page,
    onsaved: EventHandler<()>,
    oncancel: EventHandler<()>,
) -> Element {
    let mut page = use_signal(|| initial);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        form {
            class: "card min-w-0",
            aria_label: "Editor de página HTML",
            onsubmit: move |e| {
                e.prevent_default();
                let template = template.clone();
                async move {
                    busy.set(true);
                    let result = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_page(template, page(), csrf).await
                    }
                        .await;
                    match result {
                        Ok(_) => onsaved.call(()),
                        Err(e) => message.set(e.to_string()),
                    }
                    busy.set(false);
                }
            },
            h2 { "Página HTML" }
            div { class: "form-grid",
                label {
                    "Nome da página"
                    input {
                        required: true,
                        maxlength: 100,
                        value: page().info.name,
                        oninput: move |e| page.write().info.name = e.value(),
                    }
                }
                label {
                    "Slug da página"
                    input {
                        maxlength: 60,
                        placeholder: "sobre (vazio para início)",
                        value: page().info.slug,
                        oninput: move |e| page.write().info.slug = e.value(),
                    }
                }
            }
            label {class:"check mt-5",input {r#type:"checkbox",checked:page().info.item_detail,onchange:move |e|page.write().info.item_detail=e.checked()},"Página de detalhes de produtos e serviços"}
            p {class:"mt-2 text-xs text-slate-500","Use um campo com preenchimento Dados do produto ou serviço. Esta página abre ao clicar em um item e não aparece no menu do site."}
            label { class: "mt-5 rounded-2xl border-2 border-dashed border-indigo-200 bg-indigo-50/50 p-5",
                "Enviar arquivo HTML"
                input {
                    r#type: "file",
                    accept: ".html,.htm,text/html",
                    disabled: busy(),
                    onchange: move |e| async move {
                        if let Some(file) = e.files().into_iter().next() {
                            if file.size() > 1024 * 1024 {
                                message.set("Use um arquivo HTML de até 1 MB.".into());
                                return;
                            }
                            busy.set(true);
                            match file.read_bytes().await {
                                Ok(bytes) => {
                                    match String::from_utf8(bytes.to_vec()) {
                                        Ok(html) => {
                                            let mut p = page.write();
                                            p.html = html;
                                            p.info.file_name = file.name();
                                            message
                                                .set(
                                                    "HTML carregado. Confira o nome e o slug e salve a página."
                                                        .into(),
                                                );
                                        }
                                        Err(_) => {
                                            message
                                                .set("Salve o arquivo HTML com codificação UTF-8.".into())
                                        }
                                    }
                                }
                                Err(_) => message.set("Não foi possível ler o arquivo.".into()),
                            }
                            busy.set(false);
                        }
                    },
                }
            }
            details { class: "mt-5 rounded-xl border border-slate-200 p-4",
                summary { class: "cursor-pointer text-sm font-medium text-slate-600",
                    "Ver ou editar conteúdo HTML"
                }
                label { class: "mt-4",
                    "Conteúdo HTML"
                    textarea {
                        required: true,
                        rows: 16,
                        class: "min-w-0 font-mono text-xs",
                        value: page().html,
                        oninput: move |e| page.write().html = e.value(),
                    }
                }
            }
            p { class: "mt-2 text-xs text-slate-500",
                "Classes Tailwind são reconhecidas automaticamente. O HTML será convertido em elementos Dioxus ao salvar."
            }
            numamatsu_ui::Notice { message: message() }
            div { class: "mt-4 flex flex-wrap gap-3",
                button {
                    r#type: "submit",
                    class: "button primary",
                    disabled: busy(),
                    "Salvar página"
                }
                button {
                    r#type: "button",
                    class: "button secondary",
                    disabled: busy(),
                    onclick: move |_| oncancel.call(()),
                    "Cancelar edição"
                }
            }
        }
    }
}
