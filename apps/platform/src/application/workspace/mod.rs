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
    let super::SessionCheck {
        session: loaded,
        checked,
    } = super::use_revalidated_session()?;
    let nav = use_navigator();
    use_effect(move || {
        if checked() && matches!(loaded(), Ok(None)) {
            nav.replace(Route::Login {});
        }
    });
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
            rsx! {
                main { class: "auth-page",
                    p { "Verificando seu acesso…" }
                    noscript { a { href: "/entrar", "Entrar" } }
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
    let template_editor = session.template_editor && !admin;
    let template_route = matches!(route, Route::TemplateStudio {});
    let must_change_password = session.user.must_change_password;
    let admin_route = matches!(
        route,
        Route::Admin {}
            | Route::AdminProfile {}
            | Route::AdminUsers {}
            | Route::AdminAccounts {}
            | Route::AdminPlans {}
            | Route::AdminTypes {}
            | Route::AdminAttendant {}
            | Route::AdminModules {}
            | Route::AdminFinance {}
            | Route::AdminTemplates {}
    );
    use_effect(move || {
        if must_change_password {
            nav.replace(Route::InitialAdmin {});
        } else if template_editor && !template_route {
            nav.replace(Route::TemplateStudio {});
        } else if !template_editor && template_route {
            nav.replace(if admin {
                Route::Admin {}
            } else {
                Route::Profile {}
            });
        } else if admin && !admin_route {
            nav.replace(Route::Admin {});
        }
        if !admin && !template_editor && admin_route {
            nav.replace(Route::Profile {});
        }
    });
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    if must_change_password {
        return rsx! { Link { to: Route::InitialAdmin {}, "Defina sua senha para continuar" } };
    }
    if (template_editor && !template_route)
        || (!template_editor && (admin != admin_route || template_route))
    {
        return rsx! {
            p { "Abrindo seu espaço…" }
        };
    }
    let mut links = if template_editor {
        vec![(
            Route::TemplateStudio {},
            "Templates",
            "modules",
            template_route,
        )]
    } else if admin {
        vec![
            (
                Route::Admin {},
                "Dashboard",
                "dashboard",
                matches!(route, Route::Admin {}),
            ),
            (
                Route::AdminProfile {},
                "Meu perfil",
                "profile",
                matches!(route, Route::AdminProfile {}),
            ),
            (
                Route::AdminUsers {},
                "Usuários",
                "users",
                matches!(
                    route,
                    Route::AdminAccounts {} | Route::AdminUsers {} | Route::AdminTypes {}
                ),
            ),
            (
                Route::AdminFinance {},
                "Inter PJ · Pix",
                "plans",
                matches!(route, Route::AdminFinance {}),
            ),
            (
                Route::AdminModules {},
                "Módulos",
                "modules",
                matches!(
                    route,
                    Route::AdminModules {} | Route::AdminAttendant {} | Route::AdminTemplates {}
                ),
            ),
        ]
    } else {
        vec![
            (
                Route::Profile {},
                "Meu perfil",
                "profile",
                matches!(route, Route::Profile {} | Route::Dashboard {}),
            ),
            (
                Route::Modules {},
                "Módulos",
                "modules",
                matches!(route, Route::Modules {}),
            ),
        ]
    };
    if !admin && !template_editor {
        links.push((
            Route::Notifications {},
            "Notificações",
            "profile",
            matches!(route, Route::Notifications {}),
        ));
        if session.role == Some(numamatsu_core::memberships::domain::MemberRole::Owner)
            && session.accounts.iter().any(|a| {
                Some(&a.id) == session.account_id.as_ref()
                    && a.kind == numamatsu_core::accounts::domain::AccountKind::Organization
            })
        {
            links.push((
                Route::Team {},
                "Equipe",
                "users",
                matches!(route, Route::Team {}),
            ));
        }
    }
    if !admin && session.permissions.contains(&Permission::PortfolioUse) {
        if let Some(Ok(items)) = &*modules.read() {
            if items
                .iter()
                .any(|m| m.manifest.key == "portfolio" && m.usable())
            {
                links.push((
                    Route::Portfolio {},
                    "Portfólio",
                    "modules",
                    matches!(route, Route::Portfolio {} | Route::PortfolioSettings {}),
                ));
            }
        }
    }
    if !admin && session.permissions.contains(&Permission::ModulesManage) {
        if let Some(Ok(items)) = &*modules.read() {
            if items
                .iter()
                .any(|m| m.manifest.key == "commercial-attendant" && m.usable())
            {
                links.push((
                    Route::Attendant {},
                    "Atendente Comercial",
                    "users",
                    matches!(route, Route::Attendant {}),
                ));
            }
        }
    }
    if !admin && session.permissions.contains(&Permission::WmsUse) {
        if let Some(Ok(items)) = &*modules.read() {
            if items.iter().any(|m| m.manifest.key == "wms" && m.usable()) {
                links.push((
                    Route::Stock {},
                    "Gestão de estoques",
                    "modules",
                    matches!(route, Route::Stock {}),
                ));
            }
        }
    }
    if !admin && session.permissions.contains(&Permission::FinanceUse) {
        if let Some(Ok(items)) = &*modules.read() {
            if items
                .iter()
                .any(|m| m.manifest.key == "finance" && m.usable())
            {
                links.push((
                    Route::Finance {},
                    "Financeiro",
                    "plans",
                    matches!(route, Route::Finance {}),
                ));
            }
        }
    }
    let section = match route {
        Route::Finance {} => "Financeiro",
        Route::Stock {} => "Gestão de estoques",
        Route::Notifications {} => "Notificações",
        Route::Team {} => "Equipe",
        Route::AdminFinance {} => "Financeiro · Inter PJ",
        Route::TemplateStudio {} | Route::AdminTemplates {} => "Portfólio · Templates",
        Route::AdminAttendant {} => "Atendente Comercial · API de contexto",
        Route::Attendant {} => "Atendente Comercial",
        Route::AdminPlans {} | Route::Plans {} => "Módulos",
        Route::AdminModules {} | Route::Modules {} => "Módulos",
        Route::AdminUsers {} => "Usuários",
        Route::AdminTypes {} => "Tipos de usuário",
        Route::Admin {} => "Dashboard",
        Route::AdminAccounts {} => "Clientes",
        Route::Portfolio {} | Route::PortfolioSettings {} => "Portfólio",
        _ => "Meu perfil",
    };
    let initial = session
        .user
        .name
        .chars()
        .next()
        .unwrap_or('U')
        .to_uppercase()
        .to_string();
    rsx! {
        div { class: if admin {
            "workspace admin-workspace min-h-dvh bg-slate-50 text-slate-800 lg:grid lg:grid-cols-[256px_minmax(0,1fr)]"
        } else {
            "workspace client-workspace min-h-dvh bg-slate-50 text-slate-800 lg:grid lg:grid-cols-[256px_minmax(0,1fr)]"
        },
            a { href: "#main-content", class: "sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-lg focus:bg-white focus:p-3 focus:text-indigo-700", "Ir para o conteúdo" }
            aside { class: "flex min-w-0 flex-col bg-navy px-4 py-4 text-slate-300 sm:px-6 lg:sticky lg:top-0 lg:h-dvh lg:px-5 lg:py-7",
                div { class: "flex items-center justify-between gap-3",
                    Link { to: Route::Home {}, class: "inline-flex items-center gap-2.5 text-xl font-bold tracking-tight text-white",
                        span { class: "grid size-9 place-items-center rounded-xl bg-white/10 text-cyan-300 ring-1 ring-white/10",
                            numamatsu_ui::Icon { name: "brand" }
                        }
                        "Milacan"
                        span { class: "-ml-2 text-cyan-400", "·" }
                    }
                    button {
                        class: "inline-flex size-11 shrink-0 items-center justify-center rounded-xl text-slate-400 transition-colors hover:bg-white/10 hover:text-white focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300 disabled:opacity-50",
                        title: "Sair da conta",
                        aria_label: "Sair da conta",
                        disabled: busy(),
                        onclick: move |_| async move {
                            busy.set(true);
                            let result = async {
                                let csrf = crate::identity::api::csrf().await?;
                                crate::identity::api::logout(csrf).await.map(|_| ())
                            }.await;
                            match result {
                                Ok(()) => { let _ = document::eval("window.location.replace('/entrar')").await; }
                                Err(e) => { error.set(e.to_string()); busy.set(false); }
                            }
                        },
                        numamatsu_ui::Icon { name: "logout" }
                    }
                }
                p { class: "mt-10 mb-3 hidden px-3 text-[10px] font-semibold tracking-[0.16em] text-slate-500 uppercase lg:block",
                    if admin { "Gestão da plataforma" } else { "Meu espaço" }
                }
                nav { class: "-mx-1 mt-4 flex gap-1 overflow-x-auto px-1 pb-1 lg:mx-0 lg:mt-0 lg:flex-col lg:gap-1.5 lg:overflow-visible lg:p-0", aria_label: "Navegação principal",
                    for (to, label, icon, selected) in links {
                        Link {
                            key: "{to}",
                            to: to.clone(),
                            class: if selected { "dashboard-nav-link dashboard-nav-active" } else { "dashboard-nav-link" },
                            numamatsu_ui::Icon { name: icon }
                            "{label}"
                            if matches!(to,Route::Notifications {}) {crate::wms::ui::StockBadge {}}
                        }
                    }
                }
                div { class: "mt-auto hidden items-center gap-3 border-t border-white/10 px-2 pt-5 lg:flex",
                    span { class: "grid size-10 shrink-0 place-items-center rounded-full bg-indigo-400/15 text-sm font-semibold text-indigo-200", "{initial}" }
                    div { class: "min-w-0",
                        p { class: "m-0 truncate text-sm font-medium text-slate-200", "{session.user.name}" }
                        p { class: "m-0 text-xs leading-5 text-slate-500",
                            if admin { "Administrador" } else if template_editor { "Editor de templates" } else { "Conta do cliente" }
                        }
                    }
                }
            }
            div { class: "min-w-0",
                header { class: "flex min-h-16 items-center justify-between gap-4 border-b border-slate-200/80 bg-white px-4 py-3 sm:px-6 lg:min-h-20 lg:px-8",
                    div { class: "flex min-w-0 items-center gap-2 text-sm",
                        span { class: "text-slate-400", if admin { "Administração" } else { "Meu espaço" } }
                        numamatsu_ui::Icon { name: "right", class: "size-3.5 text-slate-300" }
                        span { class: "truncate font-medium text-slate-700", "{section}" }
                    }
                    span { class: "inline-flex shrink-0 items-center gap-1.5 rounded-full bg-indigo-50 px-2.5 py-1 text-[11px] font-medium text-indigo-700 ring-1 ring-inset ring-indigo-100",
                        numamatsu_ui::Icon { name: if admin { "shield" } else { "profile" }, class: "size-3.5" }
                        if admin { "Admin" } else if template_editor { "Templates" } else { "Cliente" }
                    }
                }
                if !admin && !template_editor {
                    div {class:"border-b border-slate-200 bg-white px-4 py-3 sm:px-6 lg:px-8",
                        label {class:"!mb-0 max-w-md", "Conta em uso",
                            select {value:session.account_id.clone().unwrap_or_default(),disabled:busy(),onchange:move |e|{let id=e.value();async move {busy.set(true);let result=async {let csrf=crate::identity::api::csrf().await?;crate::identity::api::switch_account(id,csrf).await}.await;match result {Ok(())=>{let _=document::eval("window.location.replace('/app/perfil')").await;},Err(e)=>{error.set(e.to_string());busy.set(false);}}}},
                                for account in &session.accounts {option {key:"{account.id}",value:account.id.clone(),"{account.name} · {account.kind.label()}"}}
                            }
                        }
                    }
                }
                main { id: "main-content", class: "dashboard-content mx-auto w-full min-w-0 max-w-7xl px-4 py-6 sm:px-6 sm:py-8 lg:px-8 lg:py-10",
                    numamatsu_ui::Notice { message: error() }
                    Outlet::<Route> {}
                }
            }
        }
    }
}
