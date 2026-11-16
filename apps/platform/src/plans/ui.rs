use dioxus::prelude::*;
#[component]
pub fn Plans() -> Element {
    rsx! { Link {to: crate::application::Route::Modules {}, "Consultar módulos disponíveis"} }
}
