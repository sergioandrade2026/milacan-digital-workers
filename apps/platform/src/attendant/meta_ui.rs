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
                    h2 { "Conexão com a Meta" }
                    p { class: "mt-2 text-sm text-slate-500",
                        "Autorize seu WhatsApp pela Meta para o atendente receber mensagens da sua empresa. Cadastrar um número no Portfólio não ativa esta conexão."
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
                    "A conexão oficial está sendo preparada pela administração. Você já pode escolher os produtos e informações que deseja compartilhar."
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
                            let mut script = document::eval(
                                r#"
                                                (async () => { // connect.facebook.net/pt_BR/sdk.js';
                                                  let listener;
                                                  try {
                                                    const config=await dioxus.recv();
                                                    if (!window.FB) {
                                                      await new Promise((resolve,reject)=>{
                                                        const old=document.getElementById('numamatsu-meta-sdk');
                                                        if(old) old.remove();
                                                        const script=document.createElement('script');
                                                        script.id='numamatsu-meta-sdk'; script.src='https://connect.facebook.net/pt_BR/sdk.js';
                                                        script.onload=resolve; script.onerror=()=>reject(new Error('sdk'));
                                                        document.head.appendChild(script);
                                                      });
                                                    }
                                                    FB.init({appId:config.app_id,version:config.version,xfbml:false,autoLogAppEvents:false});
                                                    let finish, credentials;
                                                    let done=false;
                                                    const timer=setTimeout(()=>fail(),300000);
                                                    function clean(){clearTimeout(timer);if(listener)window.removeEventListener('message',listener);}
                                                    function fail(){if(done)return;done=true;clean();dioxus.send({code:'',phone_id:'',waba_id:''});}
                                                    function send(){if(done||!finish||!credentials)return;done=true;clean();dioxus.send({code:credentials,phone_id:finish.phone_number_id,waba_id:finish.waba_id});}
                                                    listener=(event)=>{
                                                      if(!['https://www.facebook.com','https://web.facebook.com'].includes(event.origin))return;
                                                      let data;try{data=typeof event.data==='string'?JSON.parse(event.data):event.data;}catch{return;}
                                                      if(data?.type!=='WA_EMBEDDED_SIGNUP')return;
                                                      if(data.event==='FINISH'){finish=data.data;send();}
                                                      else if(data.event==='CANCEL'||data.event==='ERROR')fail();
                                                    };
                                                    window.addEventListener('message',listener);
                                                    FB.login(response=>{credentials=response.authResponse?.code;if(!credentials){fail();return;}send();},
                                                      {config_id:config.config_id,response_type:'code',override_default_response_type:true,extras:{sessionInfoVersion:'3'}});
                                                  } catch { if(listener)window.removeEventListener('message',listener);dioxus.send({code:'',phone_id:'',waba_id:''}); }
                                                })();
                                            "#,
                            );
                            script
                                .send(signup.clone())
                                .map_err(|_| ServerFnError::new(
                                    "Não foi possível abrir a conexão com a Meta.",
                                ))?;
                            let result: SignupResult = script
                                .recv()
                                .await
                                .map_err(|_| ServerFnError::new("Conexão cancelada."))?;
                            if result.code.is_empty() {
                                return Err(
                                    ServerFnError::new(
                                        "Conexão cancelada. Permita a janela da Meta e tente novamente.",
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
