// Dioxus 0.7 Routable emits an unreachable exhaustive fallback on recent Rust.
#![allow(unreachable_code)]
mod dashboard;
pub(crate) mod forms;
mod guest;
pub(crate) mod marketing;
pub(crate) mod workspace;
use dashboard::Dashboard;
use dioxus::prelude::*;
use guest::GuestOnly;
use marketing::Home as MarketingHome;
use workspace::Shell;

/// A Strict cookie is absent on an external navigation, but becomes available
/// to first-party requests after the document loads. Never freeze the SSR
/// anonymous result into the browser's authenticated navigation state.
pub(crate) struct SessionCheck {
    pub session: Signal<Result<Option<numamatsu_core::identity::domain::Session>, ServerFnError>>,
    pub checked: Signal<bool>,
}

pub(crate) fn use_revalidated_session() -> Result<SessionCheck, RenderError> {
    let data = use_server_future(crate::identity::api::current)?;
    let loaded = data.suspend()?;
    let initial = loaded();
    let mut session = use_signal(move || initial);
    let mut checked = use_signal(|| false);
    use_effect(move || {
        spawn(async move {
            session.set(crate::identity::api::current().await);
            checked.set(true);
        });
    });
    Ok(SessionCheck { session, checked })
}

// Dioxus requires one end_layout attribute per nested layout.
#[allow(clippy::duplicated_attributes)]
#[derive(Clone, Routable, PartialEq, Debug)]
pub enum Route {
    #[layout(PageFrame)]
    #[layout(GuestOnly)]
    #[route("/")]
    Home {},
    #[route("/entrar")]
    Login {},
    #[route("/cadastro")]
    Register {},
    #[end_layout]
    #[route("/admin/primeiro-acesso")]
    InitialAdmin {},
    #[route("/recuperar")]
    Recovery {},
    #[route("/confirmar/:token")]
    Confirm { token: String },
    #[route("/redefinir/:token")]
    Reset { token: String },
    #[route("/p/:slug")]
    PublicPortfolio { slug: String },
    #[route("/p/:slug/sobre")]
    PublicAbout { slug: String },
    #[route("/p/:slug/contato")]
    PublicContact { slug: String },
    #[route("/p/:slug/comprar/:item")]
    Checkout { slug: String, item: String },
    #[route("/p/:slug/produtos/:item")]
    PublicProduct { slug: String, item: String },
    #[route("/p/:slug/servicos/:item")]
    PublicService { slug: String, item: String },
    #[route("/portfolio-preview/:theme/:palette")]
    PortfolioPreview { theme: String, palette: String },
    #[route("/p/:slug/:page")]
    CustomPublicPage { slug: String, page: String },
    #[route("/template-preview/:template/:page")]
    TemplatePreview { template: String, page: String },
    #[layout(Shell)]
    #[route("/app")]
    Dashboard {},
    #[route("/app/perfil")]
    Profile {},
    #[route("/app/planos")]
    Plans {},
    #[route("/app/modulos")]
    Modules {},
    #[route("/app/notificacoes")]
    Notifications {},
    #[route("/app/equipe")]
    Team {},
    #[route("/app/financeiro")]
    Finance {},
    #[route("/app/estoques")]
    Stock {},
    #[route("/app/atendente-comercial")]
    Attendant {},
    #[route("/app/portfolio")]
    Portfolio {},
    #[route("/app/portfolio/configuracoes")]
    PortfolioSettings {},
    #[route("/admin")]
    Admin {},
    #[route("/admin/perfil")]
    AdminProfile {},
    #[route("/admin/usuarios")]
    AdminUsers {},
    #[route("/admin/contas")]
    AdminAccounts {},
    #[route("/admin/planos")]
    AdminPlans {},
    #[route("/admin/tipos")]
    AdminTypes {},
    #[route("/admin/atendente-comercial")]
    AdminAttendant {},
    #[route("/admin/templates")]
    AdminTemplates {},
    #[route("/templates")]
    TemplateStudio {},
    #[route("/admin/financeiro")]
    AdminFinance {},
    #[route("/admin/modulos")]
    AdminModules {},
    #[end_layout]
    #[end_layout]
    #[route("/:..segments")]
    NotFound { segments: Vec<String> },
}
use crate::accounts::ui::{AdminProfile, Profile};
use crate::administration::ui::{Admin, AdminAccounts, AdminPlans, AdminTypes, AdminUsers};
use crate::attendant::admin::AdminAttendant;
use crate::attendant::ui::Attendant;
use crate::finance::admin::AdminFinance;
use crate::finance::ui::{Checkout, Finance};
use crate::identity::ui::{Confirm, InitialAdmin, Login, Recovery, Register, Reset};
use crate::memberships::ui::{Notifications, Team};
use crate::modules::ui::{AdminModules, Modules};
use crate::plans::ui::Plans;
use crate::portfolio::public::{
    PortfolioPreview, PublicAbout, PublicContact, PublicPortfolio, PublicProduct, PublicService,
};
use crate::portfolio::ui::{Portfolio, PortfolioSettings};
use crate::template_studio::{
    renderer::{CustomPublicPage, TemplatePreview},
    ui::AdminTemplates,
};
#[component]
fn TemplateStudio() -> Element {
    rsx! { AdminTemplates {} }
}
use crate::wms::ui::Stock;
#[component]
pub fn App() -> Element {
    #[cfg(feature = "server")]
    if let Some(c) = dioxus::fullstack::FullstackContext::current() {
        let preview = {
            let path = c.parts_mut().uri.path().to_owned();
            path.starts_with("/portfolio-preview/") || path.starts_with("/template-preview/")
        };
        c.add_response_header(
            http::header::X_FRAME_OPTIONS,
            http::HeaderValue::from_static(if preview { "SAMEORIGIN" } else { "DENY" }),
        );
        c.add_response_header(
            http::header::X_CONTENT_TYPE_OPTIONS,
            http::HeaderValue::from_static("nosniff"),
        );
        c.add_response_header(
            http::header::REFERRER_POLICY,
            http::HeaderValue::from_static("no-referrer"),
        );
        c.add_response_header(
            http::header::CONTENT_SECURITY_POLICY,
            http::HeaderValue::from_static(if preview {
                "base-uri 'self'; object-src 'none'; frame-ancestors 'self'; form-action 'self'"
            } else {
                "base-uri 'self'; object-src 'none'; frame-ancestors 'none'; form-action 'self'"
            }),
        );
        c.add_response_header(
            http::header::HeaderName::from_static("permissions-policy"),
            http::HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
        );
        if crate::transport::security::origin().starts_with("https://") {
            c.add_response_header(
                http::header::STRICT_TRANSPORT_SECURITY,
                http::HeaderValue::from_static("max-age=31536000"),
            );
        }
        {
            c.add_response_header(
                http::header::CACHE_CONTROL,
                http::HeaderValue::from_static("no-store"),
            );
        }
    }
    let domain = use_server_future(crate::portfolio::domains::current_site)?;
    let loaded = domain.suspend()?;
    let binding = match loaded() {
        Ok(site) => site,
        Err(_) => {
            #[cfg(feature = "server")]
            dioxus::fullstack::FullstackContext::commit_http_status(
                http::StatusCode::MISDIRECTED_REQUEST,
                None,
            );
            return rsx! { main { class:"auth-page", h1 {"Domínio não conectado"} p {"Verifique as configurações do domínio no painel do Portfólio."} } };
        }
    };
    use_context_provider(|| binding);
    rsx! {
        document::Title { "Milacan · Seu negócio conectado" }
        document::Meta { name: "viewport", content: "width=device-width, initial-scale=1, viewport-fit=cover" }
        document::Link { rel: "stylesheet", href: asset!("/assets/tailwind.css") }
        document::Link { rel: "stylesheet", href: asset!("/assets/core.css") }
        document::Script { src: asset!("/assets/interaction.js") }
        Router::<Route> {}
    }
}
#[component]
fn PageFrame() -> Element {
    let route = use_route::<Route>();
    if crate::portfolio::domains::site().is_some()
        && !matches!(
            route,
            Route::Home {}
                | Route::PublicPortfolio { .. }
                | Route::PublicAbout { .. }
                | Route::PublicContact { .. }
                | Route::PublicProduct { .. }
                | Route::PublicService { .. }
                | Route::Checkout { .. }
                | Route::CustomPublicPage { .. }
                | Route::NotFound { .. }
        )
    {
        #[cfg(feature = "server")]
        dioxus::fullstack::FullstackContext::commit_http_status(http::StatusCode::NOT_FOUND, None);
        return rsx! {
            document::Title { "Página não encontrada" }
            document::Meta { name: "robots", content: "noindex,nofollow" }
            main { class: "auth-page", h1 { "Página não encontrada" } }
        };
    }
    rsx! { Seo {} Outlet::<Route> {} }
}
#[component]
fn Seo() -> Element {
    let route = use_route::<Route>();
    if crate::portfolio::domains::site().is_some() {
        return rsx! {};
    }
    let portfolio = matches!(
        route,
        Route::PublicPortfolio { .. }
            | Route::PublicAbout { .. }
            | Route::PublicContact { .. }
            | Route::PublicProduct { .. }
            | Route::PublicService { .. }
            | Route::CustomPublicPage { .. }
    );
    if portfolio {
        return rsx! {};
    }
    let public = matches!(route, Route::Home {});
    rsx! {
        document::Meta { name: "description", content: "Organize seu negócio com segurança e eficiência. Conheça a Milacan e dê às suas ideias uma base profissional para crescer." }
        document::Meta { name: "robots", content: if public { "index,follow,max-image-preview:large" } else { "noindex,nofollow" } }
        document::Meta { property: "og:site_name", content: "Milacan" }
        document::Meta { property: "og:type", content: "website" }
        document::Meta { property: "og:locale", content: "pt_BR" }
        if matches!(route, Route::Home {}) {
            document::Link { rel: "canonical", href: "https://numamatsu.site/" }
            document::Meta { property: "og:title", content: "Milacan · Seu negócio, em sintonia" }
            document::Meta { property: "og:description", content: "Uma base profissional para suas ideias, com organização, segurança e eficiência." }
        }
    }
}
#[component]
fn NotFound(segments: Vec<String>) -> Element {
    if let Some(site) = crate::portfolio::domains::site() {
        let slug = site.slug;
        return match segments.as_slice() {
            [page] if page == "sobre" => rsx! {PublicAbout{slug}},
            [page] if page == "contato" => rsx! {PublicContact{slug}},
            [page, item] if page == "produtos" => rsx! {PublicProduct{slug,item:item.clone()}},
            [page, item] if page == "servicos" => rsx! {PublicService{slug,item:item.clone()}},
            [page, item] if page == "comprar" => rsx! {Checkout{slug,item:item.clone()}},
            [page] => rsx! {CustomPublicPage{slug,page:page.clone()}},
            _ => rsx! {main{class:"auth-page",h1{"Página não encontrada"}}},
        };
    }

    #[cfg(feature = "server")]
    dioxus::fullstack::FullstackContext::commit_http_status(http::StatusCode::NOT_FOUND, None);
    rsx! {
        main { class: "auth-page",
            h1 { "Página não encontrada" }
            Link { to: Route::Home {}, class: "button primary", "Voltar ao início" }
        }
    }
}

#[component]
fn Home() -> Element {
    if let Some(site) = crate::portfolio::domains::site() {
        rsx! {PublicPortfolio{slug:site.slug}}
    } else {
        rsx! {MarketingHome{}}
    }
}
