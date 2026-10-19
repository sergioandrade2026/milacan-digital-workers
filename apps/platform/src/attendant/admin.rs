use dioxus::prelude::*;
#[component]
pub fn AdminAttendant() -> Element {
    let mut status = use_server_future(super::api::service_connection)?;
    let loaded = status.suspend()?;
    let mut secret = use_signal(String::new);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "INTEGRAÇÃO DA PLATAFORMA" }
            h1 { "Atendente Comercial · n8n" }
            p {
                "Uma conexão para os clientes da plataforma. O UUID do produto identifica de qual catálogo o n8n precisa."
            }
        }
        section { class: "card max-w-2xl",
            h2 { "Chave da integração" }
            p {
                "Cadastre esta chave uma única vez nas credenciais do n8n e importe o fluxo padrão. Clientes configuram apenas os itens e informações que desejam compartilhar."
            }
            p { class: "mt-4 text-sm font-medium",
                match loaded() {
                    Ok(Some(_)) => "Existe uma chave cadastrada. Ela expira em 90 dias.",
                    Ok(None) => "Nenhuma chave cadastrada.",
                    Err(_) => "Sem permissão para consultar a integração.",
                }
            }
            div { class: "actions mt-5",
                button {
                    class: "button primary",
                    disabled: busy(),
                    onclick: move |_| async move {
                        busy.set(true);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::api::rotate_service(csrf).await
                        }
                            .await;
                        match result {
                            Ok(key) => {
                                secret.set(key);
                                message.set("Chave gerada. Atualize a credencial do n8n.".into());
                                status.restart();
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    },
                    "Gerar / substituir chave da plataforma"
                }
                button {
                    class: "button danger",
                    disabled: busy(),
                    onclick: move |_| async move {
                        busy.set(true);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::api::revoke_service(csrf).await
                        }
                            .await;
                        match result {
                            Ok(()) => {
                                secret.set(String::new());
                                message.set("Chave revogada.".into());
                                status.restart();
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    },
                    "Revogar chave da plataforma"
                }
            }
            if !secret().is_empty() {
                label { class: "mt-5",
                    "Copie agora. A chave não será mostrada novamente."
                    textarea {
                        readonly: true,
                        rows: 3,
                        value: secret(),
                        class: "break-all",
                    }
                }
            }
            p { class: "mt-5 text-sm text-slate-500",
                "Uso exclusivo da automação administrada pela empresa. Esta chave permite resolver catálogos de diferentes clientes que tenham autorizado o atendimento. Não compartilhe com clientes ou em conversas do WhatsApp."
            }
            p { class: "text-sm text-slate-500",
                "Os botões do Portfólio incluem a referência automaticamente. Sem uma referência inicial, o fluxo precisa solicitá-la; não deve escolher uma empresa por suposição."
            }
        }
        numamatsu_ui::Notice {
            message: message(),
            success: message() == "Chave gerada. Atualize a credencial do n8n."
                || message() == "Chave revogada.",
        }
    }
}
