use crate::application::Route;
use dioxus::prelude::*;
#[component]
pub fn Home() -> Element {
    rsx! {
        header { class: "public-header",
            Link { to: Route::Home {}, class: "brand",
                "numamatsu"
                span { class: "brand-dot", "●" }
            }
            nav { aria_label: "Navegação principal",
                a { href: "#como-funciona", "A plataforma" }
                a { href: "#planos", "Planos" }
                Link { to: Route::Login {}, class: "button secondary", "Entrar" }
            }
        }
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
                div { class: "plan-grid",
                    for (name, detail) in [
                        ("Basic", "Portifolio Profissional"),
                    ]
                    {
                        article { class: "card",
                            h3 { "{name}" }
                            p { "{detail}" }
                            Link {
                                to: Route::Register {},
                                class: "button secondary",
                                "Começar"
                            }
                        }
                    }
                }
            }
        }
        footer { class: "public-footer",
            strong { "numamatsu" }
            p { "Conecte ideias. Organize operações. Construa seu futuro." }
            p { "© 2026 Numamatsu. Todos os direitos reservados." }
        }
    }
}
