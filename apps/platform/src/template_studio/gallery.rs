use dioxus::prelude::*;
use numamatsu_portfolio::templates::domain::DesignInfo;

/// All previews are inert snapshots, requested only near the viewport.
#[component]
pub fn Preview(template: String, page: String, revision: String) -> Element {
    let unique = use_hook(|| format!("preview-{:?}", dioxus::core::current_scope_id()));
    let node_id = unique.clone();
    let mut visible = use_signal(|| false);
    use_effect(move || {
        let unique = node_id.clone();
        spawn(async move {
            let script = format!(
                r#"const el=document.getElementById('{unique}'); if(!el)return;
const observer=new IntersectionObserver(es=>{{for(const e of es)dioxus.send(e.isIntersecting)}},{{rootMargin:'160px'}});observer.observe(el);
const resize=new ResizeObserver(()=>{{const f=el.querySelector('iframe');if(f)f.style.transform='scale('+el.clientWidth/1024+')'}});resize.observe(el);
const cleanup=new MutationObserver(()=>{{if(!el.isConnected){{observer.disconnect();resize.disconnect();cleanup.disconnect()}}}});cleanup.observe(document.body,{{childList:true,subtree:true}});"#
            );
            let mut eval = document::eval(&script);
            while let Ok(value) = eval.recv::<bool>().await {
                visible.set(value);
            }
        });
    });
    let snapshot = use_resource(use_reactive(
        (&template, &page, &revision),
        move |(template, page, _)| async move {
            if !visible() {
                return None;
            }
            Some(super::api::preview_snapshot(template, page).await)
        },
    ));
    rsx! {
        div {
            id: unique,
            class: "relative aspect-[4/3] w-full overflow-hidden rounded-xl bg-slate-100",
            aria_label: "Pré-visualização da página",
            if visible() {
                match &*snapshot.read() {
                    Some(Some(Ok(html))) => rsx! {
                        iframe {
                            title: "Prévia do template",
                            "sandbox": "allow-scripts",
                            referrerpolicy: "no-referrer",
                            srcdoc: html.clone(),
                            tabindex: "-1",
                            class: "pointer-events-none absolute top-0 left-0 border-0 origin-top-left",
                            style: "width:1024px;height:768px;transform:scale(0.3)",
                            onload: {
                                let unique = unique.clone();
                                move |_| {
                                    let _ = document::eval(
                                        &format!(
                                            "const e=document.getElementById('{unique}');if(e){{const f=e.querySelector('iframe');if(f)f.style.transform='scale('+e.clientWidth/1024+')'}}",
                                        ),
                                    );
                                }
                            },
                        }
                    },
                    Some(Some(Err(_))) => rsx! {
                        p { class: "p-6 text-center text-sm text-slate-500",
                            "Prévia indisponível. Abra o modelo para conferir."
                        }
                    },
                    _ => rsx! {
                        div { class: "absolute inset-0 flex items-center justify-center text-sm text-slate-400",
                            "Preparando prévia…"
                        }
                    },
                }
            } else {
                div { class: "absolute inset-0 flex items-center justify-center text-sm text-slate-400",
                    "Pré-visualização"
                }
            }
        }
    }
}
#[component]
pub fn PagesPreview(info: DesignInfo, #[props(default)] revision: u32) -> Element {
    let mut page = use_signal(String::new);
    let chosen = info
        .pages
        .iter()
        .find(|p| p.slug == page())
        .or_else(|| info.pages.first());
    let slug = chosen.map(|p| p.slug.clone()).unwrap_or_default();
    rsx! {
        div { class: "min-w-0 border-b border-slate-100 bg-slate-50 p-3 sm:p-4",
            div { class: "mb-3 flex items-center gap-3",
                div { class: "flex gap-1.5", aria_hidden: true,
                    span { class: "size-2 rounded-full bg-rose-300" }
                    span { class: "size-2 rounded-full bg-amber-300" }
                    span { class: "size-2 rounded-full bg-emerald-300" }
                }
                label { class: "min-w-0 flex-1",
                    span { class: "sr-only", "Página para pré-visualizar" }
                    select {
                        class: "!min-h-9 !py-1 !text-xs",
                        value: slug.clone(),
                        aria_label: format!("Páginas de {}", info.design.name),
                        onchange: move |e| page.set(e.value()),
                        for p in &info.pages {
                            option { key: "{p.id}", value: p.slug.clone(), "{p.name}" }
                        }
                    }
                }
            }
            if info.pages.is_empty() {
                div { class: "flex aspect-[4/3] items-center justify-center rounded-xl border border-dashed border-slate-300 text-sm text-slate-400",
                    "Adicione a primeira página"
                }
            } else {
                Preview {
                    template: info.design.id.clone(),
                    page: slug.clone(),
                    revision: format!("{:?}/{:?}/{revision}", info.design, info.pages),
                }
            }
        }
    }
}
#[component]
pub fn EditorWindow(title: String, onclose: EventHandler<()>, children: Element) -> Element {
    let id = use_hook(|| format!("template-editor-{:?}", dioxus::core::current_scope_id()));
    rsx! {
        dialog {
            id:id.clone(),
            onmounted:move |_| { let _=document::eval(&format!("const d=document.getElementById('{id}');if(d&&!d.open)d.showModal()")); },
            aria_label: title.clone(),
            class: "template-editor m-auto w-[calc(100%_-_1rem)] max-w-6xl rounded-3xl border border-slate-200 bg-slate-50 p-0 text-slate-900 shadow-2xl backdrop:bg-slate-950/65",
            oncancel: move |_| onclose.call(()),
            div { class: "flex max-h-[92dvh] min-h-0 flex-col",
                header { class: "flex shrink-0 items-center justify-between gap-4 border-b border-slate-200 bg-white px-5 py-4 sm:px-7",
                    div { class: "min-w-0",
                        p { class: "mb-1 text-[10px] font-semibold tracking-widest text-indigo-600 uppercase",
                            "ESTÚDIO DE TEMPLATES"
                        }
                        h2 { class: "!m-0 truncate !text-lg sm:!text-xl", "{title}" }
                    }
                    button {
                        r#type: "button",
                        class: "button secondary min-h-11",
                        onclick: move |_| onclose.call(()),
                        "Fechar"
                    }
                }
                div { class: "min-h-0 overflow-y-auto overscroll-contain p-4 sm:p-7",
                    {children}
                }
            }
        }
    }
}
