use dioxus::prelude::*;
use numamatsu_portfolio::domains::Domain;
#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub host: String,
    pub slug: String,
}
pub fn site() -> Option<Site> {
    try_consume_context::<Option<Site>>().flatten()
}
pub fn path(path: &str) -> String {
    if let Some(site) = site() {
        let base = format!("/p/{}", site.slug);
        if path == base {
            return "/".into();
        }
        if let Some(rest) = path.strip_prefix(&(base + "/")) {
            return format!("/{rest}");
        }
    }
    path.into()
}
pub fn route(route: crate::application::Route) -> String {
    path(&route.to_string())
}
#[cfg(feature = "server")]
fn repo() -> Result<numamatsu_portfolio::infrastructure::database::Repository, ServerFnError> {
    numamatsu_portfolio::infrastructure::database::Repository::configured()
        .map_err(ServerFnError::new)
}
#[cfg(feature = "server")]
pub fn request_host() -> Result<Option<String>, ServerFnError> {
    let Some(c) = dioxus::fullstack::FullstackContext::current() else {
        return Ok(None);
    };
    let host = c
        .parts_mut()
        .headers
        .get(http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let Some(host) = host else { return Ok(None) };
    let authority = host
        .parse::<http::uri::Authority>()
        .map_err(|_| ServerFnError::new("Domínio inválido."))?;
    let host = authority.host().trim_end_matches('.').to_ascii_lowercase();
    let origin =
        reqwest::Url::parse(&crate::transport::security::origin()).map_err(ServerFnError::new)?;
    if matches!(host.as_str(), "numamatsu.site" | "www.numamatsu.site")
        || Some(host.as_str()) == origin.host_str()
        || matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]")
    {
        return Ok(None);
    }
    numamatsu_portfolio::domains::normalize(&host)
        .map_err(ServerFnError::new)
        .map(Some)
}
#[cfg(feature = "server")]
pub fn resolve() -> Result<Option<Site>, ServerFnError> {
    let Some(host) = request_host()? else {
        return Ok(None);
    };
    let (account, slug) = repo()?
        .domain_slug(&host)
        .map_err(ServerFnError::new)?
        .ok_or_else(|| {
            ServerFnError::new("Este domínio ainda não está conectado a um portfólio.")
        })?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    numamatsu_core::module_registry::public_access(&db, &account, "portfolio")
        .map_err(ServerFnError::new)?;
    Ok(Some(Site { host, slug }))
}
#[server]
pub async fn current_site() -> Result<Option<Site>, ServerFnError> {
    resolve()
}
#[cfg(feature = "server")]
fn access(csrf: Option<&str>) -> Result<String, ServerFnError> {
    let (db, s) = if let Some(csrf) = csrf {
        crate::transport::security::write(csrf)?
    } else {
        crate::transport::security::read()?
    };
    let a = numamatsu_core::module_access::application::require(&db, &s, "portfolio")
        .map_err(ServerFnError::new)?;
    if s.role != Some(numamatsu_core::memberships::domain::MemberRole::Owner) {
        return Err(ServerFnError::new(
            "Somente o proprietário pode configurar domínios.",
        ));
    }
    Ok(a)
}
#[server]
pub async fn list() -> Result<(Vec<Domain>, u32, String, String, bool), ServerFnError> {
    let a = access(None)?;
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    let plan = numamatsu_core::subscriptions::get(&db, &a)
        .map_err(ServerFnError::new)?
        .plan;
    let ipv4 = match std::env::var("NUMAMATSU_DOMAIN_IPV4") {
        Ok(ip) => ip,
        Err(_) => dns(&target(), "A")
            .await
            .unwrap_or_default()
            .into_iter()
            .next()
            .unwrap_or_default(),
    };
    let mut entries = repo()?.domains(&a).map_err(ServerFnError::new)?;
    for entry in &mut entries {
        if entry.checked_at < numamatsu_portfolio::domains::repository::now() - 86400 {
            entry.verified_at = 0;
        }
    }
    let ready = std::fs::read(
        std::env::var_os("NUMAMATSU_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "data".into())
            .join("custom-domain-tls.json"),
    );
    let ready = ready
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|v| v["enabled"].as_bool() == Some(true));
    Ok((entries, plan.max_domains, target(), ipv4, ready))
}
#[cfg(feature = "server")]
fn target() -> String {
    std::env::var("NUMAMATSU_DOMAIN_TARGET").unwrap_or_else(|_| "numamatsu.site".into())
}
#[server]
pub async fn add(host: String, csrf: String) -> Result<bool, ServerFnError> {
    let a = access(Some(&csrf))?;
    repo()?.add_domain(&a, &host).map_err(ServerFnError::new)?;
    Ok(true)
}
#[server]
pub async fn remove(host: String, csrf: String) -> Result<bool, ServerFnError> {
    let a = access(Some(&csrf))?;
    repo()?
        .remove_domain(&a, &host)
        .map_err(ServerFnError::new)?;
    Ok(true)
}
#[cfg(feature = "server")]
async fn dns(host: &str, kind: &str) -> Result<Vec<String>, String> {
    let c = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|_| "Não foi possível consultar o DNS.".to_string())?;
    let response = c
        .get("https://cloudflare-dns.com/dns-query")
        .header("accept", "application/dns-json")
        .query(&[("name", host), ("type", kind)])
        .send()
        .await
        .map_err(|_| "A consulta ao DNS está indisponível. Tente novamente.".to_string())?;
    if !response.status().is_success() || response.content_length().is_some_and(|n| n > 65536) {
        return Err("A consulta ao DNS está indisponível.".into());
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Falha na consulta DNS.")?
    {
        if bytes.len() + chunk.len() > 65536 {
            return Err("Resposta DNS inválida.".into());
        }
        bytes.extend_from_slice(&chunk)
    }
    let data: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Resposta DNS inválida.")?;
    if !matches!(data["Status"].as_i64(), Some(0) | Some(3)) {
        return Err("A consulta ao DNS está indisponível.".into());
    }
    let rr = match kind {
        "TXT" => 16,
        "CNAME" => 5,
        "A" => 1,
        _ => 28,
    };
    Ok(data["Answer"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["type"].as_i64() == Some(rr))
        .filter_map(|v| v["data"].as_str().map(str::to_owned))
        .collect())
}
#[cfg(feature = "server")]
fn proof(values: &[String], token: &str) -> bool {
    values.iter().any(|v| v.trim_matches('"') == token)
}
#[cfg(feature = "server")]
async fn verify_dns(host: &str, token: &str) -> Result<bool, String> {
    if !proof(&dns(&format!("_numamatsu.{host}"), "TXT").await?, token) {
        return Ok(false);
    }
    let target = target();
    if dns(host, "CNAME")
        .await?
        .iter()
        .any(|v| v.trim_end_matches('.').eq_ignore_ascii_case(&target))
    {
        return Ok(true);
    }
    for kind in ["A", "AAAA"] {
        let expected = dns(&target, kind).await?;
        if !expected.is_empty()
            && dns(host, kind)
                .await?
                .iter()
                .any(|ip| expected.contains(ip))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
#[server]
pub async fn verify(host: String, csrf: String) -> Result<bool, ServerFnError> {
    let a = access(Some(&csrf))?;
    let entry = repo()?
        .domains(&a)
        .map_err(ServerFnError::new)?
        .into_iter()
        .find(|d| d.host == host)
        .ok_or_else(|| ServerFnError::new("Domínio não encontrado."))?;
    if numamatsu_portfolio::domains::repository::now() - entry.checked_at < 30 {
        return Err(ServerFnError::new(
            "Aguarde alguns segundos antes de verificar novamente.",
        ));
    }
    let valid = verify_dns(&entry.host, &entry.token)
        .await
        .map_err(ServerFnError::new)?;
    repo()?
        .verify_domain(&a, &entry.host, &entry.token, valid)
        .map_err(ServerFnError::new)?;
    if !valid {
        return Err(ServerFnError::new("Registros DNS ainda não encontrados. Confira os valores e aguarde a atualização no provedor."));
    }
    Ok(true)
}
#[cfg(feature = "server")]
#[get("/api/v1/domains/allow-tls")]
pub async fn allow_tls() -> Result<dioxus::server::axum::response::Response, ServerFnError> {
    let c = crate::transport::security::context()?;
    let uri = c.parts_mut().uri.to_string();
    let parsed =
        reqwest::Url::parse(&format!("http://localhost{uri}")).map_err(ServerFnError::new)?;
    let host = parsed
        .query_pairs()
        .find(|(k, _)| k == "domain")
        .and_then(|(_, v)| numamatsu_portfolio::domains::normalize(&v).ok());
    let allowed = if let Some(host) = host {
        if let Some((a, _)) = repo()?.domain_slug(&host).map_err(ServerFnError::new)? {
            let db = numamatsu_core::runtime::database::Database::configured()
                .map_err(ServerFnError::new)?;
            numamatsu_core::module_registry::public_access(&db, &a, "portfolio").is_ok()
        } else {
            false
        }
    } else {
        false
    };
    Ok(dioxus::server::axum::response::Response::builder()
        .status(if allowed { 200 } else { 403 })
        .body(dioxus::server::axum::body::Body::from(if allowed {
            "allowed"
        } else {
            "denied"
        }))
        .unwrap())
}
#[cfg(feature = "server")]
pub fn start_worker() {
    std::thread::spawn(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("domain runtime");
        runtime.block_on(async {
            loop {
                if let Ok(r) = repo() {
                    if let Ok(entries) = r.domain_checks() {
                        for (a, host, token) in entries {
                            if let Ok(valid) = verify_dns(&host, &token).await {
                                let _ = r.verify_domain(&a, &host, &token, valid);
                            }
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            }
        });
    });
}

#[component]
pub fn DomainManager() -> Element {
    let mut data = use_server_future(list)?;
    let mut host = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    rsx! {
     section{class:"card mt-6",h2{"Domínio próprio"}
      match &*data.read(){
       Some(Ok((entries,limit,target,ipv4,ready)))=>rsx!{
        div{class:"mt-3",span{class:"badge",if *ready{"HTTPS automático pronto"}else{"HTTPS em preparação"}}}
     if !*ready{p{class:"mt-3 text-sm text-slate-600","Você pode configurar o DNS. A abertura segura do domínio ficará disponível quando a preparação terminar."}}
     p{class:"mt-2 text-sm text-slate-600","Domínios no plano: {entries.len()} de {limit}"}
        if *limit==0{p{class:"mt-3 text-sm text-slate-600","Escolha um plano com domínio próprio para conectar seu endereço."}}
        form{class:"mt-5 flex flex-col gap-3 sm:flex-row sm:items-end",onsubmit:move|e|{
         e.prevent_default();async move{busy.set(true);success.set(false);let result=async{let csrf=crate::identity::api::csrf().await?;add(host(),csrf).await}.await;match result{Ok(_)=>{host.set(String::new());success.set(true);message.set("Domínio cadastrado. Configure os registros DNS abaixo.".into());data.restart();},Err(e)=>message.set(e.to_string())}busy.set(false);}
        },
         label{class:"grid min-w-0 flex-1 gap-2",span{"Domínio"}input{placeholder:"www.suaempresa.com.br",value:host(),required:true,maxlength:253,disabled:busy()||entries.len()>=*limit as usize,oninput:move|e|host.set(e.value())}}
         button{class:"button primary",disabled:busy()||entries.len()>=*limit as usize,"Conectar domínio"}
        }
        div{class:"mt-6 grid gap-5",for entry in entries{
         article{key:"{entry.host}",class:"rounded-2xl border border-slate-200 p-4 sm:p-5",
          div{class:"flex flex-wrap items-center justify-between gap-3",h3{class:"min-w-0 break-all font-semibold","{entry.host}"}span{class:"badge",if entry.verified_at>0&&entry.checked_at>0{"Verificado"}else{"Aguardando DNS"}}}
          p{class:"my-4 text-sm text-slate-600","No painel onde comprou o domínio, adicione os registros abaixo. Depois clique em Verificar conexão."}
          dl{class:"grid min-w-0 gap-4 text-sm",
           div{dt{class:"font-semibold","TXT · Comprovação de propriedade"}dd{class:"mt-1 break-all text-slate-600","Nome: _numamatsu.{entry.host}"}dd{class:"mt-1 break-all font-mono text-xs","{entry.token}"}}
           div{dt{class:"font-semibold","CNAME · Apontamento"}dd{class:"mt-1 break-all text-slate-600","Nome: {entry.host}"}dd{class:"mt-1 break-all font-mono text-xs","{target}"}}
           if !ipv4.is_empty(){div{dt{class:"font-semibold","Para domínio sem www: use A em vez de CNAME"}dd{class:"mt-1 break-all font-mono text-xs","{ipv4}"}}}
          }
          div{class:"mt-5 flex flex-wrap gap-3",
           button{class:"button secondary",disabled:busy(),onclick:{let name=entry.host.clone();move|_|{let name=name.clone();async move{busy.set(true);success.set(false);let result=async{let csrf=crate::identity::api::csrf().await?;verify(name,csrf).await}.await;match result{Ok(_)=>{success.set(true);message.set("Domínio verificado. O HTTPS será preparado no primeiro acesso.".into());},Err(e)=>message.set(e.to_string())}data.restart();busy.set(false);}}},"Verificar conexão"}
           if entry.verified_at>0&&*ready{a{class:"button secondary",href:format!("https://{}",entry.host),target:"_blank",rel:"noopener noreferrer","Abrir site"}}
           button{class:"button danger",disabled:busy(),onclick:{let name=entry.host.clone();move|_|{let name=name.clone();async move{busy.set(true);success.set(false);let result=async{let csrf=crate::identity::api::csrf().await?;remove(name,csrf).await}.await;match result{Ok(_)=>{success.set(true);message.set("Domínio removido.".into());data.restart();},Err(e)=>message.set(e.to_string())}busy.set(false);}}},"Remover domínio"}
          }
         }
        }}
       },
       Some(Err(e))=>rsx!{numamatsu_ui::Notice{message:e.to_string()}},
       None=>rsx!{p{"Carregando domínios…"}}
      }
      numamatsu_ui::Notice{message:message(),success:success()}
     }
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    #[test]
    fn ownership_proof_requires_exact_token() {
        assert!(proof(&["\"numamatsu-secret\"".into()], "numamatsu-secret"));
        for v in [
            "numamatsu-secret-extra",
            "prefix-numamatsu-secret",
            "\"numamatsu-\" \"secret\"",
            "",
        ] {
            assert!(!proof(&[v.into()], "numamatsu-secret"));
        }
    }
    #[test]
    fn platform_hosts_do_not_depend_on_the_configured_origin() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for host in ["numamatsu.site", "www.numamatsu.site"] {
            let request = http::Request::builder()
                .uri("/")
                .header("host", host)
                .body(())
                .unwrap();
            let ctx = dioxus::fullstack::FullstackContext::new(request.into_parts().0);
            runtime.block_on(ctx.scope(async {
                assert_eq!(request_host().unwrap(), None);
            }));
        }
    }
    #[test]
    fn forwarded_host_cannot_override_request_host() {
        let request = http::Request::builder()
            .uri("/")
            .header("host", "localhost:8080")
            .header("x-forwarded-host", "attacker.com")
            .body(())
            .unwrap();
        let ctx = dioxus::fullstack::FullstackContext::new(request.into_parts().0);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(ctx.scope(async {
            assert_eq!(request_host().unwrap(), None);
        }));
    }
}
