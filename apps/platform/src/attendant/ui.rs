use dioxus::prelude::*;
use numamatsu_commercial_attendant::domain::{Category, Overview};
#[component]
pub fn Attendant() -> Element {
    let mut data = use_server_future(super::api::overview)?;
    let categories = use_server_future(super::api::available_categories)?;
    let loaded = data.suspend()?;
    let categories = categories.suspend()?;
    match (loaded(), categories()) {
        (Ok(overview), Ok(categories)) => rsx! {
            div { class: "page-heading",
                p { class: "eyebrow", "ATENDENTE COMERCIAL" }
                h1 { "Seu catálogo, com acesso controlado." }
                p {
                    "Escolha os dados que o n8n poderá consultar por HTTP. A conexão com a Meta é configurada fora da plataforma."
                }
            }
            Configuration {
                overview,
                categories,
                onrefresh: move |_| data.restart(),
            }
        },
        _ => {
            rsx! {
                numamatsu_ui::Empty {
                    title: "Atendente indisponível",
                    description: "Você precisa ter permissão para gerenciar os módulos desta conta.",
                }
            }
        }
    }
}
fn elapsed(now: i64, then: i64) -> String {
    let seconds = (now - then).max(0);
    if seconds < 60 {
        "agora".into()
    } else if seconds < 3600 {
        format!("há {} min", seconds / 60)
    } else if seconds < 86400 {
        format!("há {} h", seconds / 3600)
    } else {
        format!("há {} dias", seconds / 86400)
    }
}
#[component]
fn Configuration(
    overview: Overview,
    categories: Vec<Category>,
    onrefresh: EventHandler<()>,
) -> Element {
    let mut settings = use_signal(|| overview.settings.clone());
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut search = use_signal(String::new);
    let mut cursor = use_signal(|| None::<String>);
    let mut history = use_signal(Vec::<Option<String>>::new);
    let page = use_server_future(move || {
        super::api::shareable_items(numamatsu_portfolio::catalog::domain::PageQuery {
            search: search(),
            cursor: cursor(),
            ..Default::default()
        })
    })?;
    let loaded = page.suspend()?;
    let (items, next_cursor) = match loaded() {
        Ok(page) => page,
        Err(error) => return rsx! { numamatsu_ui::Notice { message: error.to_string() } },
    };
    rsx! {
        div { class: "grid min-w-0 gap-5 xl:grid-cols-[minmax(0,1.4fr)_minmax(0,1fr)]",
            form {
                class: "card min-w-0",
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        busy.set(true);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::api::save(settings(), csrf).await
                        }
                            .await;
                        message
                            .set(
                                match result {
                                    Ok(()) => {
                                        onrefresh.call(());
                                        "Configurações salvas.".into()
                                    }
                                    Err(e) => e.to_string(),
                                },
                            );
                        busy.set(false);
                    }
                },
                h2 { "Configurações do contexto" }
                fieldset { disabled: busy(),
                    label { class: "checkbox-label",
                        input {
                            r#type: "checkbox",
                            checked: settings().enabled,
                            onchange: move |e| settings.write().enabled = e.checked(),
                        }
                        "Contexto disponível ao n8n"
                    }
                    h3 { class: "mt-5", "Catálogo permitido" }
                    label { class: "checkbox-label",
                        input {
                            r#type: "checkbox",
                            checked: settings().all_categories,
                            onchange: move |e| settings.write().all_categories = e.checked(),
                        }
                        "Todas as categorias principais"
                    }
                    if !settings().all_categories {
                        div { class: "mt-3 space-y-1",
                            for category in categories {
                                label {
                                    key: "{category.id}",
                                    class: "checkbox-label",
                                    input {
                                        r#type: "checkbox",
                                        checked: settings().categories.contains(&category.id),
                                        onchange: move |e| {
                                            if e.checked() {
                                                settings.write().categories.push(category.id.clone());
                                            } else {
                                                settings.write().categories.retain(|id| id != &category.id);
                                            }
                                        },
                                    }
                                    "{category.name}"
                                }
                            }
                        }
                        p { class: "mt-2 text-sm text-slate-500",
                            "Sem categorias selecionadas, nenhum item será consultado. Subcategorias seguem a categoria principal."
                        }
                    }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Somente produtos e serviços ativos e publicados entram no atendimento."
                    }
                    h3 { class: "mt-6", "Produtos e serviços compartilhados" }
                    p { class: "text-sm text-slate-500",
                        "Todos começam marcados. Desmarque os itens que o atendente não deve conhecer. Novos itens entram marcados automaticamente."
                    }
                    label {
                        "Buscar produtos e serviços"
                        input {
                            r#type: "search",
                            placeholder: "Nome ou ID",
                            value: search(),
                            oninput: move |e| { cursor.set(None); history.write().clear(); search.set(e.value()); },
                        }
                    }
                    div { class: "max-h-80 overflow-y-auto rounded-xl border border-slate-200 p-3",
                        for item in items
                            .iter()
                            .filter(|item| {
                                item.name.to_lowercase().contains(&search().to_lowercase())
                                    || item.id.to_lowercase().contains(&search().to_lowercase())
                            })
                            .take(100)
                        {
                            label {
                                key: "{item.uuid}",
                                class: "checkbox-label border-b border-slate-100 py-2 last:border-0",
                                input {
                                    r#type: "checkbox",
                                    checked: !settings().excluded_items.contains(&item.uuid),
                                    onchange: {
                                        let uuid = item.uuid.clone();
                                        move |e| {
                                            if e.checked() {
                                                settings.write().excluded_items.remove(&uuid);
                                            } else {
                                                settings.write().excluded_items.insert(uuid.clone());
                                            }
                                        }
                                    },
                                }
                                span { class: "min-w-0",
                                    span { class: "block break-words", "{item.name}" }
                                    small { class: "block break-words",
                                        if item.kind == "service" {
                                            "Serviço"
                                        } else {
                                            "Produto"
                                        }
                                        " · ID: {item.id}"
                                    }
                                }
                            }
                        }
                    }
                    p { class: "mt-2 text-xs text-slate-500",
                        "Busca aplicada a todo o catálogo. Cada página mostra até 12 itens."
                    }
                    div { class: "actions",
                        button { r#type: "button", class: "button secondary", disabled: history.read().is_empty(), onclick: move |_| {
                            if let Some(prior) = history.write().pop() { cursor.set(prior); }
                        }, "Anterior" }
                        button { r#type: "button", class: "button secondary", disabled: next_cursor.is_none(), onclick: {
                            let next = next_cursor.clone();
                            move |_| { if let Some(next) = next.clone() { history.write().push(cursor()); cursor.set(Some(next)); } }
                        }, "Próxima" }
                    }
                    h3 { class: "mt-6", "Informações permitidas" }
                    p { class: "text-sm text-slate-500",
                        "Nome, ID e tipo identificam o item. Marque as outras informações que o atendente pode usar."
                    }
                    div { class: "space-y-1",
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: settings().description,
                                onchange: move |e| settings.write().description = e.checked(),
                            }
                            "Descrição"
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: settings().images,
                                onchange: move |e| settings.write().images = e.checked(),
                            }
                            "Imagens"
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: settings().characteristics,
                                onchange: move |e| settings.write().characteristics = e.checked(),
                            }
                            "Cores, medidas e características"
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: settings().price,
                                onchange: move |e| settings.write().price = e.checked(),
                            }
                            "Preço"
                        }
                        label { class: "checkbox-label",
                            input {
                                r#type: "checkbox",
                                checked: settings().stock,
                                onchange: move |e| settings.write().stock = e.checked(),
                            }
                            "Estoque e disponibilidade"
                        }
                    }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Preços e estoque seguem as permissões de cada item nos módulos Financeiro e Gestão de estoques."
                    }
                    button { class: "button primary mt-4", disabled: busy(), "Salvar configurações" }
                }
            }
            div { class: "min-w-0 space-y-5",
                details { class: "card",
                    summary { class: "cursor-pointer text-base font-semibold text-slate-800",
                        "Histórico recente"
                    }
                    p {
                        "Consultas e alterações dos últimos 7 dias. Sem mensagens dos clientes nem valores comerciais."
                    }
                    div { class: "mt-4 space-y-3",
                        for event in overview.events {
                            div { class: "flex flex-wrap justify-between gap-2 border-b border-slate-100 pb-3 text-xs text-slate-600",
                                span {
                                    match event.operation.as_str() {
                                        "settings" => "Configurações",
                                        "key" => "Chave de acesso",
                                        "answer" => "Resposta",
                                        "catalog" => "Catálogo",
                                        "context" => "Contexto HTTP",
                                        "image" => "Imagem",
                                        "categories" => "Categorias",
                                        _ => "Consulta",
                                    }
                                }
                                span {
                                    match event.outcome.as_str() {
                                        "blocked" => "Bloqueado",
                                        "saved" => "Salvo",
                                        "revoked" => "Revogada",
                                        "rotated" => "Substituída",
                                        "answered" => "Respondido",
                                        "choose_item" => "Escolha solicitada",
                                        "not_found" => "Não encontrado",
                                        _ => "Concluído",
                                    }
                                }
                                span { class: "text-slate-400",
                                    "{elapsed(overview.observed_at,event.created)}"
                                }
                            }
                        }
                    }
                }
            }
        }
        numamatsu_ui::Notice {
            message: message(),
            success: matches!(
                message().as_str(),
                "Configurações salvas." | "Chave revogada."
                | "Chave gerada. A chave anterior foi invalidada."
            ),
        }
    }
}
