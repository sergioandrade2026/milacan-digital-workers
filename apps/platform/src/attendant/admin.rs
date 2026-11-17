use dioxus::prelude::*;

#[server]
pub async fn context_endpoint() -> Result<String, ServerFnError> {
    super::api::service_management(None)?;
    Ok(format!(
        "{}/api/v1/attendant/solicitar-contexto-service",
        crate::transport::security::origin()
    ))
}

#[component]
pub fn AdminAttendant() -> Element {
    let endpoint = use_server_future(context_endpoint)?;
    let mut connection = use_server_future(super::api::service_connection)?;
    let mut secret = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let active = connection
        .read()
        .as_ref()
        .is_some_and(|r| matches!(r, Ok(Some(_))));
    rsx! {
        Link { to: crate::application::Route::AdminModules {}, class: "button secondary mb-5", "← Módulos" }
        div { class: "page-heading",
            p { class: "eyebrow", "ATENDENTE COMERCIAL" }
            h1 { "Contexto do agente · HTTP" }
            p { "A plataforma fornece somente o catálogo autorizado da Milacan. Configure o app no site da Meta e o WhatsApp diretamente no n8n." }
        }
        section { class: "card mb-6",
            h2 { "Requisição do n8n" }
            p { "WhatsApp Trigger → Buscar contexto Milacan → AI Agent → Send message. O envio e as credenciais da Meta ficam no n8n." }
            if let Some(Ok(url)) = &*endpoint.read() {
                label { "URL HTTPS da API" input { readonly: true, value: url.clone() } }
            }
            label { "URL interna entre contêineres" input { readonly: true, value: "http://milacan-platform:8080/api/v1/attendant/solicitar-contexto-service" } }
            p { "Use POST, sem corpo. Na credencial Header Auth do n8n, informe Name: Authorization e Value: Bearer seguido de um espaço e da chave abaixo." }
            p { "O endereço interno exige a rede milacan-context compartilhada. Se ela não estiver disponível, use a URL HTTPS. Não use localhost dentro do contêiner do n8n." }
            a { class: "button secondary", href: "/api/v1/attendant/fluxo-compartilhado", download: "milacan-contexto-n8n.json", "Baixar fluxo n8n" }
        }
        section { class: "card",
            h2 { "Chave de acesso ao contexto" }
            if active { p { class: "badge", "Chave ativa · validade de 90 dias" } }
            if let Some(Err(e)) = &*connection.read() { numamatsu_ui::Notice { message: e.to_string() } }
            if !secret().is_empty() {
                label { "Nova chave — copie antes de sair" textarea { readonly: true, rows: 3, value: secret(), class: "font-mono text-xs" } }
            }
            div { class: "actions",
                button { class: "button primary", disabled: busy(), onclick: move |_| async move {
                    busy.set(true);
                    let result = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::rotate_service(csrf).await
                    }.await;
                    match result {
                        Ok(value) => { secret.set(value); error.set(String::new()); connection.restart(); }
                        Err(e) => error.set(e.to_string()),
                    }
                    busy.set(false);
                }, if active { "Substituir chave" } else { "Gerar chave" } }
                if active {
                    button { class: "button danger", disabled: busy(), onclick: move |_| async move {
                        busy.set(true);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::api::revoke_service(csrf).await
                        }.await;
                        match result {
                            Ok(()) => { secret.set(String::new()); error.set(String::new()); connection.restart(); }
                            Err(e) => error.set(e.to_string()),
                        }
                        busy.set(false);
                    }, "Revogar chave" }
                }
            }
            p { "A chave permite ler somente o contexto filtrado da Milacan. Consultas exigem Portfólio e Atendente ativos e respeitam categorias, itens e campos permitidos. Revogar ou substituir invalida a chave anterior." }
            Link { to: crate::application::Route::AdminFinance {}, class: "button secondary mt-4", "Definir conta Milacan" }
        }
        numamatsu_ui::Notice { message: error() }
    }
}

#[cfg(feature = "server")]
#[get("/api/v1/attendant/fluxo-compartilhado")]
pub async fn shared_workflow() -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    super::api::service_management(None)?;
    Ok(dioxus::server::axum::response::Response::builder()
        .header("content-type", "application/json")
        .header("cache-control", "no-store")
        .header(
            "content-disposition",
            "attachment; filename=\"milacan-contexto-n8n.json\"",
        )
        .body(dioxus::server::axum::body::Body::from(
            include_bytes!("../../../../deploy/n8n-shared-whatsapp.json").to_vec(),
        ))
        .expect("static response headers"))
}
