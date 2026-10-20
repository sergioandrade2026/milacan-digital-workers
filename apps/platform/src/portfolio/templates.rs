use dioxus::prelude::*;
use numamatsu_portfolio::publication::domain::Settings;
const THEMES: [(&str, &str, &str); 2] = [
    (
        "executive",
        "Executivo",
        "Presença marcante, destaques em cor e cartões bem definidos.",
    ),
    (
        "minimal",
        "Minimalista",
        "Composição leve, tipografia editorial e espaço para seus produtos.",
    ),
];
const PALETTES: [(&str, &str, &str, [&str; 3]); 3] = [
    (
        "graphite",
        "Grafite",
        "Contraste clássico e elegante",
        ["#111827", "#fafafa", "#171717"],
    ),
    (
        "ocean",
        "Oceano",
        "Azul profundo e leveza",
        ["#0e7490", "#f4f9fc", "#14283c"],
    ),
    (
        "champagne",
        "Champagne",
        "Tons acolhedores e sofisticados",
        ["#806039", "#faf7f1", "#30261e"],
    ),
];
fn theme_name(key: &str) -> &'static str {
    THEMES
        .iter()
        .find(|t| t.0 == key)
        .map(|t| t.1)
        .unwrap_or("Executivo")
}
fn palette_name(key: &str) -> &'static str {
    PALETTES
        .iter()
        .find(|p| p.0 == key)
        .map(|p| p.1)
        .unwrap_or("Grafite")
}

#[component]
pub fn TemplateGallery(
    mut custom_selected: Signal<Option<String>>,
    mut settings: Signal<Settings>,
    mut applied: Signal<(String, String)>,
    ready: bool,
) -> Element {
    let mut selected = use_signal(|| None::<String>);
    let mut message = use_signal(String::new);
    rsx! {
        section { class: "card min-w-0", aria_label: "Templates do Portfólio",
            div { class: "mb-5 flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between",
                div { class: "min-w-0",
                    p { class: "mb-2 text-[10px] font-semibold tracking-[0.16em] text-indigo-600 uppercase",
                        "DESIGN DO SEU PORTFÓLIO"
                    }
                    h2 { "Encontre o estilo da sua marca" }
                    p { class: "mt-2 mb-0 max-w-2xl text-sm leading-6 text-slate-500",
                        "Explore os templates, experimente as cores e veja o resultado antes de aplicar."
                    }
                }
                span { class: "badge self-start whitespace-nowrap",
                    if custom_selected().is_some() { "Template da plataforma" } else { "{theme_name(&applied().0)} · {palette_name(&applied().1)}" }
                }
            }
            div { class: "grid min-w-0 grid-cols-1 gap-4 sm:grid-cols-2 sm:gap-5",
                for (key, name, description) in THEMES {
                    button {
                        key: "{key}",
                        r#type: "button",
                        class: if custom_selected().is_none() && applied().0 == key { "group min-w-0 overflow-hidden rounded-2xl border-2 border-indigo-500 bg-white text-left shadow-xs transition-shadow hover:shadow-md focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-indigo-600" } else { "group min-w-0 overflow-hidden rounded-2xl border border-slate-200 bg-white text-left shadow-xs transition-shadow hover:border-indigo-300 hover:shadow-md focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-indigo-600" },
                        aria_label: format!("Personalizar template {name}"),
                        onclick: move |_| {
                            message.set(String::new());
                            selected.set(Some(key.into()));
                        },
                        div {
                            class: "pointer-events-none border-b border-slate-100 bg-slate-50 p-3 sm:p-4",
                            aria_hidden: true,
                            PreviewFrame {
                                id: format!("template-card-{key}"),
                                theme: key.to_owned(),
                                palette: applied().1,
                                viewport: 1024,
                                thumbnail: true,
                            }
                        }
                        div { class: "p-4 sm:p-5",
                            div { class: "mb-2 flex flex-wrap items-center justify-between gap-2",
                                span { class: "text-base font-semibold text-slate-900",
                                    "{name}"
                                }
                                if custom_selected().is_none() && applied().0 == key {
                                    span { class: "rounded-full bg-indigo-50 px-2.5 py-1 text-[11px] font-medium text-indigo-700",
                                        "Em uso"
                                    }
                                }
                            }
                            p { class: "mb-4 text-sm leading-6 text-slate-500", "{description}" }
                            span { class: "inline-flex min-h-11 items-center gap-2 text-sm font-semibold text-indigo-600",
                                "Personalizar"
                                numamatsu_ui::Icon { name: "right", class: "size-4" }
                            }
                        }
                    }
                }
            }
            if !ready {
                p { class: "mt-4 mb-0 rounded-xl bg-slate-50 p-3 text-sm leading-6 text-slate-500",
                    "Você já pode explorar os estilos. Salve o nome e o endereço do seu Portfólio abaixo para aplicar um template."
                }
            }
            numamatsu_ui::Notice { message: message(), success: true }
        }
        if let Some(theme) = selected() {
            TemplateDialog {
                theme,
                palette: applied().1,
                ready,
                onclose: move |_| selected.set(None),
                onapplied: move |(theme, palette): (String, String)| {
                    custom_selected.set(None);
                    settings.write().theme = theme.clone();
                    settings.write().palette = palette.clone();
                    applied.set((theme, palette));
                    selected.set(None);
                    message.set("Template e paleta aplicados ao Portfólio.".into());
                },
            }
        }
    }
}
#[component]
fn TemplateDialog(
    theme: String,
    palette: String,
    ready: bool,
    onclose: EventHandler<()>,
    onapplied: EventHandler<(String, String)>,
) -> Element {
    let mut selected = use_signal(|| palette);
    let mut mobile = use_signal(|| true);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    use_effect(move || {
        spawn(async move {
            let _=document::eval(r#"
                const dialog=document.getElementById('portfolio-template-dialog');
                if(dialog && !dialog.open){
                    const focused=document.activeElement;
                    const previous=document.documentElement.style.overflow;
                    document.documentElement.style.overflow='hidden';dialog.showModal();
                    const observer=new MutationObserver(()=>{if(!dialog.isConnected){
                        document.documentElement.style.overflow=previous;
                        if(focused?.isConnected)focused.focus({preventScroll:true});observer.disconnect();
                    }});
                    observer.observe(document.body,{childList:true,subtree:true});
                }
            "#).await;
        });
    });
    rsx! {
        dialog {
            id: "portfolio-template-dialog",
            class: "m-auto max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-6xl overflow-hidden rounded-2xl border border-slate-200 bg-white p-0 text-slate-900 shadow-2xl backdrop:bg-navy/60 backdrop:backdrop-blur-sm sm:max-h-[calc(100dvh-3rem)] sm:w-[calc(100%-3rem)]",
            aria_labelledby: "template-dialog-title",
            oncancel: move |event| {
                event.prevent_default();
                if !busy() {
                    onclose.call(());
                }
            },
            div { class: "flex max-h-[calc(100dvh-1rem)] min-w-0 flex-col sm:max-h-[calc(100dvh-3rem)]",
                header { class: "flex shrink-0 items-start justify-between gap-4 border-b border-slate-100 px-4 py-4 sm:px-6",
                    div { class: "min-w-0",
                        h2 {
                            id: "template-dialog-title",
                            class: "m-0 text-lg font-semibold tracking-tight sm:text-xl",
                            "Personalizar {theme_name(&theme)}"
                        }
                        p { class: "mt-1 mb-0 text-sm leading-6 text-slate-500",
                            "As cores mudam na prévia. Seu site só muda ao aplicar."
                        }
                    }
                    button {
                        r#type: "button",
                        class: "inline-flex size-11 shrink-0 items-center justify-center rounded-xl border border-slate-200 text-xl text-slate-500 hover:bg-slate-50 focus-visible:outline-2 focus-visible:outline-indigo-600",
                        aria_label: "Fechar pré-visualização",
                        disabled: busy(),
                        onclick: move |_| onclose.call(()),
                        "×"
                    }
                }
                div { class: "grid min-h-0 min-w-0 flex-1 gap-0 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_280px]",
                    div { class: "min-w-0 bg-slate-100/80 p-3 sm:p-5",
                        div { class: "mb-3 flex flex-wrap items-center justify-between gap-2",
                            span { class: "text-xs font-medium text-slate-500",
                                "Pré-visualização do seu site"
                            }
                            div {
                                class: "inline-flex rounded-xl border border-slate-200 bg-white p-1",
                                role: "group",
                                aria_label: "Dispositivo da prévia",
                                for (phone, label) in [(true, "Celular"), (false, "Computador")] {
                                    button {
                                        key: "{label}",
                                        r#type: "button",
                                        class: if mobile() == phone { "inline-flex min-h-11 items-center rounded-lg bg-indigo-50 px-3 text-xs font-semibold text-indigo-700" } else { "inline-flex min-h-11 items-center rounded-lg px-3 text-xs font-medium text-slate-500 hover:bg-slate-50" },
                                        aria_pressed: mobile() == phone,
                                        onclick: move |_| mobile.set(phone),
                                        "{label}"
                                    }
                                }
                            }
                        }
                        div { class: if mobile() { "mx-auto w-full max-w-[390px]" } else { "w-full" },
                            PreviewFrame {
                                id: "template-live-preview",
                                theme: theme.clone(),
                                palette: selected(),
                                viewport: if mobile() { 390 } else { 1024 },
                            }
                        }
                    }
                    aside { class: "min-w-0 border-t border-slate-100 p-4 sm:p-5 lg:border-t-0 lg:border-l",
                        h3 { class: "mb-1 text-sm font-semibold text-slate-900", "Paletas de cores" }
                        p { class: "mb-4 text-xs leading-5 text-slate-500",
                            "Escolha uma combinação para ver o resultado em tempo real."
                        }
                        div {
                            class: "grid grid-cols-3 gap-2 lg:grid-cols-1 lg:gap-3",
                            role: "radiogroup",
                            aria_label: "Paleta do template",
                            for (key, name, description, colors) in PALETTES {
                                label { class: if selected() == key { "m-0 block cursor-pointer rounded-xl border-2 border-indigo-500 bg-indigo-50/50 p-2 focus-within:ring-2 focus-within:ring-indigo-500 sm:p-3" } else { "m-0 block cursor-pointer rounded-xl border border-slate-200 bg-white p-2 focus-within:ring-2 focus-within:ring-indigo-500 hover:border-indigo-300 sm:p-3" },
                                    div { class: "flex min-h-6 items-center justify-between gap-2",
                                        span { class: "text-[11px] font-semibold text-slate-800 sm:text-sm",
                                            "{name}"
                                        }
                                        input {
                                            r#type: "radio",
                                            name: "portfolio-palette",
                                            aria_label: name,
                                            checked: selected() == key,
                                            disabled: busy(),
                                            class: "sr-only",
                                            style: "width:1px;height:1px;min-height:0;padding:0;border:0",
                                            value: key,
                                            onchange: move |_| selected.set(key.into()),
                                        }
                                        span {
                                            class: if selected() == key { "hidden size-4 shrink-0 place-items-center rounded-full border border-indigo-600 lg:grid" } else { "hidden size-4 shrink-0 rounded-full border border-slate-300 lg:block" },
                                            aria_hidden: true,
                                            if selected() == key {
                                                span { class: "size-2 rounded-full bg-indigo-600" }
                                            }
                                        }
                                    }
                                    div {
                                        class: "mt-2 flex gap-1 lg:my-2 lg:gap-1.5",
                                        aria_hidden: true,
                                        for color in colors {
                                            span {
                                                class: "h-5 min-w-0 flex-1 rounded-md border border-black/5 lg:h-6",
                                                style: format!("background:{color}"),
                                            }
                                        }
                                    }
                                    span { class: "hidden text-xs font-normal leading-5 text-slate-500 lg:block",
                                        "{description}"
                                    }
                                }
                            }
                        }
                    }
                }
                footer { class: "shrink-0 border-t border-slate-100 bg-white px-4 py-3 sm:px-6",
                    if !error().is_empty() {
                        p {
                            class: "mb-3 text-sm text-rose-700",
                            role: "alert",
                            "{error()}"
                        }
                    }
                    if !ready {
                        p { class: "mb-3 text-sm text-slate-500",
                            "Salve o nome e o endereço do Portfólio para aplicar este visual."
                        }
                    }
                    div { class: "grid grid-cols-2 gap-2 sm:flex sm:items-center sm:justify-between",
                        button {
                            r#type: "button",
                            class: "button secondary w-full sm:w-auto",
                            disabled: busy(),
                            onclick: move |_| onclose.call(()),
                            "Cancelar"
                        }
                        button {
                            r#type: "button",
                            class: "button primary w-full sm:w-auto",
                            disabled: busy() || !ready,
                            onclick: move |_| {
                                let theme = theme.clone();
                                async move {
                                    busy.set(true);
                                    error.set(String::new());
                                    let palette = selected();
                                    let result = async {
                                        let csrf = crate::identity::api::csrf().await?;
                                        super::api::apply_appearance(theme.clone(), palette.clone(), csrf).await
                                    }
                                        .await;
                                    match result {
                                        Ok(()) => onapplied.call((theme, palette)),
                                        Err(e) => error.set(e.to_string()),
                                    }
                                    busy.set(false);
                                }
                            },
                            if busy() {
                                "Aplicando…"
                            } else {
                                "Aplicar template"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A real responsive document, scaled to its preview surface. Palette changes only update CSS.
#[component]
pub(crate) fn PreviewFrame(
    id: String,
    theme: String,
    palette: String,
    viewport: u32,
    #[props(default = false)] thumbnail: bool,
    #[props(default)] source: Option<String>,
    #[props(default)] label: Option<String>,
) -> Element {
    let initial_palette = use_signal(|| palette.clone());
    let mut loaded = use_signal(|| false);
    let fit_id = id.clone();
    let update_id = id.clone();
    let load_id = id.clone();
    let load_palette = palette.clone();
    use_effect(use_reactive((&palette, &viewport), move |(palette, _)| {
        sync_preview(update_id.clone(), palette);
    }));
    rsx! {
        div {
            id: id.clone(),
            class: if thumbnail { "relative aspect-[4/3] min-w-0 overflow-hidden rounded-lg border border-slate-200 bg-white" } else { "relative h-[min(34dvh,360px)] min-h-44 min-w-0 overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm sm:h-[min(58dvh,540px)]" },
            onmounted: move |_| {
                let id = fit_id.clone();
                spawn(async move {
                    let mut js = document::eval(
                        r#"
                                                const host=document.getElementById(await dioxus.recv());
                                                if(host){
                                                    const fit=()=>{const frame=host.querySelector('iframe');if(!frame||!host.clientWidth)return;const scale=host.clientWidth/Number(frame.dataset.viewport);host.style.setProperty('--preview-scale',String(scale));host.style.setProperty('--preview-height',(host.clientHeight/scale)+'px');};
                                                    const resize=new ResizeObserver(fit);resize.observe(host);host.addEventListener('portfolio-preview-update',fit);fit();
                                                    const cleanup=new MutationObserver(()=>{if(!host.isConnected){resize.disconnect();cleanup.disconnect();host.removeEventListener('portfolio-preview-update',fit);}});cleanup.observe(document.body,{childList:true,subtree:true});
                                                }dioxus.send(null);
                                            "#,
                    );
                    let _ = js.send(id);
                    let _: Result<(), _> = js.recv().await;
                });
            },
            iframe {
                title: label.unwrap_or_else(||format!("Prévia do template {}", theme_name(&theme))),
                src: source.unwrap_or_else(||format!("/portfolio-preview/{theme}/{}", initial_palette())),
                class: if thumbnail { "pointer-events-none absolute top-0 left-0 origin-top-left border-0" } else { "absolute top-0 left-0 origin-top-left border-0" },
                style: format!(
                    "width:{viewport}px;height:var(--preview-height,900px);transform:scale(var(--preview-scale,.25))",
                ),
                "data-viewport": viewport,
                tabindex: if thumbnail { -1 } else { 0 },
                "loading": if thumbnail { "lazy" } else { "eager" },
                onload: move |_| {
                    loaded.set(true);
                    sync_preview(load_id.clone(), load_palette.clone());
                },
            }
            if !loaded() {
                div { class: "pointer-events-none absolute inset-0 grid place-items-center bg-slate-50 text-xs text-slate-400",
                    "Carregando prévia…"
                }
            }
        }
    }
}
fn sync_preview(id: String, palette: String) {
    spawn(async move {
        let mut js = document::eval(
            r#"
            const [id,palette]=await dioxus.recv();
            if(['graphite','ocean','champagne'].includes(palette)){
                const host=document.getElementById(id);const frame=host?.querySelector('iframe');
                const site=frame?.contentDocument?.querySelector('.portfolio-site');
                if(site){site.classList.remove('palette-graphite','palette-ocean','palette-champagne');site.classList.add('palette-'+palette);}
                host?.dispatchEvent(new Event('portfolio-preview-update'));
            }dioxus.send(null);
        "#,
        );
        let _ = js.send((id, palette));
        let _: Result<(), _> = js.recv().await;
    });
}
