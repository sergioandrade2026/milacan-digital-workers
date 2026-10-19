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

#[component]
pub fn Icon(name: String, #[props(default = "size-5 shrink-0".into())] class: String) -> Element {
    let path = match name.as_str() {
        "dashboard" => "M3 3h7v10H3z M14 3h7v6h-7z M3 17h7v4H3z M14 13h7v8h-7z",
        "users" => "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M16 3a4 4 0 0 1 0 8 M22 21v-2a4 4 0 0 0-3-3.87 M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0",
        "plans" => "M3 5h18v14H3z M3 10h18 M7 15h3",
        "modules" => "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
        "profile" => "M20 21v-2a7 7 0 0 0-14 0v2 M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0",
        "logout" => "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4 M16 17l5-5-5-5 M21 12H9",
        "settings" => "M20 7h-9 M7 7H4 M20 17h-3 M13 17H4 M11 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0 M17 17a2 2 0 1 1-4 0 2 2 0 0 1 4 0",
        "search" => "M21 21l-4.34-4.34 M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0",
        "shield" => "M12 22s8-4 8-11V5l-8-3-8 3v6c0 7 8 11 8 11 M9 12l2 2 4-4",
        "left" => "M15 18l-6-6 6-6",
        "right" => "M9 18l6-6-6-6",
        _ => "M12 3l9 5v8l-9 5-9-5V8z M3 8l9 5 9-5 M12 13v8",
    };
    rsx! {
        svg {
            class,
            width: 24,
            height: 24,
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: 1.75,
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: path }
        }
    }
}
