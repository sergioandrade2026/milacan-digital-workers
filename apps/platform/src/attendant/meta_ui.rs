use dioxus::prelude::*;
use numamatsu_commercial_attendant::meta::SignupResult;

#[component]
pub fn WhatsAppConnection() -> Element {
    let mut data = use_server_future(super::meta::connection)?;
    let loaded = data.suspend()?;
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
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
                        let result = async {
                            let csrf = crate::identity::api::csrf().await?;
                            let signup = super::meta::begin(csrf.clone()).await?;
                            let mut script = document::eval(include_str!("../../assets/meta-signup.js"));
                            script
                                .send(signup.clone())
                                .map_err(|_| ServerFnError::new(
                                    "Não foi possível abrir a conexão com a Meta.",
                                ))?;
                            let result: SignupResult = script
                                .recv()
                                .await
                                .map_err(|_| ServerFnError::new("A comunicação com a janela da Meta foi interrompida. Feche a janela e tente novamente."))?;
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
                        "Conectando…"
                    } else {
                        "Conectar WhatsApp"
                    }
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
            numamatsu_ui::Notice {
                message: message(),
                success: message() == "WhatsApp conectado." || message() == "WhatsApp desconectado.",
            }
        }
    }
}

fn signup_failure(code: &str) -> &'static str {
    match code {
        "jssdk_disabled" => "A administração precisa ativar Login com o SDK do JavaScript no aplicativo da Meta.",
        "domain_not_allowed" => "A administração precisa autorizar o domínio da Numamatsu nas configurações do aplicativo da Meta.",
        "sdk_load" => "Não foi possível carregar a conexão da Meta. Confira sua internet e se o navegador bloqueou o SDK do Facebook.",
        "cancelled" => "O cadastro foi cancelado na janela da Meta. Tente conectar novamente.",
        "authorization_missing" => "A Meta não devolveu a autorização necessária para conectar. Feche as janelas da Meta e tente novamente no navegador, permitindo pop-ups. Se continuar, peça à administração para conferir a configuração do cadastro incorporado.",
        "signup_result_missing" => "A autorização chegou, mas a Meta não informou qual WhatsApp foi conectado. Feche as janelas da Meta e refaça o cadastro.",
        "timeout" => "A conexão expirou. Feche a janela da Meta e tente novamente.",
        "unsupported_flow" => "A configuração da Meta não concluiu o cadastro de um WhatsApp Business existente. Peça à administração para conferir o cadastro incorporado e a disponibilidade da coexistência.",
        "invalid_result" => "A Meta não informou o WhatsApp conectado. Refaça a conexão pelo cadastro de WhatsApp Business existente.",
        _ => "A Meta não concluiu a conexão. A administração deve conferir o SDK JavaScript, os domínios permitidos e a configuração de cadastro do WhatsApp Business existente.",
    }
}
