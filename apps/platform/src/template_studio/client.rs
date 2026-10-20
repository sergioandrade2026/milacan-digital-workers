use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::{DesignInfo, Selection};
#[component]
pub fn CustomerTemplates(
    mut selected: Signal<Option<String>>,
    mut pages: Signal<Vec<numamatsu_portfolio::templates::domain::PageInfo>>,
    ready: bool,
) -> Element {
    let templates = use_server_future(super::api::available_templates)?;
    let choice = use_server_future(super::api::selection)?;
    let mut editing = use_signal(|| None::<String>);
    let mut initialized = use_signal(|| false);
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
            div { class: "mt-5 grid min-w-0 gap-4 sm:grid-cols-2",
                for info in &designs {
                    {
                        let id = info.design.id.clone();
                        let edit = id.clone();
                        rsx! {
                            article {
                                key: "{id}",
                                class: "min-w-0 overflow-hidden rounded-2xl border border-slate-200",
                                div { class: "bg-slate-100 p-2",
                                    crate::portfolio::templates::PreviewFrame {
                                        id: format!("custom-template-card-{id}"),
                                        theme: "custom".to_owned(),
                                        palette: "graphite".to_owned(),
                                        viewport: 1024,
                                        thumbnail: true,
                                        source: Some(format!("/template-preview/{id}/__home")),
                                        label: Some(format!("Prévia de {}", info.design.name)),
                                    }
                                }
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
            CustomerFields {
                key: "{info.design.id}",
                info: info.clone(),
                ready,
                onapplied: move |id| {
                    selected.set(Some(id));
                    editing.set(None);
                },
                onclose: move |_| editing.set(None),
            }
        }
    }
}
#[component]
fn CustomerFields(
    info: DesignInfo,
    ready: bool,
    onapplied: EventHandler<String>,
    onclose: EventHandler<()>,
) -> Element {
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
            class: "card mb-6 min-w-0 ring-2 ring-indigo-200",
            aria_label: "Personalizar template da plataforma",
            div { class: "flex items-start justify-between gap-3",
                div {
                    h2 { "Personalizar {info.design.name}" }
                    p { class: "mt-2 text-sm text-slate-500",
                        "Os campos automáticos usam os dados de Site e configurações. Preencha os demais abaixo."
                    }
                }
                button {
                    r#type: "button",
                    class: "button secondary",
                    disabled: busy(),
                    onclick: move |_| onclose.call(()),
                    "Fechar"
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
                            f.source == "custom" && info.pages.iter().any(|p| p.ids.contains(&f.id))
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
                                    if field.kind == "multiline" {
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
                if !info.design.fields.iter().any(|f| f.source == "custom") {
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
