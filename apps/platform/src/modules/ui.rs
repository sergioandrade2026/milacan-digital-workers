use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::identity::domain::Session;
#[component]
pub fn Modules() -> Element {
    rsx! {
        ModuleList { global: false }
    }
}
#[component]
pub fn AdminModules() -> Element {
    rsx! {
        ModuleList { global: true }
    }
}
#[component]
fn ModuleList(global: bool) -> Element {
    let s: Session = use_context();
    let mut navigation: crate::application::workspace::ModuleNavigation = use_context();
    let mut data = use_server_future(super::api::list)?;
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let allowed = if global {
        s.user.platform_admin
    } else {
        s.permissions.contains(&Permission::ModulesManage)
    };
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "APLICAÇÕES" }
            h1 { if global { "Módulos da plataforma" } else { "Seus módulos" } }
            p { if global { "Controle quais módulos ficam disponíveis para os clientes." } else { "Ative os recursos incluídos no seu plano." } }
        }
        numamatsu_ui::Notice {
            message: message(),
            success: matches!(
                message().as_str(),
                "Plano atualizado." | "Disponibilidade atualizada." | "Integrante adicionado."
                | "Permissões atualizadas." | "Usuário atualizado." | "Plano atribuído."
                | "Disponibilidade salva." | "Tipo atualizado."
            ),
        }
        div { class: "card module-list",
            match &*data.read() {
                Some(Ok(items)) => rsx! {
                    for m in items {
                        div { key: "{m.manifest.key}", class: "module-row",
                            div { class: "module-icon",
                                numamatsu_ui::Icon { name: "modules", class: "size-5 sm:size-6" }
                            }
                            div { class: "module-copy",
                                h2 { "{m.manifest.name}" }
                                p { "{m.manifest.description}" }
                                span { class: "badge",
                                    if !m.manifest.available {
                                        "Em breve"
                                    } else if !m.globally_enabled {
                                        "Indisponível na plataforma"
                                    } else if !m.entitled && !global {
                                        "Requer outro plano"
                                    } else {
                                        "Disponível"
                                    }
                                }
                            }
                            label { class: "switch",
                                input {
                                    r#type: "checkbox",
                                    role: "switch",
                                    aria_label: format!("{} {}", if global { "Disponibilizar" } else { "Ativar" }, m.manifest.name),
                                    checked: if global { m.globally_enabled } else { m.usable() },
                                    disabled: busy() || !allowed
                                        || (!global && (!m.manifest.available || !m.globally_enabled || !m.entitled)),
                                    onchange: {
                                        let key = m.manifest.key.clone();
                                        move |e| {
                                            let key = key.clone();
                                            let enabled = e.checked();
                                            async move {
                                                busy.set(true);
                                                let r = async {
                                                    let csrf = crate::identity::api::csrf().await?;
                                                    if global {
                                                        super::api::global_toggle(key, enabled, csrf).await
                                                    } else {
                                                        super::api::toggle(key, enabled, csrf).await
                                                    }
                                                }
                                                    .await;
                                                match r {
                                                    Ok(()) => {
                                                        navigation.refresh += 1;
                                                        data.restart();
                                                        message.set("Disponibilidade atualizada.".into());
                                                    }
                                                    Err(e) => message.set(e.to_string()),
                                                }
                                                busy.set(false);
                                            }
                                        }
                                    },
                                }
                                span {}
                            }
                            if !global && m.manifest.key == "portfolio" && m.usable() {
                                Link {
                                    to: crate::application::Route::PortfolioSettings {
                                    },
                                    class: "icon-button configure-module",
                                    title: "Configurar Portfólio",
                                    aria_label: "Configurar Portfólio",
                                    numamatsu_ui::Icon { name: "settings", class: "size-5" }
                                }
                            } else if !global && m.manifest.key == "finance" && m.usable() {
                                Link {to:crate::application::Route::Finance {},class:"icon-button configure-module",aria_label:"Abrir Financeiro",title:"Abrir Financeiro",numamatsu_ui::Icon{name:"settings",class:"size-5"}}
                            } else if !global && m.manifest.key == "wms" && m.usable() {
                                Link { to: crate::application::Route::Stock {}, class: "icon-button configure-module", title:"Abrir Gestão de estoques", aria_label:"Abrir Gestão de estoques", numamatsu_ui::Icon {name:"settings",class:"size-5"} }
                            } else if !global && m.manifest.key == "commercial-attendant" && m.usable() {
                                Link { to: crate::application::Route::Attendant {}, class: "icon-button configure-module", title: "Configurar Atendente Comercial", aria_label: "Configurar Atendente Comercial", numamatsu_ui::Icon { name: "settings", class: "size-5" } }
                            } else if !global {
                                button {
                                    class: "icon-button",
                                    disabled: true,
                                    title: if m.usable() { "Configuração em desenvolvimento" } else { "Ative um módulo disponível para configurar" },
                                    numamatsu_ui::Icon { name: "settings", class: "size-5" }
                                }
                            }
                            if global {
                            div {class:"module-actions",
                            if matches!(m.manifest.key.as_str(), "portfolio" | "commercial-attendant" | "finance") {
                                Link {
                                    to: if m.manifest.key == "portfolio" { crate::application::Route::AdminTemplates {} } else if m.manifest.key == "finance" { crate::application::Route::AdminFinance {} } else { crate::application::Route::AdminAttendant {} },
                                    class: "button secondary min-h-11",
                                    aria_label: format!("Configurar {}", m.manifest.name),
                                    numamatsu_ui::Icon { name: "settings", class: "size-4" }
                                    "Configurar"
                                }
                            }
                            if global {
                                RemoveModule {
                                    module_key: m.manifest.key.clone(),
                                    onremoved: move |_| {
                                        navigation.refresh += 1;
                                        data.restart();
                                    },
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
                    p { "Carregando módulos…" }
                },
            }
        }
    }
}
#[component]
fn RemoveModule(module_key: String, onremoved: EventHandler<()>) -> Element {
    let mut confirm = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {
        div { class: "module-removal",
            if !confirm() {
                button {
                    class: "button danger",
                    onclick: move |_| confirm.set(true),
                    "Remover"
                }
            } else {
                p { "Remover de todos os planos?" }
                div { class: "actions",
                    button {
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| confirm.set(false),
                        "Cancelar"
                    }
                    button {
                        class: "button danger",
                        disabled: busy(),
                        onclick: move |_| {
                            let key = module_key.clone();
                            async move {
                                busy.set(true);
                                let r = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::remove(key, csrf).await
                                }
                                    .await;
                                match r {
                                    Ok(()) => onremoved.call(()),
                                    Err(e) => error.set(e.to_string()),
                                }
                                busy.set(false);
                            }
                        },
                        "Confirmar"
                    }
                }
            }
            numamatsu_ui::Notice { message: error() }
        }
    }
}
