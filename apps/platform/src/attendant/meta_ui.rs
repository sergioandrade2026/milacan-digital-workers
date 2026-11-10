use dioxus::prelude::*;
use numamatsu_commercial_attendant::meta::{SignupDiagnostic, SignupResult};

#[component]
pub fn WhatsAppConnection() -> Element {
    let mut data = use_server_future(super::meta::connection)?;
    let loaded = data.suspend()?;
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut diagnostic = use_signal(|| None::<SignupDiagnostic>);
    let ready_to_launch =
        move || diagnostic().is_some_and(|d| d.ready_to_launch && !d.login_started);
    let status = loaded().unwrap_or(numamatsu_commercial_attendant::meta::ConnectionStatus {
        available: false,
        display_phone: None,
        expired: false,
    });
    let connected = status.display_phone.is_some();
    rsx! {
        section { class: "card mb-5 min-w-0",
            div { class: "flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between",
                div {
                    p { class: "eyebrow", "WHATSAPP OFICIAL" }
                    h2 { "WhatsApp da empresa" }
                    p { class: "mt-2 text-sm text-slate-500",
                        "Conecte o WhatsApp Business que você usa no celular."
                    }
                }
                span { class: "badge shrink-0",
                    if status.display_phone.is_some() && !status.expired {
                        "Conectado"
                    } else if status.expired {
                        "Reconectar"
                    } else {
                        "Não conectado"
                    }
                }
            }
            if let Some(phone) = status.display_phone {
                p { class: "mt-4 font-medium break-words", "{phone}" }
            }
            if !status.available {
                p { class: "mt-4 rounded-xl bg-slate-50 p-4 text-sm text-slate-600",
                    "Conexão indisponível no momento."
                }
            }
            div { class: "actions mt-5",
                button {
                    class: "button primary",
                    disabled: busy() || !status.available,
                    onclick: move |_| async move {
                        busy.set(true);
                        message.set(String::new());
                        diagnostic.set(None);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            let signup = super::meta::begin(csrf.clone()).await?;
                            let mut script = document::eval(include_str!("../../assets/meta-signup.js"));
                            script
                                .send(signup.clone())
                                .map_err(|_| ServerFnError::new(
                                    "Não foi possível abrir a conexão com a Meta.",
                                ))?;
                            let result: SignupResult = loop {
                                let update: SignupResult = script
                                    .recv()
                                    .await
                                    .map_err(|_| ServerFnError::new("A comunicação com a janela da Meta foi interrompida. Feche a janela e tente novamente."))?;
                                diagnostic.set(update.diagnostic.clone());
                                if !update.progress {
                                    break update;
                                }
                            };
                            if !result.error.is_empty() {
                                return Err(ServerFnError::new(signup_failure(&result.error)));
                            }
                            if result.code.is_empty() {
                                return Err(
                                    ServerFnError::new(
                                        "A autorização da Meta não foi concluída. Tente conectar novamente.",
                                    ),
                                );
                            }
                            super::meta::complete(
                                    result.code,
                                    result.phone_id,
                                    result.waba_id,
                                    signup.nonce,
                                    csrf,
                                )
                                .await
                        }
                            .await;
                        match result {
                            Ok(()) => {
                                message.set("WhatsApp conectado.".into());
                                data.restart();
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    },
                    if busy() {
                        if diagnostic().is_some_and(|d| d.login_started) {
                            "Conectando…"
                        } else if ready_to_launch() {
                            "Conexão preparada"
                        } else {
                            "Preparando conexão…"
                        }
                    } else {
                        "Conectar WhatsApp"
                    }
                }
                button {
                    id: "numamatsu-meta-launch",
                    r#type: "button",
                    class: "button primary",
                    hidden: !busy() || !ready_to_launch(),
                    style: if !busy() || !ready_to_launch() { "display: none" } else { "display: inline-flex" },
                    disabled: !busy() || !ready_to_launch(),
                    "Continuar na Meta"
                }
                if busy() {
                    button {
                        class: "button secondary",
                        onclick: move |_| {
                            let _ = document::eval("window.dispatchEvent(new Event('numamatsu-meta-cancel'));");
                        },
                        "Cancelar conexão"
                    }
                }
                button {
                    class: "button danger",
                    disabled: busy() || !connected,
                    onclick: move |_| async move {
                        busy.set(true);
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            super::meta::disconnect(csrf).await
                        }
                            .await;
                        match result {
                            Ok(()) => {
                                message.set("WhatsApp desconectado.".into());
                                data.restart();
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    },
                    "Desconectar"
                }
            }
            if let Some(observed) = diagnostic() {
                if busy() {
                    p { class: "mt-3 text-sm text-slate-600", "{signup_progress(&observed)}" }
                }
                details { class: "mt-3 text-sm text-slate-500",
                    summary { "Diagnóstico da conexão" }
                    p { "Retorno do SDK: {received(observed.sdk_callback)}" }
                    p { "Login iniciado: {yes_no(observed.login_started)}" }
                    p { "Ativação do clique: {activation(observed.user_activation)}" }
                    p { "Resposta de autenticação: {received(observed.auth_response)}" }
                    p { "Token no retorno: {received(observed.access_token)}" }
                    p { "Estado do SDK: {sdk_status(&observed.sdk_status)}" }
                    p { "Autorização: {received(observed.authorization)}" }
                    p { "Evento de cadastro: {received(observed.signup_event)}" }
                    p { "Conclusão do cadastro: {received(observed.completion)}" }
                    p { "Mensagem do Facebook: {received(observed.facebook_message)}" }
                    p { "Retorno por outra origem do Facebook: {yes_no(observed.other_facebook_origin)}" }
                    p { "Recurso bloqueado pelo navegador: {yes_no(observed.browser_blocked)}" }
                }
            }
            numamatsu_ui::Notice {
                message: message(),
                success: message() == "WhatsApp conectado." || message() == "WhatsApp desconectado.",
            }
        }
    }
}

fn received(value: bool) -> &'static str {
    if value {
        "recebido"
    } else {
        "não recebido"
    }
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "sim"
    } else {
        "não"
    }
}

fn activation(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "ativa",
        Some(false) => "expirada",
        None => "não informada",
    }
}

fn sdk_status(value: &str) -> &'static str {
    match value {
        "connected" => "login reconhecido pelo Facebook",
        "not_authorized" => "não autorizado",
        "unknown" => "desconhecido",
        "other" => "outro retorno",
        _ => "aguardando retorno",
    }
}

fn signup_progress(observed: &SignupDiagnostic) -> &'static str {
    if observed.browser_blocked {
        "O navegador bloqueou um recurso da conexão com a Meta."
    } else if observed.ready_to_launch && !observed.login_started {
        "Preparação concluída. Clique em Continuar na Meta para abrir o cadastro."
    } else if observed.authorization && observed.completion {
        "Confirmando o WhatsApp com a Meta…"
    } else if observed.completion {
        "Cadastro concluído. Aguardando a autorização da Meta…"
    } else if observed.authorization {
        "Autorização recebida. Confirmando qual WhatsApp foi autorizado…"
    } else if observed.access_token {
        "Login do Facebook recebido. Aguardando a autorização do cadastro de WhatsApp…"
    } else {
        "Aguardando o retorno da janela da Meta…"
    }
}

fn signup_failure(code: &str) -> &'static str {
    match code {
        "jssdk_disabled" => "A administração precisa ativar Login com o SDK do JavaScript no aplicativo da Meta.",
        "domain_not_allowed" => "A administração precisa autorizar o domínio da Numamatsu nas configurações do aplicativo da Meta.",
        "sdk_load" => "Não foi possível carregar a conexão da Meta. Confira sua internet e se o navegador bloqueou o SDK do Facebook.",
        "browser_blocked" => "O navegador bloqueou um recurso necessário da Meta. Consulte o diagnóstico da conexão para a administração verificar a política de segurança do site.",
        "launch_unavailable" => "Não foi possível preparar o botão da Meta. Atualize a página e tente novamente.",
        "user_activation_required" => "O navegador não reconheceu o clique para abrir a Meta. Cancele a tentativa e use novamente os botões Conectar WhatsApp e Continuar na Meta.",
        "cancelled" => "O cadastro foi cancelado na janela da Meta. Tente conectar novamente.",
        "authorization_missing" => "A Meta não devolveu a autorização necessária para conectar. Feche as janelas da Meta e tente novamente no navegador, permitindo pop-ups. Se continuar, peça à administração para conferir a configuração do cadastro incorporado.",
        "unexpected_token_response" => "O Facebook devolveu um token de login, mas não o código necessário para conectar o WhatsApp. A administração deve conferir se o ID salvo corresponde à configuração WhatsApp Embedded Signup do mesmo aplicativo Meta.",
        "signup_result_missing" => "A autorização chegou, mas a Meta não informou qual WhatsApp foi conectado. Feche as janelas da Meta e refaça o cadastro.",
        "timeout" => "A conexão expirou. Feche a janela da Meta e tente novamente.",
        "unsupported_flow" => "A configuração da Meta não concluiu o cadastro de um WhatsApp Business existente. Peça à administração para conferir o cadastro incorporado e a disponibilidade da coexistência.",
        "invalid_result" => "A Meta não informou o WhatsApp conectado. Refaça a conexão pelo cadastro de WhatsApp Business existente.",
        _ => "A Meta não concluiu a conexão. A administração deve conferir o SDK JavaScript, os domínios permitidos e a configuração de cadastro do WhatsApp Business existente.",
    }
}
