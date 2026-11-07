use dioxus::prelude::*;
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Setup {
    pub secret: String,
    pub qr: String,
}
#[cfg(feature = "server")]
fn admin(csrf: Option<&str>, password: Option<&str>) -> Result<String, ServerFnError> {
    let (mut db, s) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    numamatsu_core::authorization::application::admin(&s).map_err(ServerFnError::new)?;
    if let Some(password) = password {
        let c = crate::transport::security::context()?;
        let token =
            crate::transport::security::cookie(&c, &crate::transport::security::name("session"));
        numamatsu_core::identity::infrastructure::use_cases::reauthenticate(
            &mut db, &token, password,
        )
        .map_err(ServerFnError::new)?;
    }
    Ok(s.user.id)
}
#[server]
pub async fn mfa_status() -> Result<bool, ServerFnError> {
    let a = admin(None, None)?;
    numamatsu_finance::inter::mfa::Repository::configured()
        .and_then(|r| r.enabled(&a))
        .map_err(ServerFnError::new)
}
#[server]
pub async fn mfa_begin(password: String, csrf: String) -> Result<Setup, ServerFnError> {
    let a = admin(Some(&csrf), Some(&password))?;
    let setup = numamatsu_finance::inter::mfa::Repository::configured()
        .and_then(|mut r| r.begin(&a))
        .map_err(|_| {
            ServerFnError::new("Não foi possível iniciar. Confira se o autenticador já está ativo.")
        })?;
    Ok(Setup {
        secret: setup.secret,
        qr: setup.qr,
    })
}
#[server]
pub async fn mfa_enable(
    code: String,
    password: String,
    csrf: String,
) -> Result<Vec<String>, ServerFnError> {
    let a = admin(Some(&csrf), Some(&password))?;
    numamatsu_finance::inter::mfa::Repository::configured()
        .and_then(|mut r| r.enable(&a, &code))
        .map_err(|_| ServerFnError::new("Código inválido, já usado ou configuração expirada."))
}
#[component]
pub fn MfaSettings() -> Element {
    let mut status = use_server_future(mfa_status)?;
    let mut password = use_signal(String::new);
    let mut code = use_signal(String::new);
    let mut setup = use_signal(|| None::<Setup>);
    let mut backups = use_signal(Vec::<String>::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let enabled = matches!(&*status.read(), Some(Ok(true)));
    rsx! {section{class:"card mt-6 min-w-0",h2{"Segurança bancária"}
      if !backups().is_empty(){
       p{class:"mt-3 text-sm text-slate-600","Guarde estes códigos de recuperação em um local seguro. Cada código só funciona uma vez."}
       div{class:"mt-3 grid gap-2 rounded-xl bg-slate-50 p-4 font-mono text-xs break-all sm:grid-cols-2",for b in backups(){code{"{b}"}}}
       button{class:"button secondary mt-4",onclick:move|_|backups.set(Vec::new()),"Já guardei os códigos"}
      }else if enabled{p{class:"mt-3 text-sm text-slate-600","Autenticador ativo. Alterações bancárias em Produção exigem sua senha e um código."}}
      else{
       p{class:"mt-3 text-sm text-slate-600","Ative seu aplicativo autenticador antes de usar pagamentos em Produção."}
       label{class:"mt-4 grid gap-2",span{"Sua senha de administrador"}input{r#type:"password",autocomplete:"current-password",value:password(),oninput:move|e|password.set(e.value())}}
       if let Some(s)=setup(){
        img{class:"mx-auto my-4 h-56 w-56",src:s.qr,alt:"QR code para configurar autenticador"}
        label{class:"grid gap-2",span{"Chave para configuração manual"}input{readonly:true,value:s.secret}}
        label{class:"mt-4 grid gap-2",span{"Código do autenticador"}input{r#type:"text",inputmode:"numeric",maxlength:6,autocomplete:"one-time-code",value:code(),oninput:move|e|code.set(e.value())}}
        button{class:"button primary mt-4",disabled:busy(),onclick:move|_|async move{busy.set(true);error.set(String::new());let result=async{let csrf=crate::identity::api::csrf().await?;mfa_enable(code(),password(),csrf).await}.await;password.set(String::new());code.set(String::new());match result{Ok(codes)=>{setup.set(None);backups.set(codes);status.restart();},Err(e)=>error.set(e.to_string())}busy.set(false);},"Ativar autenticador"}
       }else{
        button{class:"button primary mt-4",disabled:busy(),onclick:move|_|async move{busy.set(true);error.set(String::new());let result=async{let csrf=crate::identity::api::csrf().await?;mfa_begin(password(),csrf).await}.await;match result{Ok(s)=>setup.set(Some(s)),Err(e)=>error.set(e.to_string())}busy.set(false);},"Configurar autenticador"}
       }
      }
      numamatsu_ui::Notice{message:error()}
    }}
}
