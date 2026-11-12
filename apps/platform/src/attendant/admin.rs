use dioxus::prelude::*;
use numamatsu_commercial_attendant::meta::{IntegrationInput, IntegrationOverview};

#[server]
pub async fn integration_configuration() -> Result<(IntegrationOverview, String), ServerFnError> {
    let repo = super::api::service_management(None)?;
    use numamatsu_commercial_attendant::infrastructure::integration;
    let stored = repo.integration_config().map_err(ServerFnError::new)?;
    let saved = stored.is_some();
    let mut data = stored.unwrap_or_else(integration::legacy);
    if !saved && integration::validate(data.clone()).is_err() {
        data.enabled = false;
    }
    Ok((
        data.redacted(saved),
        format!(
            "{}/api/v1/attendant/meta/webhook",
            crate::transport::security::origin()
        ),
    ))
}
#[server]
pub async fn save_configuration(data: IntegrationInput, csrf: String) -> Result<(), ServerFnError> {
    let mut repo = super::api::service_management(Some(&csrf))?;
    repo.save_integration_config(data)
        .map_err(ServerFnError::new)
}
#[server]
pub async fn generate_secret(csrf: String) -> Result<String, ServerFnError> {
    super::api::service_management(Some(&csrf))?;
    Ok(numamatsu_commercial_attendant::infrastructure::meta::random())
}
#[component]
pub fn AdminAttendant() -> Element {
    let mut config = use_server_future(integration_configuration)?;
    let loaded = config.suspend()?;
    rsx! {
        Link { to: crate::application::Route::AdminModules {}, class: "mb-5 inline-flex min-h-11 items-center gap-2 text-sm font-medium text-indigo-700", "← Módulos da plataforma" }
        div { class: "page-heading",
            p { class: "eyebrow", "CONFIGURAÇÕES · ATENDENTE COMERCIAL" }
            h1 { "WhatsApp oficial · Meta e n8n" }
            p {
                "Configure uma vez para a Numamatsu. Cada cliente autoriza seu próprio WhatsApp; o app identifica a empresa e prepara o contexto automaticamente."
            }
        }
        match loaded() {
            Ok((overview, callback)) => rsx! {
                MetaSetupChecklist {app_id:overview.app_id.clone(),config_id:overview.config_id.clone(),origin:callback.trim_end_matches("/api/v1/attendant/meta/webhook").to_string()}
                ConfigurationForm { overview, callback: callback.clone(), onrefresh: move |_| config.restart() }
                details {class:"card mt-6",summary {class:"cursor-pointer font-semibold","Acesso alternativo à API"}ContextAccess { endpoint: callback.replace("/meta/webhook", "/solicitar-contexto-service") }}
            },
            Err(_) => rsx! {
                numamatsu_ui::Empty {
                    title: "Configuração indisponível",
                    description: "Entre como administrador da plataforma para gerenciar esta integração.",
                }
            },
        }
    }
}
#[component]
fn MetaSetupChecklist(app_id: String, config_id: String, origin: String) -> Element {
    let domain = origin
        .split_once("://")
        .map(|(_, host)| host)
        .unwrap_or(&origin)
        .trim_end_matches('/')
        .to_string();
    rsx! {
        details {class:"card mb-5 min-w-0",
            summary {class:"cursor-pointer font-semibold","Preparar a conexão do WhatsApp Business na Meta"}
            p {class:"mt-4 text-sm break-all","Aplicativo salvo: " code {"{app_id}"} ". Configuração de cadastro salva: " code {"{config_id}"} "."}
            ol {class:"mt-4 list-decimal space-y-3 pl-5 text-sm text-slate-600",
                li {"Em Configurações do app → Básico, adicione em Domínios do app: " code{class:"break-all","{domain}"} ". No endereço do site, use " code{class:"break-all","{origin}/"} "."}
                li {"Em Login do Facebook para Empresas → Configurações de OAuth, ative Login OAuth do cliente e Login OAuth da Web. Em URIs de redirecionamento OAuth válidos, cadastre exatamente: " code{class:"break-all","{origin}/api/v1/attendant/meta/oauth/callback"} ". O retorno de login é diferente do webhook de mensagens."}
                li {"No mesmo aplicativo, abra Login do Facebook para Empresas → Configurações. Confira se o Configuration ID salvo acima é da variação WhatsApp Embedded Signup v4, com token de usuário do sistema, ativos de contas do WhatsApp e permissões de gerenciamento e mensagens do WhatsApp. O ID da configuração não é o ID do aplicativo."}
                li {"Login e permissões do Facebook, sem seleção de empresa e WhatsApp, não confirmam a vinculação. Em Apps conectados, uma lista de permissões sem ativos compartilhados também não comprova acesso a um número."}
                li {"Confira o portfólio empresarial que possui o WhatsApp do cliente. Os ativos do portfólio da Numamatsu não representam automaticamente os ativos de outra empresa atendida pela plataforma."}
                li {"A conexão solicita o WhatsApp Business existente com coexistência. A Meta pede login para autorizar a empresa e apresenta as etapas de confirmação no aplicativo quando disponíveis. Não exclua a conta do celular nem migre o número para uso exclusivo na API."}
            }
            if !app_id.is_empty() {
                a {class:"button secondary mt-4",href:format!("https://developers.facebook.com/apps/{app_id}/settings/basic/"),target:"_blank",rel:"noopener noreferrer","Abrir aplicativo na Meta"}
            }
            p {class:"mt-3 text-sm text-slate-500","Salvar os IDs valida os dados locais, mas não confirma a configuração nem as liberações no painel da Meta."}
        }
    }
}
#[component]
fn ConfigurationForm(
    overview: IntegrationOverview,
    callback: String,
    onrefresh: EventHandler<()>,
) -> Element {
    let mut enabled = use_signal(|| overview.enabled);
    let mut app_id = use_signal(|| overview.app_id.clone());
    let mut config_id = use_signal(|| overview.config_id.clone());
    let mut version = use_signal(|| overview.version.clone());
    let mut n8n_url = use_signal(|| overview.n8n_url.clone());
    let mut app_secret = use_signal(String::new);
    let mut verify_token = use_signal(String::new);
    let mut n8n_key = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    rsx! {
        form {
            class: "grid min-w-0 gap-5 xl:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)]",
            onsubmit: move |event| async move {
                event.prevent_default();
                busy.set(true);
                message.set(String::new());
                success.set(false);
                let input = IntegrationInput {
                    enabled: enabled(),
                    app_id: app_id(),
                    config_id: config_id(),
                    version: version(),
                    n8n_url: n8n_url(),
                    app_secret: app_secret(),
                    verify_token: verify_token(),
                    n8n_key: n8n_key(),
                };
                let result = async {
                    let csrf = crate::identity::api::csrf().await?;
                    save_configuration(input, csrf).await
                }
                    .await;
                match result {
                    Ok(()) => {
                        app_secret.set(String::new());
                        verify_token.set(String::new());
                        n8n_key.set(String::new());
                        message
                            .set(
                                "Configuração salva. As alterações já estão em uso pelo app."
                                    .into(),
                            );
                        success.set(true);
                        onrefresh.call(());
                    }
                    Err(e) => message.set(e.to_string()),
                }
                busy.set(false);
            },
            div { class: "min-w-0 space-y-5",
                section { class: "card min-w-0",
                    div { class: "flex flex-wrap items-center justify-between gap-3",
                        h2 { "Aplicativo da Meta" }
                        span { class: "badge",
                            if overview.saved {
                                "Configuração salva"
                            } else {
                                "Preparação pendente"
                            }
                        }
                    }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Copie os dados do aplicativo empresarial e da configuração de cadastro na Meta. Salvar aqui não substitui a autorização e a aprovação exigidas pela Meta."
                    }
                    fieldset { disabled: busy(), class: "mt-5 min-w-0",
                        label {
                            "ID do aplicativo Meta"
                            input {
                                r#type: "text",
                                inputmode: "numeric",
                                required: true,
                                maxlength: 32,
                                value: app_id(),
                                oninput: move |e| app_id.set(e.value()),
                            }
                        }
                        label {
                            "ID da configuração de cadastro"
                            input {
                                r#type: "text",
                                inputmode: "numeric",
                                required: true,
                                maxlength: 32,
                                value: config_id(),
                                oninput: move |e| config_id.set(e.value()),
                            }
                        }
                        label {
                            "Versão da API"
                            input {
                                r#type: "text",
                                required: true,
                                maxlength: 16,
                                placeholder: "v23.0",
                                value: version(),
                                oninput: move |e| version.set(e.value()),
                            }
                        }
                        SecretField {
                            label: "Segredo do aplicativo Meta",
                            value: app_secret,
                            configured: overview.app_secret_set,
                            generate: false,
                            busy,
                            onerror: move |error| {
                                success.set(false);
                                message.set(error);
                            },
                        }
                    }
                }
                section { class: "card min-w-0",
                    h2 { "Recebimento na Meta" }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Cadastre este endereço como callback do WhatsApp na Meta e use o mesmo token de verificação informado abaixo."
                    }
                    label { class: "mt-5",
                        "Endereço de recebimento na Meta"
                        input {
                            r#type: "text",
                            readonly: true,
                            value: callback,
                            class: "min-w-0 text-sm",
                        }
                    }
                    SecretField {
                        label: "Token de verificação da Meta",
                        value: verify_token,
                        configured: overview.verify_token_set,
                        generate: true,
                        busy,
                        onerror: move |error| {
                            success.set(false);
                            message.set(error);
                        },
                    }
                    p { class: "text-sm text-slate-500",
                        "Ao gerar um token, copie-o para a Meta antes de salvar. O valor não será exibido novamente depois de salvo."
                    }
                }
            }
            div { class: "min-w-0 space-y-5",
                section { class: "card min-w-0",
                    h2 { "Fluxo único do n8n" }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Use o mesmo fluxo para todos os clientes. As contas e os números são identificados pela plataforma."
                    }
                    a {class:"button secondary mt-4",href:"/api/v1/attendant/fluxo-compartilhado",download:"numamatsu-whatsapp.json","Baixar fluxo único"}
                    fieldset { disabled: busy(), class: "mt-5 min-w-0",
                        label {
                            "URL de produção do fluxo n8n"
                            input {
                                r#type: "url",
                                required: true,
                                maxlength: 2048,
                                placeholder: "https://n8n.numamatsu.site/webhook/numamatsu-whatsapp",
                                value: n8n_url(),
                                oninput: move |e| n8n_url.set(e.value()),
                            }
                        }
                        SecretField {
                            label: "Chave de recebimento do n8n",
                            value: n8n_key,
                            configured: overview.n8n_key_set,
                            generate: true,
                            busy,
                            onerror: move |error| {
                                success.set(false);
                                message.set(error);
                            },
                        }
                    }
                    p { class: "text-sm text-slate-500",
                        "Use a mesma chave na autenticação do fluxo n8n, no campo x-numamatsu-webhook-key. Ao gerar uma nova chave, atualize o n8n antes de salvar."
                    }
                }
                section { class: "card min-w-0",
                    h2 { "Disponibilidade" }
                    label { class: "checkbox-label mt-4",
                        input {
                            r#type: "checkbox",
                            checked: enabled(),
                            disabled: busy(),
                            onchange: move |e| enabled.set(e.checked()),
                        }
                        "Integração ativa"
                    }
                    p { class: "mt-3 text-sm text-slate-500",
                        "Desative e salve para pausar a conexão de todas as empresas. As configurações e os vínculos dos clientes são mantidos."
                    }
                    p { class: "mt-4 text-sm text-slate-500",
                        "Campos secretos vazios mantêm o valor cadastrado. O app protege os segredos automaticamente; não é necessário configurar arquivos ou reiniciar o servidor."
                    }
                    button {
                        class: "button primary mt-5 w-full sm:w-auto",
                        r#type: "submit",
                        disabled: busy(),
                        if busy() {
                            "Salvando…"
                        } else {
                            "Salvar configuração"
                        }
                    }
                    numamatsu_ui::Notice { message: message(), success: success() }
                }
            }
        }
    }
}
#[component]
fn SecretField(
    label: String,
    mut value: Signal<String>,
    configured: bool,
    generate: bool,
    mut busy: Signal<bool>,
    onerror: EventHandler<String>,
) -> Element {
    let mut visible = use_signal(|| false);
    rsx! {
        div { class: "mb-5 min-w-0",
            label {
                "{label}"
                input {
                    r#type: if visible() { "text" } else { "password" },
                    autocomplete: "new-password",
                    maxlength: 4096,
                    disabled: busy(),
                    value: value(),
                    placeholder: if configured { "Já cadastrado; deixe vazio para manter" } else { "Ainda não cadastrado" },
                    oninput: move |e| value.set(e.value()),
                }
            }
            div { class: "flex flex-wrap gap-2",
                button {
                    r#type: "button",
                    class: "button secondary text-sm",
                    disabled: busy() || value().is_empty(),
                    onclick: move |_| visible.set(!visible()),
                    if visible() {
                        "Ocultar novo valor"
                    } else {
                        "Mostrar novo valor"
                    }
                }
                if generate {
                    button {
                        r#type: "button",
                        class: "button secondary text-sm",
                        disabled: busy(),
                        onclick: move |_| async move {
                            busy.set(true);
                            let result = async {
                                let csrf = crate::identity::api::csrf().await?;
                                generate_secret(csrf).await
                            }
                                .await;
                            match result {
                                Ok(secret) => {
                                    value.set(secret);
                                    visible.set(true);
                                }
                                Err(e) => onerror.call(e.to_string()),
                            }
                            busy.set(false);
                        },
                        "Gerar novo token"
                    }
                }
            }
        }
    }
}

#[component]
fn ContextAccess(endpoint: String) -> Element {
    let mut connection = use_server_future(super::api::service_connection)?;
    let mut secret = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let active = connection
        .read()
        .as_ref()
        .is_some_and(|r| matches!(r, Ok(Some(_))));
    rsx! {section {class:"card mb-6",h2 {"Acesso do n8n ao catálogo"}
        label {"Endereço da API" input {readonly:true,value:endpoint}}
        if active {span {class:"badge mb-4","Chave configurada"}}
        if !secret().is_empty(){label {"Nova chave de acesso" textarea {readonly:true,rows:3,class:"font-mono text-xs",value:secret()}}}
        div {class:"actions",button {class:"button primary",disabled:busy(),onclick:move |_|async move {busy.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::rotate_service(csrf).await}.await;match result{Ok(key)=>{secret.set(key);connection.restart();},Err(e)=>error.set(e.to_string())}busy.set(false);},if active {"Substituir chave"}else{"Gerar chave"}}
            if active {button {class:"button danger",disabled:busy(),onclick:move |_|async move {busy.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::revoke_service(csrf).await}.await;match result{Ok(())=>{secret.set(String::new());connection.restart();},Err(e)=>error.set(e.to_string())}busy.set(false);},"Revogar acesso"}}
        }
        numamatsu_ui::Notice {message:error()}
    }}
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
            "attachment; filename=\"numamatsu-whatsapp.json\"",
        )
        .body(dioxus::server::axum::body::Body::from(
            include_bytes!("../../../../deploy/n8n-shared-whatsapp.json").to_vec(),
        ))
        .expect("static response headers"))
}
