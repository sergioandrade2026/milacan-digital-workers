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
                    "Configure o atendimento do WhatsApp e escolha quais informações podem ser consultadas."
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
    let mut secret = use_signal(String::new);
    let example = r#"{"question":{"text":"Olá! Gostaria de tirar dúvidas sobre Mesa (ID: MESA-01)","id":"MESA-01","topic":"auto"}}"#;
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
                h2 { "Configurações do atendimento" }
                fieldset { disabled: busy(),
                    label { class: "checkbox-label",
                        input {
                            r#type: "checkbox",
                            checked: settings().enabled,
                            onchange: move |e| settings.write().enabled = e.checked(),
                        }
                        "Atendimento ativo"
                    }
                    p { class: "mt-2 text-sm text-slate-500",
                        "Ao pausar, todas as consultas do n8n ficam bloqueadas. Os dois módulos, Portfólio e Atendente Comercial, precisam estar ativos."
                    }
                    div { class: "form-grid",
                        label {
                            "Nome do atendente"
                            input {
                                required: true,
                                maxlength: 80,
                                value: settings().name,
                                oninput: move |e| settings.write().name = e.value(),
                            }
                        }
                        label {
                            "WhatsApp atendido"
                            input {
                                r#type: "tel",
                                maxlength: 40,
                                placeholder: "5511999999999",
                                value: settings().whatsapp,
                                oninput: move |e| settings.write().whatsapp = e.value(),
                            }
                            small {
                                "Código do país, DDD e número. Identifica a conexão que você deve usar no n8n."
                            }
                        }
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
                        "Preço e estoque também precisam estar liberados no Portfólio. Informações bloqueadas não são enviadas e não geram encaminhamento para outras pessoas."
                    }
                    button { class: "button primary mt-4", disabled: busy(), "Salvar configurações" }
                }
            }
            div { class: "min-w-0 space-y-5",
                section { class: "card",
                    h2 { "Conexão com n8n" }
                    p {
                        "A chave libera somente consultas desta conta. Guarde-a nas credenciais do n8n, nunca em mensagens do WhatsApp."
                    }
                    p { class: "mt-3 text-sm font-medium",
                        if let Some(expiry) = overview.key_expires {
                            if expiry > overview.observed_at {
                                "Chave ativa · expira em {(expiry-overview.observed_at+86399)/86400} dias"
                            } else {
                                "Chave expirada"
                            }
                        } else {
                            "Nenhuma chave ativa"
                        }
                    }
                    div { class: "actions mt-4",
                        button {
                            class: "button primary",
                            disabled: busy(),
                            onclick: move |_| async move {
                                busy.set(true);
                                let result = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::rotate(csrf).await
                                }
                                    .await;
                                match result {
                                    Ok(key) => {
                                        secret.set(key);
                                        message.set("Chave gerada. A chave anterior foi invalidada.".into());
                                        onrefresh.call(());
                                    }
                                    Err(e) => message.set(e.to_string()),
                                }
                                busy.set(false);
                            },
                            "Gerar / substituir chave"
                        }
                        button {
                            class: "button danger",
                            disabled: busy() || overview.key_expires.is_none(),
                            onclick: move |_| async move {
                                busy.set(true);
                                let result = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::revoke(csrf).await
                                }
                                    .await;
                                match result {
                                    Ok(()) => {
                                        secret.set(String::new());
                                        message.set("Chave revogada.".into());
                                        onrefresh.call(());
                                    }
                                    Err(e) => message.set(e.to_string()),
                                }
                                busy.set(false);
                            },
                            "Revogar chave"
                        }
                    }
                    if !secret().is_empty() {
                        label { class: "mt-4",
                            "Copie a chave agora. Ela não será exibida novamente."
                            textarea {
                                readonly: true,
                                rows: 3,
                                value: secret(),
                                class: "break-all",
                            }
                        }
                    }
                    details { class: "mt-5 text-sm",
                        summary { class: "cursor-pointer font-medium text-indigo-700", "Como conectar" }
                        ol { class: "mt-3 list-decimal space-y-2 pl-5 text-slate-600",
                            li { "Salve as configurações e ative o atendimento." }
                            li {
                                "No n8n, configure uma requisição HTTP POST com autenticação Bearer usando sua chave."
                            }
                            li {
                                "Use o endereço abaixo com corpo JSON. Envie a mensagem recebida e, se disponível, o ID do item."
                            }
                            li {
                                "Use o campo message da resposta no WhatsApp. Não guarde o catálogo nem reutilize respostas antigas."
                            }
                        }
                        label { class: "mt-3",
                            "Endereço"
                            input {
                                readonly: true,
                                value: "https://numamatsu.site/api/v1/attendant/answer",
                            }
                        }
                        label {
                            "Exemplo do corpo JSON"
                            textarea { readonly: true, rows: 5, value: example }
                        }
                        p { class: "mt-3 text-xs",
                            "Cada chave permite até 60 consultas por minuto. A troca ou revogação bloqueia a chave anterior. Este módulo não conecta nem envia mensagens ao WhatsApp por conta própria: use a conexão já existente no n8n."
                        }
                    }
                }
                section { class: "card",
                    h2 { "Histórico recente" }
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
                                        "image" => "Imagem",
                                        "categories" => "Categorias",
                                        _ => "Conexão",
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
