use super::Route;
use dioxus::prelude::*;

#[component]
pub fn GuestOnly() -> Element {
    if crate::portfolio::domains::site().is_some() {
        return rsx! {Outlet::<Route>{}};
    }
    let current = use_server_future(crate::identity::api::current)?;
    let loaded = current.suspend()?;
    let navigator = use_navigator();
    let destination = match loaded() {
        Ok(Some(session)) => Some(if session.user.must_change_password {
            Route::InitialAdmin {}
        } else if session.user.platform_admin {
            Route::Admin {}
        } else {
            Route::Profile {}
        }),
        Ok(None) => None,
        Err(_) => None,
    };
    use_effect(move || {
        if let Some(route) = destination.clone() {
            navigator.replace(route);
        }
    });
    if loaded().is_err() {
        return rsx! { main { class: "auth-page", p { "Não foi possível verificar seu acesso. Atualize a página." } } };
    }
    if matches!(loaded(), Ok(Some(_))) {
        return rsx! { main { class: "auth-page", p { "Abrindo seu painel…" } } };
    }
    rsx! { Outlet::<Route> {} }
}
