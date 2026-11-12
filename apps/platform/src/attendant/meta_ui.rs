use dioxus::prelude::*;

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
                if status.available {
                    a {
                        class: "button primary",
                        href: "/api/v1/attendant/meta/connect",
                        "Conectar WhatsApp"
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
