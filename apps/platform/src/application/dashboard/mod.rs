use dioxus::prelude::*;
#[component]
pub fn Dashboard() -> Element {
    rsx! {
        crate::accounts::ui::Profile {}
    }
}
