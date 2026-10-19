use crate::application::Route;
use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::identity::domain::Session;
#[derive(Clone, Copy)]
pub struct ModuleNavigation {
    pub refresh: Signal<u64>,
}
#[component]
pub fn Shell() -> Element {
    let data = use_server_future(crate::identity::api::current)?;
    let nav = use_navigator();
    use_effect(move || {
        if matches!(&*data.read(), Some(Ok(None))) {
            nav.replace(Route::Login {});
        }
    });
    let loaded = data.suspend()?;
    match loaded() {
        Ok(Some(session)) => {
            rsx! {
                AuthorizedShell {
                    key: "{session.user.id}-{session.account_id:?}",
                    session: session.clone(),
                }
            }
        }
        Ok(None) => {
            #[cfg(feature = "server")]
            if let Some(c) = dioxus::fullstack::FullstackContext::current() {
                dioxus::fullstack::FullstackContext::commit_http_status(
                    http::StatusCode::SEE_OTHER,
                    None,
                );
                c.add_response_header(
                    http::header::LOCATION,
                    http::HeaderValue::from_static("/entrar"),
                );
            }
            rsx! {
                main { class: "auth-page",
                    Link { to: Route::Login {}, class: "button primary", "Entrar" }
                }
            }
        }
        Err(e) => rsx! {
            numamatsu_ui::Notice { message: e.to_string() }
        },
    }
}
#[component]
fn AuthorizedShell(session: Session) -> Element {
    use_context_provider(|| session.clone());
    let refresh = use_signal(|| 0u64);
    use_context_provider(|| ModuleNavigation { refresh });
    let modules = use_server_future(move || {
        let _ = refresh();
        crate::modules::api::list()
    })?;
    let route: Route = use_route();
    let nav = use_navigator();
    let admin = session.user.platform_admin;
    let must_change_password = session.user.must_change_password;
    let admin_route = matches!(
        route,
        Route::Admin {}
            | Route::AdminUsers {}
            | Route::AdminAccounts {}
            | Route::AdminPlans {}
            | Route::AdminTypes {}
            | Route::AdminModules {}
    );
    use_effect(move || {
        if must_change_password {
            nav.replace(Route::InitialAdmin {});
        } else if admin && !admin_route {
            nav.replace(Route::Admin {});
        }
        if !admin && admin_route {
            nav.replace(Route::Profile {});
        }
    });
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    if must_change_password {
        return rsx! { Link { to: Route::InitialAdmin {}, "Defina sua senha para continuar" } };
    }
    if admin != admin_route {
        return rsx! {
            p { "Abrindo seu espaço…" }
        };
    }
    rsx! {
            div { class: if admin { "workspace admin-workspace" } else { "workspace client-workspace" },
                aside { class: "sidebar",
                    Link { to: Route::Home {}, class: "brand",
                        "numamatsu"
                        span { class: "brand-dot", "●" }
                    }
                    p { class: "sidebar-label",
                        if admin {
                            "GESTÃO DA PLATAFORMA"
                        } else {
                            "MEU ESPAÇO"
                        }
                    }
                    nav { aria_label: "Navegação principal",
                        if admin {
                            Link {
                                to: Route::AdminAccounts {},
                                class: if matches!(
        route,
        Route::AdminAccounts {}
        | Route::AdminUsers {}
        | Route::AdminTypes {}
        | Route::Admin {}
    ) { "active" } else { "" },
                                "Clientes"
                            }
                            Link {
                                to: Route::AdminPlans {},
                                class: if matches!(route, Route::AdminPlans {}) { "active" } else { "" },
                                "Planos"
                            }
                            Link {
                                to: Route::AdminModules {},
                                class: if matches!(route, Route::AdminModules {}) { "active" } else { "" },
                                "Módulos"
                            }
                        } else {
                            Link {
                                to: Route::Profile {},
                                class: if matches!(route, Route::Profile {} | Route::Dashboard {}) { "active" } else { "" },
                                "Meu perfil"
                            }
                            Link {
                                to: Route::Plans {},
                                class: if matches!(route, Route::Plans {}) { "active" } else { "" },
                                "Planos"
                            }
                            Link {
                                to: Route::Modules {},
                                class: if matches!(route, Route::Modules {}) { "active" } else { "" },
                                "Módulos"
                            }
                            if let Some(Ok(items)) = &*modules.read() {
                                for m in items
                                    .iter()
                                    .filter(|m| {
                                        m.usable()
                                            && session
                                                .permissions
                                                .contains(
                                                    &if m.manifest.key == "portfolio" {
                                                        Permission::PortfolioUse
                                                    } else {
                                                        Permission::WmsUse
                                                    },
                                                )
                                    })
                                {
                                    if m.manifest.key == "portfolio" {
                                        Link {
                                            to: Route::Portfolio {},
                                            class: if matches!(route, Route::Portfolio {} | Route::PortfolioSettings {}) { "active module-navigation" } else { "module-navigation" },
                                            "Portfólio"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "sidebar-bottom",
                        small { "Numamatsu" }
                        button {
                            class: "button secondary",
                            disabled: busy(),
                            onclick: move |_| async move {
                                busy.set(true);
                                let result = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    crate::identity::api::logout(csrf).await.map(|_| ())
                                }
                                    .await;
                                match result {
                                    Ok(()) => {
                                        let _ = document::eval("window.location.replace('/entrar')").await;
                                    }
                                    Err(e) => {
                                        error.set(e.to_string());
                                        busy.set(false);
                                    }
                                }
                            },
                            if busy() {
                                "Saindo…"
                            } else {
                                "Sair"
                            }
                        }
                    }
                }
                div { class: "workspace-body",
                    header { class: "workspace-header",
                        div {
                            strong {
                                if admin {
                                    "Numamatsu"
                                } else {
                                    "{session.user.name}"
                                }
                            }
                            small {
                                if admin {
                                    "Central de administração"
                                } else {
                                    "Seu negócio conectado"
                                }
                            }
                        }
                    }
                    main { class: "workspace-main",
                        numamatsu_ui::Notice { message: error() }
                        Outlet::<Route> {}
                    }
                }
            }
        }
}
