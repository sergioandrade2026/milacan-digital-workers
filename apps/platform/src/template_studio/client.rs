use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::{DesignInfo, Selection};
#[component]
pub fn CustomerTemplates(
    mut selected: Signal<Option<String>>,
    mut pages: Signal<Vec<numamatsu_portfolio::templates::domain::PageInfo>>,
    ready: bool,
    revision: u32,
) -> Element {
    let templates = use_server_future(super::api::available_templates)?;
    let choice = use_server_future(super::api::selection)?;
    let mut editing = use_signal(|| None::<String>);
    let mut initialized = use_signal(|| false);
    let mut search = use_signal(String::new);
    use_effect(move || {
        if !initialized() {
            if let Some(Ok(Selection { template, .. })) = &*choice.read() {
                selected.set(template.clone());
                initialized.set(true);
            }
        }
    });
    use_effect(move || {
        let selected_id = selected();
        let current = templates
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .and_then(|items| {
                items
                    .iter()
                    .find(|i| Some(&i.design.id) == selected_id.as_ref())
            })
            .map(|i| i.pages.clone())
            .unwrap_or_default();
        pages.set(current);
    });
    let designs = templates
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    if designs.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "card mb-6 min-w-0", aria_label: "Templates da plataforma",
            h2 { "Templates da plataforma" }
            p { class: "mt-2 text-sm text-slate-500",
                "Escolha um modelo criado pela nossa equipe e personalize com os dados da sua empresa."
            }
            label { class: "mt-5 block sm:max-w-sm",
                span { class: "sr-only", "Buscar template" }
                input {
                    r#type: "search",
                    placeholder: "Buscar template…",
                    value: search(),
                    oninput: move |e| search.set(e.value()),
                }
            }
            p { class: "mt-3 text-xs text-slate-400",
                "{designs.len()} modelos · Confira todas as páginas antes de escolher."
            }
            div {
                class: "mt-4 grid max-h-[80dvh] min-w-0 grid-cols-1 gap-5 overflow-y-auto overscroll-contain rounded-2xl bg-slate-50 p-3 [scrollbar-gutter:stable] lg:grid-cols-2 sm:p-5",
                "data-template-gallery": "customer",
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
                        rsx! {
                            article {
                                key: "{id}",
                                class: "min-w-0 self-start overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xs",
                                super::gallery::PagesPreview { info: info.clone(), revision }
                                div { class: "p-4",
                                    div { class: "flex flex-wrap items-center gap-2",
                                        h3 { class: "m-0 text-base font-semibold", "{info.design.name}" }
                                        if selected().as_ref() == Some(&id) {
                                            span { class: "badge", "Em uso" }
                                        }
                                    }
                                    p { class: "mt-2 text-sm text-slate-500", "{info.design.description}" }
                                    p { class: "text-xs text-slate-500", "{info.pages.len()} páginas" }
                                    button {
                                        r#type: "button",
                                        class: "button secondary mt-3",
                                        onclick: move |_| editing.set(Some(edit.clone())),
                                        "Personalizar template"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !ready {
                p { class: "mt-4 text-sm text-slate-500",
                    "Salve primeiro o nome e o endereço do Portfólio para aplicar um template."
                }
            }
        }
        if let Some(info) = designs.iter().find(|i| Some(&i.design.id) == editing().as_ref()) {
            super::gallery::EditorWindow {
                title: format!("Personalizar {}", info.design.name),
                onclose: move |_| editing.set(None),
                CustomerFields {
                    key: "{info.design.id}",
                    info: info.clone(),
                    ready,
                    onapplied: move |id| {
                        selected.set(Some(id));
                        editing.set(None);
                    },
                }
            }
        }
    }
}
#[component]
fn CustomerFields(info: DesignInfo, ready: bool, onapplied: EventHandler<String>) -> Element {
    let category_data = use_server_future(|| super::api::catalog_categories(false))?;
    let category_options = category_data
        .read()
        .as_ref()
        .and_then(|result| result.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let key = info.design.id.clone();
    let data = use_server_future(use_reactive((&key,), |(key,)| super::api::values(key)))?;
    let loaded = data.suspend()?;
    let initial = match loaded() {
        Ok(values) => values,
        Err(e) => {
            return rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            }
        }
    };
    let mut values = use_signal(|| initial);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    rsx! {
        section {
            class: "grid min-w-0 gap-6 lg:grid-cols-2",
            aria_label: "Personalizar template da plataforma",
            div { class: "min-w-0 self-start overflow-hidden rounded-2xl border border-slate-200 bg-white",
                super::gallery::PagesPreview { info: info.clone() }
            }
            div { class: "min-w-0 rounded-2xl border border-slate-200 bg-white p-5",
                div { class: "flex items-start justify-between gap-3",
                    div {
                        h2 { "Personalizar {info.design.name}" }
                        p { class: "mt-2 text-sm text-slate-500",
                            "Os campos automáticos usam os dados de Site e configurações. Preencha os demais abaixo."
                        }
                    }
                }
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        let id = info.design.id.clone();
                        async move {
                            busy.set(true);
                            let result = async {
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::apply(id.clone(), values(), csrf).await
                            }
                                .await;
                            match result {
                                Ok(()) => onapplied.call(id),
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    div { class: "form-grid mt-5",
                        for field in info.design
                            .fields
                            .iter()
                            .filter(|f| {
                                matches!(f.source.as_str(), "custom" | "category_catalog") && info.pages.iter().any(|p| p.ids.contains(&f.id))
                            })
                        {
                            {
                                let id = field.id.clone();
                                let change = id.clone();
                                let value = values().get(&id).cloned().unwrap_or(field.default_value.clone());
                                rsx! {
                                    label { key: "{id}",
                                        "{field.label}"
                                        if field.required {
                                            " *"
                                        }
                                        if field.source == "category_catalog" {
                                            select { required: true, value,
                                                onchange: move |e| { values.write().insert(change.clone(), e.value()); },
                                                option { value: "", "Selecione a categoria desta lista" }
                                                for category in &category_options { option { value: category.id.clone(), "{category.name}" } }
                                            }
                                        } else if field.kind == "multiline" {
                                            textarea {
                                                rows: 5,
                                                maxlength: 12000,
                                                required: field.required,
                                                value,
                                                oninput: move |e| {
                                                    values.write().insert(change.clone(), e.value());
                                                },
                                            }
                                        } else {
                                            input {
                                                r#type: "text",
                                                maxlength: 12000,
                                                required: field.required,
                                                placeholder: if field.kind == "image" { "https://…/imagem.webp" } else if field.kind == "link" { "https://…" } else { "" },
                                                value,
                                                oninput: move |e| {
                                                    values.write().insert(change.clone(), e.value());
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !info.design.fields.iter().any(|f| matches!(f.source.as_str(), "custom" | "category_catalog")) {
                        p { class: "mt-4 text-sm text-slate-500",
                            "Este template utiliza os dados do seu Portfólio automaticamente."
                        }
                    }
                    numamatsu_ui::Notice { message: message() }
                    div { class: "mt-5 flex flex-wrap gap-3",
                        button {
                            r#type: "submit",
                            class: "button primary",
                            disabled: busy() || !ready,
                            "Salvar e aplicar template"
                        }
                        a {
                            class: "button secondary",
                            href: format!("/template-preview/{key}/__home"),
                            target: "_blank",
                            rel: "noopener noreferrer",
                            "Ver prévia com dados salvos"
                        }
                    }
                }
            }
        }
    }
}
