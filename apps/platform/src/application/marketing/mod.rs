use crate::application::Route;
use dioxus::prelude::*;
#[component]
pub fn Home() -> Element {
    rsx! {
        PublicHeader {}
        main {
            section { class: "hero",
                div { class: "hero-copy",
                    p { class: "eyebrow", "UMA BASE. NOVAS POSSIBILIDADES." }
                    h1 {
                        "Seu negócio,"
                        br {}
                        span { class: "gradient-text", "em sintonia." }
                    }
                    p { class: "lead",
                        "Mais eficiência para sua rotina, mais tempo para suas ideias. Dê ao seu negócio uma base confiável para crescer com organização e segurança."
                    }
                    div { class: "actions",
                        Link { to: Route::Register {}, class: "button primary",
                            "Criar minha conta →"
                        }
                        a { href: "#como-funciona", class: "button secondary",
                            "Conhecer a plataforma"
                        }
                    }
                    p { class: "muted", "Para profissionais independentes e organizações." }
                }
                div { class: "hero-visual",
                    div { class: "orbit" }
                    div { class: "preview-panel",
                        p { class: "eyebrow", "SEU ESPAÇO DE TRABALHO" }
                        h2 { "Uma base forte para seu negócio." }
                        div { class: "preview-grid",
                            div {
                                span { "◎" }
                                strong { "Organização" }
                                small { "Informações no lugar certo" }
                            }
                            div {
                                span { "◈" }
                                strong { "Alta performance" }
                                small { "Agilidade em cada operação" }
                            }
                            div {
                                span { "◇" }
                                strong { "Segurança com Rust" }
                                small { "Confiança desde a base" }
                            }
                            div {
                                span { "↗" }
                                strong { "Escalabilidade" }
                                small { "Preparada para acompanhar seu crescimento" }
                            }
                        }
                    }
                }
            }
            section { id: "como-funciona", class: "section",
                p { class: "eyebrow", "CONSTRUÍDA PARA EVOLUIR" }
                h2 { "Concentre a gestão. Amplie suas possibilidades." }
                div { class: "feature-grid", lang: "pt-BR",
                    article { class: "card",
                        h3 { "Seu foco nas ideias e no negócio" }
                        p {
                            "Concentre seu tempo nas suas ideias e nas regras que fazem seu negócio funcionar. Conte com a base da Numamatsu e direcione seus recursos aos seus produtos e serviços, sem começar a infraestrutura do zero."
                        }
                    }
                    article { class: "card",
                        h3 { "Seu negócio em um só lugar" }
                        p {
                            "Reúna seus produtos, serviços e informações em uma única plataforma. Encontre o que precisa com facilidade e mantenha sua oferta sempre atualizada."
                        }
                    }
                    article { class: "card",
                        h3 { "Rust na base. Confiança para crescer." }
                        p {
                            "Seu negócio merece uma tecnologia à altura. Construída em Rust, a Numamatsu combina velocidade, confiabilidade e eficiência para valorizar seu tempo e seu investimento."
                        }
                    }
                }
                section { class: "rust-advantage", aria_label: "Os benefícios de uma plataforma construída em Rust",
                    div { class: "rust-heading",
                        span { class: "rust-seal", "RUST" }
                        p { class: "eyebrow", "TECNOLOGIA QUE VALORIZA SEU NEGÓCIO" }
                        h2 { "Uma base sólida. Mais valor em cada operação." }
                        p { class: "rust-intro", "Segurança, agilidade e eficiência começam na escolha da tecnologia. Por isso, a Numamatsu é construída em Rust." }
                    }
                    div { class: "rust-benefits", lang: "pt-BR",
                        article {
                            span { class: "rust-number", "01 / SEGURANÇA" }
                            h3 { "Confiança desde a base" }
                            p { "Uma tecnologia que ajuda a prevenir classes de falhas de segurança, fortalecendo a proteção das informações que sustentam seu negócio." }
                        }
                        article {
                            span { class: "rust-number", "02 / PERFORMANCE" }
                            h3 { "Agilidade para sua rotina" }
                            p { "Alto desempenho e respostas ágeis como princípios de construção, para uma experiência fluida ao organizar e apresentar sua oferta." }
                        }
                        article {
                            span { class: "rust-number", "03 / EFICIÊNCIA" }
                            h3 { "Mais valor, menos desperdício" }
                            p { "O uso eficiente dos recursos de infraestrutura pode reduzir custos de operação e abrir espaço para investir no que faz seu negócio crescer." }
                        }
                    }
                    div { class: "rust-endorsement",
                        div {
                            strong { "Alinhada às recomendações de segurança dos EUA" }
                            p { "Em 2024, a Casa Branca incentivou a adoção de linguagens seguras, como Rust, para fortalecer o software no governo e nas empresas." }
                        }
                        a { href: "https://bidenwhitehouse.archives.gov/wp-content/uploads/2024/02/Final-ONCD-Technical-Report.pdf", target: "_blank", rel: "noopener noreferrer", "Conhecer a recomendação ↗" }
                    }
                }
            }
            section { id: "planos", class: "section plans-section",
                p { class: "eyebrow", "NO SEU RITMO" }
                h2 { "Conheça nossos planos" }
                PublicPlans {}
            }
        }
        PublicFooter {}
    }
}

#[component]
pub fn PublicHeader() -> Element {
    rsx! {header {class:"public-header flex-wrap gap-3 px-4 py-4 sm:px-8",Link {to:Route::Home {},class:"brand","numamatsu" span {class:"brand-dot","●"}}nav {class:"ml-auto flex flex-wrap items-center justify-end gap-x-4 gap-y-2 text-sm",aria_label:"Navegação principal",a {class:"inline-flex min-h-11 items-center",href:"/#como-funciona","A plataforma"}a {class:"inline-flex min-h-11 items-center",href:"/#planos","Planos"}Link {to:Route::Login {},class:"button secondary","Entrar"}}}}
}
#[component]
pub fn PublicFooter() -> Element {
    rsx! {footer {class:"public-footer",p {"© 2026 Numamatsu. Todos os direitos reservados."}}}
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PublicPlan {
    pub key: String,
    pub name: String,
    pub max_members: u32,
    pub max_items: u32,
    pub max_domains: u32,
    pub modules: Vec<String>,
}
#[server]
pub async fn public_plans() -> Result<Vec<PublicPlan>, ServerFnError> {
    let db =
        numamatsu_core::runtime::database::Database::configured().map_err(ServerFnError::new)?;
    Ok(numamatsu_core::plans::application::list(&db)
        .map_err(ServerFnError::new)?
        .into_iter()
        .filter(|p| p.enabled)
        .map(|p| PublicPlan {
            key: p.key,
            name: p.name,
            max_members: p.max_members,
            max_items: p.max_items,
            max_domains: p.max_domains,
            modules: p
                .modules
                .into_iter()
                .map(|key| match key.as_str() {
                    "portfolio" => "Portfólio".into(),
                    "commercial-attendant" => "Atendente Comercial".into(),
                    "wms" => "Gestão de estoques".into(),
                    "finance" => "Financeiro".into(),
                    _ => "Recurso adicional".into(),
                })
                .collect(),
        })
        .collect())
}
#[component]
fn PublicPlans() -> Element {
    let initial = use_server_future(public_plans)?;
    let mut data = use_signal(|| {
        initial
            .read()
            .as_ref()
            .map(|r| r.clone().map_err(|e| e.to_string()))
            .unwrap_or_else(|| Ok(Vec::new()))
    });
    use_effect(move || {
        spawn(async move {
            let mut eval=document::eval("const el=document.getElementById('public-plans');if(!el)return;const tick=()=>{if(document.visibilityState==='visible')dioxus.send(true)};window.addEventListener('focus',tick);document.addEventListener('visibilitychange',tick);const timer=setInterval(tick,30000);const cleanup=new MutationObserver(()=>{if(!el.isConnected){clearInterval(timer);window.removeEventListener('focus',tick);document.removeEventListener('visibilitychange',tick);cleanup.disconnect()}});cleanup.observe(document.body,{childList:true,subtree:true});");
            while eval.recv::<bool>().await.is_ok() {
                if let Ok(plans) = public_plans().await {
                    data.set(Ok(plans));
                }
            }
        });
    });
    rsx! {div {id:"public-plans",class:"flex flex-wrap justify-center gap-6",
        match &*data.read() {
            Ok(plans)=>rsx!{for plan in plans {article {key:"{plan.key}",class:"card flex w-full max-w-sm flex-col gap-4",h3 {"{plan.name}"}p {class:"plan-description !m-0","Até {plan.max_items} produtos e serviços"}p {class:"plan-description !m-0","Limite máximo de integrantes: {plan.max_members}"}p {class:"plan-description !m-0","Domínios próprios: {plan.max_domains}"}ul {class:"plan-description mb-2 space-y-2",for module in &plan.modules {li {"{module}"}}}Link {to:Route::Register {},class:"button primary mt-auto","Começar"}}}},
            Err(_)=>rsx!{p {"Não foi possível carregar os planos agora. Tente novamente em instantes."}},
        }
    }}
}
