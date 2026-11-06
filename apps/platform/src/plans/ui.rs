use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::identity::domain::Session;
#[component]
pub fn Plans() -> Element {
    let s: Session = use_context();
    let mut navigation: crate::application::workspace::ModuleNavigation = use_context();
    let mut plans = use_server_future(super::api::plans)?;
    let mut sub = use_server_future(super::api::subscription)?;
    let demo = use_server_future(super::api::demo)?;
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let allowed = s.permissions.contains(&Permission::PlansManage);
    let current = sub
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|s| s.plan.key.clone())
        .unwrap_or_default();
    let current_version = sub
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|s| s.plan.version)
        .unwrap_or_default();
    let contracted = sub
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|s| s.plan.clone());
    let demonstration = demo.read().as_ref().is_some_and(|r| matches!(r, Ok(true)));
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "MEU PLANO" }
            h1 { "Escolha como crescer." }
        }
        if let Some(p) = contracted {
            div { class: "card", style: "margin-bottom:1.5rem",
                p { class: "eyebrow", "SUA ASSINATURA VIGENTE" }
                h2 { "{p.name}" }
                p { class: "plan-description", "Até {p.max_items} produtos e serviços" }
                p { class: "plan-description", "Limite máximo de integrantes: {p.max_members}" }
                p { class:"plan-description", "Domínios próprios: {p.max_domains}" }
            }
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
        div { class: "plan-grid",
            match &*plans.read() {
                Some(Ok(items)) => rsx! {
                    for p in items.iter().filter(|p| p.enabled) {
                        article {
                            class: format!(
                                "card tier-{} {}",
                                p.key,
                                if p.key == current && p.version == current_version {
                                    "selected-plan"
                                } else {
                                    ""
                                },
                            ),
                            h2 { "{p.name}" }
                            p { class: "plan-description", "Até {p.max_items} produtos e serviços" }
                p { class: "plan-description", "Limite máximo de integrantes: {p.max_members}" }
                p { class:"plan-description", "Domínios próprios: {p.max_domains}" }
                            p { class: "plan-description",
                                "Incluído no plano: "
                                {p.modules.iter().map(|key| match key.as_str() { "portfolio" => "Portfólio", "commercial-attendant" => "Atendente Comercial", "wms" => "Gestão de estoques", "finance" => "Financeiro", _ => "Módulo adicional" }).collect::<Vec<_>>().join(", ")}
                            }
                            button {
                                class: "button primary full",
                                disabled: busy() || (p.key == current && p.version == current_version) || !demonstration
                                    || !allowed,
                                onclick: {
                                    let key = p.key.clone();
                                    move |_| {
                                        let key = key.clone();
                                        async move {
                                            busy.set(true);
                                            let r = async {
                                                let csrf = crate::identity::api::csrf().await?;
                                                super::api::select_plan(key, csrf).await
                                            }
                                                .await;
                                            match r {
                                                Ok(()) => {
                                                    message.set("Plano atualizado.".into());
                                                    navigation.refresh += 1;
                                                    sub.restart();
                                                    plans.restart();
                                                }
                                                Err(e) => message.set(e.to_string()),
                                            }
                                            busy.set(false);
                                        }
                                    }
                                },
                                if p.key == current && p.version == current_version {
                                    "Plano atual"
                                } else {
                                    "Aplicar plano de demonstração"
                                }
                            }
                        }
                    }
                },
                Some(Err(e)) => rsx! {
                    numamatsu_ui::Notice { message: e.to_string() }
                },
                None => rsx! {
                    p { "Carregando planos…" }
                },
            }
        }
    }
}
