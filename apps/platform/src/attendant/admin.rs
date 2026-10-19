use dioxus::prelude::*;
#[server]
pub async fn meta_ready() -> Result<bool, ServerFnError> {
    super::api::service_management(None)?;
    Ok(super::meta::server::Config::load().is_ok())
}
#[component]
pub fn AdminAttendant() -> Element {
    let status = use_server_future(meta_ready)?;
    let loaded = status.suspend()?;
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "INTEGRAÇÃO DA PLATAFORMA" }
            h1 { "WhatsApp oficial · Meta e n8n" }
            p {
                "Um único n8n atende todas as empresas. Cada cliente autoriza seu próprio WhatsApp pela Meta."
            }
        }
        section { class: "card max-w-2xl",
            h2 { "Conexão oficial" }
            p { class: "mt-3",
                if loaded() == Ok(true) {
                    "Configuração do servidor disponível. A validação final ocorre ao conectar cada WhatsApp."
                } else {
                    "Aguardando a configuração do aplicativo empresarial na Meta."
                }
            }
            ol { class: "mt-5 list-decimal space-y-3 pl-5 text-slate-600",
                li {
                    "Crie o aplicativo empresarial com o produto WhatsApp e configure a autorização das empresas pela Meta."
                }
                li { "Configure as credenciais do servidor e o recebimento seguro de mensagens no n8n." }
                li {
                    "Após a preparação, cada cliente poderá clicar em Conectar WhatsApp no Atendente Comercial."
                }
            }
            p { class: "mt-5 text-sm text-slate-500",
                "O número cadastrado no Portfólio é apenas um contato público. Somente a autorização confirmada pela Meta vincula um WhatsApp à conta. Um número não pode atender duas contas ao mesmo tempo."
            }
            p { class: "mt-3 text-sm text-slate-500",
                "O catálogo é solicitado sem parâmetros de produto ou empresa. A credencial temporária de cada evento identifica exclusivamente a conta autorizada. A chave global antiga não é aceita nesse fluxo."
            }
        }
    }
}
