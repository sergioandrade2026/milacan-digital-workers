use dioxus::prelude::*;
#[component]
pub fn Notice(message: String, #[props(default = false)] success: bool) -> Element {
    let message = message
        .strip_prefix("error running server function: ")
        .unwrap_or(&message)
        .trim_end_matches(" (details: None)")
        .to_owned();
    if message.is_empty() {
        return rsx! {};
    }
    rsx! {div{class:if success{"notice success"}else{"notice"},role:"status","{message}"}}
}
#[component]
pub fn Empty(title: String, description: String) -> Element {
    rsx! {div{class:"empty",h3{"{title}"}p{"{description}"}}}
}
