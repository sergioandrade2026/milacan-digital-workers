use dioxus::prelude::*;
use numamatsu_finance::inter::{Configuration, ConnectionStatus, Environment, PaymentMode};

#[cfg(feature = "server")]
fn access(account: &str, csrf: Option<&str>) -> Result<String, ServerFnError> {
    let (db, s) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    numamatsu_core::administration::infrastructure::use_cases::client(&db, &s, account)
        .map_err(ServerFnError::new)?;
    numamatsu_core::company::require(&db, account).map_err(ServerFnError::new)?;
    Ok(s.user.id)
}
#[cfg(feature = "server")]
fn step_up(account: &str, csrf: &str, password: &str) -> Result<String, ServerFnError> {
    let actor = access(account, Some(csrf))?;
    let c = crate::transport::security::context()?;
    let token =
        crate::transport::security::cookie(&c, &crate::transport::security::name("session"));
    let mut db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let s = numamatsu_core::identity::infrastructure::use_cases::reauthenticate(
        &mut db, &token, password,
    )
    .map_err(ServerFnError::new)?;
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    Ok(actor)
}
#[server]
pub async fn configuration(
    account: String,
) -> Result<(Configuration, ConnectionStatus), ServerFnError> {
    access(&account, None)?;
    let mut config = numamatsu_finance::inter::repository::Repository::configured()
        .and_then(|r| r.configuration(&account))
        .map_err(ServerFnError::new)?
        .map(|(c, _)| c)
        .unwrap_or_default();
    config.client_secret.clear();
    config.certificate_pem.clear();
    config.private_key_pem.clear();
    let status = numamatsu_finance::inter::service::status(&account).map_err(ServerFnError::new)?;
    Ok((config, status))
}
#[server]
pub async fn save(
    account: String,
    mut config: Configuration,
    csrf: String,
    password: String,
    otp: String,
) -> Result<ConnectionStatus, ServerFnError> {
    config.mode = PaymentMode::Production;
    config.environment = Environment::Production;
    let actor = step_up(&account, &csrf, &password)?;
    let mut repository = numamatsu_finance::inter::repository::Repository::configured()
        .map_err(ServerFnError::new)?;
    let current_production = repository
        .checkout_mode(&account)
        .map_err(ServerFnError::new)?
        == PaymentMode::Production;
    if current_production || config.mode == PaymentMode::Production {
        numamatsu_finance::inter::mfa::Repository::configured()
            .and_then(|mut r|r.authorize(&actor,&otp))
            .map_err(|_|ServerFnError::new("Ative seu autenticador e informe um código válido ainda não utilizado ou um código de recuperação."))?;
    }
    let config = repository
        .effective_configuration(&account, config)
        .map_err(ServerFnError::new)?;
    if config.mode == PaymentMode::Production {
        config.validate().map_err(ServerFnError::new)?;
        numamatsu_finance::inter::client::InterClient::new(config.clone())
            .map_err(ServerFnError::new)?
            .check_connection()
            .await
            .map_err(ServerFnError::new)?;
    }
    // External validation can take seconds: revocation during OAuth must still take effect.
    access(&account, Some(&csrf))?;
    repository
        .save_configuration_audited(&account, config, &actor)
        .map_err(ServerFnError::new)?;
    numamatsu_finance::inter::service::status(&account).map_err(ServerFnError::new)
}
#[server]
pub async fn check(account: String, csrf: String, password: String) -> Result<bool, ServerFnError> {
    step_up(&account, &csrf, &password)?;
    numamatsu_finance::inter::service::check_connection(&account)
        .await
        .map_err(ServerFnError::new)?;
    Ok(true)
}
#[server]
pub async fn company() -> Result<Option<String>, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    numamatsu_core::company::selected(&db).map_err(ServerFnError::new)
}
#[server]
pub async fn bind_company(account: String, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::company::bind(&mut db, &s, &account).map_err(ServerFnError::new)
}
#[component]
pub fn AdminFinance() -> Element {
    let mut page = use_signal(|| 0u32);
    let accounts = use_server_future(move || crate::administration::api::accounts(page()))?;
    let mut binding = use_server_future(company)?;
    let mut selected = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        div{class:"page-heading",p{class:"eyebrow","ADMINISTRAÇÃO"}h1{"Milacan · Inter PJ e Pix"}}
        super::mfa::MfaSettings{}
        match &*binding.read(){
            Some(Ok(Some(account)))=>rsx!{ClientConfiguration{account:account.clone()}},
            Some(Ok(None))=>rsx!{
                div{class:"card mt-6",h2{"Empresa desta instalação"}p{"Selecione a conta da Milacan. Esta definição vincula o atendimento e o Pix à única empresa da plataforma e não pode ser trocada por esta tela."}
                    label{"Conta da Milacan" select{value:selected(),onchange:move|e|selected.set(e.value()),option{value:"","Selecione a conta"}
                        if let Some(Ok(items))=&*accounts.read(){for item in items.iter().filter(|i|i.account.active){option{value:item.account.id.clone(),"{item.account.name} · {item.owner_email}"}}}
                    }}
                    button{class:"button secondary",disabled:page()==0,onclick:move|_|{selected.set(String::new());page.set(page().saturating_sub(1));},"Anterior"}
                    button{class:"button secondary",disabled:!matches!(&*accounts.read(),Some(Ok(items)) if items.len()==20),onclick:move|_|{selected.set(String::new());page+=1;},"Próxima"}
                    button{class:"button primary",disabled:selected().is_empty()||busy(),onclick:move|_|async move{busy.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;bind_company(selected(),csrf).await}.await;match result{Ok(())=>binding.restart(),Err(e)=>error.set(e.to_string())}busy.set(false);},"Definir empresa Milacan"}
                }
            },
            Some(Err(e))=>rsx!{numamatsu_ui::Notice{message:e.to_string()}},
            None=>rsx!{p{"Carregando empresa…"}}
        }
        if let Some(Err(e))=&*accounts.read(){numamatsu_ui::Notice{message:e.to_string()}}
        numamatsu_ui::Notice{message:error()}
    }
}
#[component]
fn ClientConfiguration(account: String) -> Element {
    let a = account.clone();
    let mut data = use_server_future(move || configuration(a.clone()))?;
    let loaded = data.suspend()?;
    rsx! {match loaded(){
     Ok((config,status))=>rsx!{CredentialsForm{account,initial:config,status,onrefresh:move|_|data.restart()}},
     Err(e)=>rsx!{numamatsu_ui::Notice{message:e.to_string()}}
    }}
}
#[component]
fn CredentialsForm(
    account: String,
    initial: Configuration,
    status: ConnectionStatus,
    onrefresh: EventHandler<()>,
) -> Element {
    let mut config = use_signal(|| Configuration {
        mode: PaymentMode::Production,
        environment: Environment::Production,
        ..initial
    });
    let mut password = use_signal(String::new);
    let mut otp = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let configured = status.configured;
    rsx! {
     div{class:"card mt-6",
      div{class:"mb-6 flex flex-wrap items-center justify-between gap-3",h2{"Credenciais do Inter"}span{class:"badge",if configured{"Configuração salva"}else{"Não configurado"}}}
      form{onsubmit:{let account=account.clone();move|event|{
       event.prevent_default();
       let account=account.clone();async move{
        busy.set(true);message.set(String::new());success.set(false);
        let result=async{let csrf=crate::identity::api::csrf().await?;save(account,config(),csrf,password(),otp()).await}.await;
        password.set(String::new());otp.set(String::new());
        match result{Ok(_)=>{config.write().client_secret.clear();config.write().certificate_pem.clear();config.write().private_key_pem.clear();success.set(true);message.set("Configuração salva.".into());onrefresh.call(());},Err(e)=>message.set(e.to_string())}
        busy.set(false);
       }
      }},
      fieldset{disabled:busy(),class:"grid min-w-0 grid-cols-1 gap-5 sm:grid-cols-2",
       p{class:"sm:col-span-2","Pix de produção da conta PJ da Milacan. Preencha as credenciais para habilitar compras reais."}
       label{class:"grid gap-2",span{"Validade do Pix (minutos)"}input{r#type:"number",min:1,max:1440,required:true,value:config().expiration_seconds/60,oninput:move|e|if let Ok(n)=e.value().parse::<u32>(){config.write().expiration_seconds=n.saturating_mul(60);}}}
       label{class:"grid gap-2",span{"Verificar pagamento a cada (segundos)"}input{r#type:"number",min:15,max:300,required:true,value:config().poll_seconds,oninput:move|e|if let Ok(n)=e.value().parse(){config.write().poll_seconds=n;}}}

       label{class:"grid gap-2",span{"Client ID"}input{r#type:"text",autocomplete:"off",value:config().client_id,placeholder:"",oninput:move|e|config.write().client_id=e.value()}}
       label{class:"grid gap-2",span{"Client Secret"}input{r#type:"password",autocomplete:"off",value:config().client_secret,placeholder:if configured{"Já cadastrado; deixe vazio para manter"}else{""},oninput:move|e|config.write().client_secret=e.value()}}
       label{class:"grid gap-2",span{"Chave Pix"}input{r#type:"text",autocomplete:"off",value:config().pix_key,placeholder:"",oninput:move|e|config.write().pix_key=e.value()}}
       label{class:"grid gap-2",span{"Conta corrente (opcional)"}input{r#type:"text",autocomplete:"off",value:config().bank_account,placeholder:"",oninput:move|e|config.write().bank_account=e.value()}}
       label{class:"grid min-w-0 gap-2 sm:col-span-2",span{"Certificado (.crt ou .pem)"}textarea{class:"min-h-32 font-mono text-xs",spellcheck:"false",autocomplete:"off",value:config().certificate_pem,placeholder:if configured{"Já cadastrado; deixe vazio para manter"}else{"Cole o conteúdo do arquivo PEM"},oninput:move|e|config.write().certificate_pem=e.value()}}
       label{class:"grid min-w-0 gap-2 sm:col-span-2",span{"Chave privada (.key ou .pem)"}textarea{class:"min-h-32 font-mono text-xs",spellcheck:"false",autocomplete:"off",value:config().private_key_pem,placeholder:if configured{"Já cadastrado; deixe vazio para manter"}else{"Cole o conteúdo do arquivo PEM"},oninput:move|e|config.write().private_key_pem=e.value()}}
      }
      label{class:"mt-5 grid gap-2",span{"Sua senha de administrador"}input{r#type:"password",autocomplete:"current-password",required:true,value:password(),oninput:move|e|password.set(e.value())}}
      if config().mode==PaymentMode::Production || status.mode==PaymentMode::Production {label{class:"mt-4 grid gap-2",span{"Código do autenticador ou de recuperação"}input{r#type:"text",autocomplete:"one-time-code",maxlength:32,required:true,value:otp(),oninput:move|e|otp.set(e.value())}}}
      numamatsu_ui::Notice{message:message(),success:success()}
      div{class:"mt-6 flex flex-col gap-3 sm:flex-row",
       button{r#type:"submit",class:"button primary",disabled:busy(),if busy(){"Aguarde…"}else{"Salvar configuração"}}
       button{r#type:"button",class:"button secondary",disabled:busy()||!configured,onclick:move|_|{
        let account=account.clone();async move{
         busy.set(true);message.set(String::new());success.set(false);
         let result=async{let csrf=crate::identity::api::csrf().await?;check(account,csrf,password()).await}.await;
         password.set(String::new());
         match result{Ok(_)=>{success.set(true);message.set("Conexão com o Inter verificada.".into());},Err(e)=>message.set(e.to_string())}
         busy.set(false);
        }
       },"Verificar conexão salva"}
      }
      }
     }
     div{class:"card mt-6",h2{"Checkout"}p{class:"mt-2 text-sm text-slate-600",if status.mode==PaymentMode::Production{"Produção ativa. As compras usam Pix real e a confirmação vem do Inter."}else{"Compras indisponíveis até salvar e validar as credenciais de produção."}}}
    }
}
