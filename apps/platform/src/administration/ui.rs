use crate::application::Route;
use dioxus::prelude::*;
use numamatsu_core::{
    accounts::domain::AccountType,
    administration::domain::AccountOverview,
    identity::domain::User,
    plans::domain::{Plan, PlanDraft},
};
#[component]
pub fn Admin() -> Element {
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "ADMINISTRAÇÃO" }
            h1 { "Visão geral" }
            p {
                "Acompanhe seus clientes, organize os planos e controle os módulos da plataforma."
            }
        }
        div { class: "feature-grid",
            for (title, text, to) in [
                (
                    "Clientes",
                    "Cadastros, contatos, acesso e planos das contas.",
                    Route::AdminAccounts {},
                ),
                (
                    "Planos",
                    "Limites e módulos disponíveis em cada plano.",
                    Route::AdminPlans {},
                ),
                ("Módulos", "Disponibilidade global das aplicações.", Route::AdminModules {}),
            ]
            {
                Link { to, class: "card navigation-card",
                    h2 { "{title}" }
                    p { "{text}" }
                    span { "Abrir →" }
                }
            }
        }
    }
}
#[component]
fn ClientTabs(active: &'static str) -> Element {
    rsx! {
        nav { class: "dashboard-tabs", aria_label: "Gestão de clientes",
            for (key, label, to) in [
                ("clients", "Clientes", Route::AdminAccounts {}),
                ("users", "Usuários", Route::AdminUsers {}),
                ("types", "Tipos de conta", Route::AdminTypes {}),
            ] {
                Link { to, class: if active == key { "dashboard-tab dashboard-tab-active" } else { "dashboard-tab" }, "{label}" }
            }
        }
    }
}

#[component]
pub fn AdminUsers() -> Element {
    let mut search = use_signal(String::new);
    let mut page = use_signal(|| 0u32);
    let mut data = use_server_future(move || super::api::users(search(), page()))?;
    let count = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(Vec::len);
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "IDENTIDADES E ACESSOS" }
            h1 { "Usuários da plataforma" }
            p { "Gerencie os usuários e mantenha os acessos da sua plataforma em dia." }
        }
        ClientTabs { active: "users" }
        div { class: "mb-5 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
            label { class: "m-0 w-full sm:max-w-md",
                span { class: "sr-only", "Buscar por nome ou e-mail" }
                span { class: "relative block",
                    span { class: "pointer-events-none absolute inset-y-0 left-3.5 flex items-center text-slate-400",
                        numamatsu_ui::Icon { name: "search", class: "size-4.5" }
                    }
                    input {
                        class: "pl-11",
                        r#type: "search",
                        placeholder: "Buscar por nome ou e-mail…",
                        maxlength: 120,
                        value: search(),
                        oninput: move |e| { search.set(e.value()); page.set(0); },
                    }
                }
            }
            if let Some(n) = count {
                span { class: "shrink-0 text-xs text-slate-500", aria_live: "polite",
                    if n == 1 { "1 usuário nesta página" } else { "{n} usuários nesta página" }
                }
            }
        }
        match &*data.read() {
            Some(Ok(users)) => rsx! {
                div { class: "stack",
                    if users.is_empty() {
                        numamatsu_ui::Empty {
                            title: "Nenhum usuário encontrado",
                            description: "Tente buscar por outro nome ou e-mail.",
                        }
                    }
                    for user in users {
                        UserCard { key: "{user.id}", user: user.clone(), onchange: move |_| data.restart() }
                    }
                }
                Pager {
                    page,
                    onnext: move |_| page += 1,
                    onprevious: move |_| { let n = page().saturating_sub(1); page.set(n); },
                    has_next: users.len() == 20,
                }
            },
            Some(Err(e)) => rsx! { numamatsu_ui::Notice { message: e.to_string() } },
            None => rsx! { p { class: "py-8 text-center text-sm text-slate-500", role: "status", "Carregando usuários…" } },
        }
    }
}

#[component]
fn Pager(
    page: Signal<u32>,
    onnext: EventHandler<()>,
    onprevious: EventHandler<()>,
    has_next: bool,
) -> Element {
    rsx! {
        nav { class: "mt-6 flex items-center justify-between gap-2 border-t border-slate-200/80 pt-5 sm:justify-end sm:gap-4", aria_label: "Paginação",
            span { class: "order-2 text-xs font-medium text-slate-500 sm:order-first", "Página {page()+1}" }
            button {
                class: "button secondary gap-1.5 px-3",
                disabled: page() == 0,
                onclick: move |_| onprevious.call(()),
                numamatsu_ui::Icon { name: "left", class: "size-4" }
                "Anterior"
            }
            button {
                class: "button secondary order-3 gap-1.5 px-3",
                disabled: !has_next,
                onclick: move |_| onnext.call(()),
                "Próxima"
                numamatsu_ui::Icon { name: "right", class: "size-4" }
            }
        }
    }
}
#[component]
fn UserCard(user: User, onchange: EventHandler<()>) -> Element {
    let mut active = use_signal(|| user.active);
    let mut verified = use_signal(|| user.verified);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let initials = user
        .name
        .split_whitespace()
        .take(2)
        .filter_map(|part| part.chars().next())
        .collect::<String>()
        .to_uppercase();
    rsx! {
        article { class: "card",
            div { class: "flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between",
                div { class: "flex min-w-0 items-center gap-3.5",
                    span { class: "grid size-11 shrink-0 place-items-center rounded-full bg-indigo-50 text-sm font-semibold text-indigo-600 ring-1 ring-inset ring-indigo-100", "{initials}" }
                    div { class: "min-w-0",
                        h2 { class: "m-0 text-base font-semibold leading-6 text-slate-800", "{user.name}" }
                        p { class: "m-0 break-all text-sm leading-6 text-slate-500", "{user.email}" }
                    }
                }
                span { class: "badge self-start gap-1.5",
                    numamatsu_ui::Icon { name: if user.platform_admin { "shield" } else { "profile" }, class: "size-3.5" }
                    if user.platform_admin { "Administrador" } else { "Cliente" }
                }
            }
            div { class: "mt-5 flex flex-col gap-4 border-t border-slate-100 pt-4 sm:flex-row sm:items-center sm:justify-between",
                div { class: "flex flex-wrap items-center gap-x-5 gap-y-1",
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: active(),
                        onchange: move |e| active.set(e.checked()),
                    }
                    "Ativo"
                }
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: verified(),
                        onchange: move |e| verified.set(e.checked()),
                    }
                    "E-mail confirmado"
                }
                }
                button {
                    class: "button primary w-full sm:w-auto",
                    disabled: busy(),
                    onclick: move |_| {
                        let id = user.id.clone();
                        async move {
                            busy.set(true);
                            let r = async {
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::user_state(id, active(), verified(), csrf).await
                            }
                                .await;
                            match r {
                                Ok(()) => {
                                    message.set("Usuário atualizado.".into());
                                    onchange.call(());
                                }
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    if busy() { "Salvando…" } else { "Salvar alterações" }
                }
            }
            numamatsu_ui::Notice {
                message: message(),
                success: matches!(
                    message().as_str(),
                    "Plano atualizado." | "Disponibilidade atualizada." | "Integrante adicionado."
                    | "Permissões atualizadas." | "Usuário atualizado." | "Plano atribuído."
                    | "Disponibilidade salva." | "Tipo atualizado."
                ),
            }
        }
    }
}
#[component]
pub fn AdminAccounts() -> Element {
    let mut page = use_signal(|| 0u32);
    let mut data = use_server_future(move || super::api::accounts(page()))?;
    let plans = use_server_future(crate::plans::api::plans)?;
    let available = plans
        .read()
        .as_ref()
        .and_then(|p| p.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "CONTAS" }
            h1 { "Clientes" }
            p { "Acompanhe as contas, os planos e os dados dos seus clientes." }
        }
        ClientTabs { active: "clients" }
        match &*data.read() {
            Some(Ok(accounts)) => rsx! {
                div { class: "stack",
                    for account in accounts {
                        AccountCard {
                            account: account.clone(),
                            plans: available.clone(),
                            onchange: move |_| data.restart(),
                        }
                    }
                }
                Pager {
                    page,
                    onnext: move |_| page += 1,
                    onprevious: move |_| {
                        let n = page().saturating_sub(1);
                        page.set(n);
                    },
                    has_next: accounts.len() == 20,
                }
            },
            Some(Err(e)) => rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            },
            None => rsx! {
                p { "Carregando contas…" }
            },
        }
    }
}
#[component]
fn AccountCard(account: AccountOverview, plans: Vec<Plan>, onchange: EventHandler<()>) -> Element {
    let mut selected = use_signal(|| {
        account
            .subscription
            .as_ref()
            .map(|s| s.plan.key.clone())
            .unwrap_or_default()
    });
    let mut active = use_signal(|| account.account.active);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    let id = account.account.id.clone();
    let mut editing = use_signal(|| false);
    rsx! {
        article { class: "card",
            div { class: "row-heading",
                div {
                    h2 { "{account.account.name}" }
                    p { class: "muted", "{account.owner_email}" }
                }
                span { class: "badge", "{account.account.kind.label()}" }
                button {
                    class: "button secondary",
                    onclick: move |_| editing.set(true),
                    "Editar dados do cliente"
                }
            }
            if editing() {
                ClientForm {
                    initial: account.clone(),
                    onclose: move |_| editing.set(false),
                    onsaved: move |_| {
                        editing.set(false);
                        onchange.call(());
                    },
                }
            }
            div { class: "inline-form",
                label {
                    "Plano"
                    select {
                        value: selected(),
                        onchange: move |e| selected.set(e.value()),
                        for p in plans.iter().filter(|p| p.enabled) {
                            option { value: "{p.key}", "{p.name}" }
                        }
                    }
                }
                button {
                    class: "button primary",
                    disabled: busy(),
                    onclick: {
                        let id = id.clone();
                        move |_| {
                            let id = id.clone();
                            async move {
                                busy.set(true);
                                let r = async {
                                    let csrf = crate::identity::api::csrf().await?;
                                    super::api::assign_plan(id, selected(), csrf).await
                                }
                                    .await;
                                match r {
                                    Ok(()) => {
                                        message.set("Plano atribuído.".into());
                                        onchange.call(());
                                    }
                                    Err(e) => message.set(e.to_string()),
                                }
                                busy.set(false);
                            }
                        }
                    },
                    "Atribuir plano"
                }
                label { class: "checkbox-label",
                    input {
                        r#type: "checkbox",
                        checked: active(),
                        onchange: move |e| active.set(e.checked()),
                    }
                    "Conta ativa"
                }
                button {
                    class: "button secondary",
                    disabled: busy(),
                    onclick: move |_| {
                        let id = id.clone();
                        async move {
                            busy.set(true);
                            let r = async {
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::account_state(id, active(), csrf).await
                            }
                                .await;
                            match r {
                                Ok(()) => {
                                    message.set("Disponibilidade salva.".into());
                                    onchange.call(());
                                }
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    "Salvar disponibilidade"
                }
            }
            numamatsu_ui::Notice {
                message: message(),
                success: matches!(
                    message().as_str(),
                    "Plano atualizado." | "Disponibilidade atualizada." | "Integrante adicionado."
                    | "Permissões atualizadas." | "Usuário atualizado." | "Plano atribuído."
                    | "Disponibilidade salva." | "Tipo atualizado."
                ),
            }
        }
    }
}
#[component]
pub fn AdminPlans() -> Element {
    let mut data = use_server_future(crate::plans::api::plans)?;
    let mut selected = use_signal(|| None::<PlanDraft>);
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "PLANOS" }
            h1 { "Planos da plataforma" }
            p { "Defina limites, módulos e disponibilidade para cada plano." }
            button {
                class: "button primary mt-4",
                onclick: move |_| selected.set(Some(PlanDraft::default())),
                "Criar plano"
            }
        }
        match &*data.read() {
            Some(Ok(plans)) => rsx! {
                div { class: "plan-grid",
                    for p in plans {
                        article { class: "card",
                            h2 { "{p.name}" }
                            p { "{p.max_members} integrantes" }
                            p { "{p.max_items} itens · {p.max_domains} domínios" }
                            p {
                                if p.enabled {
                                    "Disponível para novas assinaturas"
                                } else {
                                    "Desativado para novas assinaturas"
                                }
                            }
                            button {
                                class: "button secondary",
                                onclick: {
                                    let draft = PlanDraft {
                                        key: p.key.clone(),
                                        name: p.name.clone(),
                                        enabled: p.enabled,
                                        max_members: p.max_members,
                                        max_items: p.max_items,
                                        max_domains: p.max_domains,
                                        modules: p.modules.clone(),
                                    };
                                    move |_| selected.set(Some(draft.clone()))
                                },
                                "Editar plano"
                            }
                        }
                    }
                }
            },
            Some(Err(e)) => rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            },
            None => rsx! {
                p { "Carregando planos…" }
            },
        }
        if let Some(draft) = selected() {
            PlanForm {
                key: "{draft.key}",
                initial: draft,
                onclose: move |_| selected.set(None),
                onsaved: move |_| {
                    selected.set(None);
                    data.restart();
                },
            }
        }
    }
}
#[component]
fn PlanForm(initial: PlanDraft, onclose: EventHandler<()>, onsaved: EventHandler<()>) -> Element {
    let existing = !initial.key.is_empty();
    let modules = use_server_future(crate::modules::api::list)?;
    let mut p = use_signal(|| initial);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    rsx! {
        div { class: "modal-backdrop",
            div {
                class: "modal",
                role: "dialog",
                aria_modal: true,
                aria_label: "Editar plano",
                div { class: "row-heading",
                    h2 {
                        if existing {
                            "Nova versão do plano"
                        } else {
                            "Criar plano"
                        }
                    }
                    button {
                        class: "button secondary",
                        onclick: move |_| onclose.call(()),
                        "Fechar"
                    }
                }
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        async move {
                            busy.set(true);
                            let r = async {
                                let csrf = crate::identity::api::csrf().await?;
                                let mut draft = p();
                                if let Some(Ok(ms)) = &*modules.read() {
                                    draft
                                        .modules
                                        .retain(|key| {
                                            ms
                                                .iter()
                                                .any(|m| m.manifest.key == *key && m.globally_enabled)
                                        });
                                }
                                crate::plans::api::save_plan(draft, csrf).await
                            }
                                .await;
                            match r {
                                Ok(()) => onsaved.call(()),
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    div { class: "form-grid",
                        label {
                            "Identificador"
                            input {
                                required: true,
                                disabled: existing,
                                pattern: "[a-z0-9-]+",
                                maxlength: 30,
                                value: p().key,
                                oninput: move |e| p.write().key = e.value(),
                            }
                        }
                        label {
                            "Nome"
                            input {
                                required: true,
                                maxlength: 60,
                                value: p().name,
                                oninput: move |e| p.write().name = e.value(),
                            }
                        }
                        label {
                            "Integrantes"
                            input {
                                r#type: "number",
                                min: 1,
                                max: 10000,
                                required: true,
                                value: p().max_members,
                                oninput: move |e| {
                                    if let Ok(n) = e.value().parse() {
                                        p.write().max_members = n;
                                    }
                                },
                            }
                        }
                        label {
                            "Itens"
                            input {
                                r#type: "number",
                                min: 1,
                                max: 1000000,
                                required: true,
                                value: p().max_items,
                                oninput: move |e| {
                                    if let Ok(n) = e.value().parse() {
                                        p.write().max_items = n;
                                    }
                                },
                            }
                        }
                        label {
                            "Domínios"
                            input {
                                r#type: "number",
                                min: 0,
                                max: 1000,
                                required: true,
                                value: p().max_domains,
                                oninput: move |e| {
                                    if let Ok(n) = e.value().parse() {
                                        p.write().max_domains = n;
                                    }
                                },
                            }
                        }
                    }
                    label { class: "checkbox-label",
                        input {
                            r#type: "checkbox",
                            checked: p().enabled,
                            onchange: move |e| p.write().enabled = e.checked(),
                        }
                        "Disponível para novas assinaturas"
                    }
                    fieldset {
                        legend { "Módulos previstos" }
                        if let Some(Ok(items)) = &*modules.read() {
                            for m in items.iter().filter(|m| m.globally_enabled) {
                                {
                                    let key = m.manifest.key.clone();
                                    let label = m.manifest.name.clone();
                                    rsx! {
                                        label { class: "checkbox-label",
                                            input {
                                                r#type: "checkbox",
                                                checked: p().modules.contains(&key.to_string()),
                                                onchange: {
                                                    let key = key.clone();
                                                    move |e| {
                                                        let mut p = p.write();
                                                        p.modules.retain(|m| m != &key);
                                                        if e.checked() {
                                                            p.modules.push(key.clone());
                                                        }
                                                    }
                                                },
                                            }
                                            "{label}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                    numamatsu_ui::Notice {
                        message: message(),
                        success: matches!(
                            message().as_str(),
                            "Plano atualizado." | "Disponibilidade atualizada." | "Integrante adicionado."
                            | "Permissões atualizadas." | "Usuário atualizado." | "Plano atribuído."
                            | "Disponibilidade salva." | "Tipo atualizado."
                        ),
                    }
                    button { class: "button primary full", disabled: busy(), "Salvar versão" }
                }
            }
        }
    }
}
#[component]
pub fn AdminTypes() -> Element {
    let mut data = use_server_future(super::api::types)?;
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "TIPOS DE CONTA" }
            h1 { "Individual ou organização" }
        }
        ClientTabs { active: "types" }
        match &*data.read() {
            Some(Ok(types)) => rsx! {
                div { class: "stack",
                    for t in types {
                        TypeCard { account_type: t.clone(), onchange: move |_| data.restart() }
                    }
                }
            },
            Some(Err(e)) => rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            },
            None => rsx! {
                p { "Carregando tipos…" }
            },
        }
    }
}
#[component]
fn TypeCard(account_type: AccountType, onchange: EventHandler<()>) -> Element {
    let mut label = use_signal(|| account_type.label.clone());
    let mut enabled = use_signal(|| account_type.enabled);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(String::new);
    rsx! {
        form {
            class: "card",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_type(account_type.kind, label(), enabled(), csrf).await
                    }
                        .await;
                    match r {
                        Ok(()) => {
                            message.set("Tipo atualizado.".into());
                            onchange.call(());
                        }
                        Err(e) => message.set(e.to_string()),
                    }
                    busy.set(false);
                }
            },
            h2 { "{account_type.kind.label()}" }
            label {
                "Nome apresentado"
                input {
                    required: true,
                    maxlength: 60,
                    value: label(),
                    oninput: move |e| label.set(e.value()),
                }
            }
            label { class: "checkbox-label",
                input {
                    r#type: "checkbox",
                    checked: enabled(),
                    onchange: move |e| enabled.set(e.checked()),
                }
                "Permitir novos cadastros"
            }
            numamatsu_ui::Notice {
                message: message(),
                success: matches!(
                    message().as_str(),
                    "Plano atualizado." | "Disponibilidade atualizada." | "Integrante adicionado."
                    | "Permissões atualizadas." | "Usuário atualizado." | "Plano atribuído."
                    | "Disponibilidade salva." | "Tipo atualizado."
                ),
            }
            button { class: "button primary", disabled: busy(), "Salvar tipo" }
        }
    }
}
#[component]
fn ClientForm(
    initial: AccountOverview,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let id = initial.account.id.clone();
    let load_id = id.clone();
    let data = use_server_future(move || super::api::client(load_id.clone()))?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok((profile, user)) => {
            rsx! {
                ClientEditor {
                    id,
                    kind: initial.account.kind,
                    initial: profile.clone(),
                    user: user.clone(),
                    onclose,
                    onsaved,
                }
            }
        }
        Err(e) => rsx! {
            numamatsu_ui::Notice { message: e.to_string() }
        },
    }
}
#[component]
fn ClientEditor(
    id: String,
    kind: numamatsu_core::accounts::domain::AccountKind,
    initial: numamatsu_core::accounts::domain::Profile,
    user: User,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let mut profile = use_signal(|| initial);
    let mut name = use_signal(|| user.name);
    let mut email = use_signal(|| user.email);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let org = kind == numamatsu_core::accounts::domain::AccountKind::Organization;
    rsx! {
        div { class: "modal-backdrop",
            div {
                class: "modal wide-modal",
                role: "dialog",
                aria_modal: true,
                aria_label: "Editar cliente",
                div { class: "row-heading",
                    h2 { "Dados do cliente" }
                    button {
                        class: "button secondary",
                        disabled: busy(),
                        onclick: move |_| onclose.call(()),
                        "Fechar"
                    }
                }
                form {
                    onsubmit: move |e| {
                        e.prevent_default();
                        let id = id.clone();
                        async move {
                            busy.set(true);
                            let r = async {
                                let csrf = crate::identity::api::csrf().await?;
                                super::api::save_client(id, profile(), name(), email(), csrf).await
                            }
                                .await;
                            match r {
                                Ok(()) => onsaved.call(()),
                                Err(e) => error.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    div { class: "form-grid",
                        label {
                            "Nome completo"
                            input {
                                required: true,
                                maxlength: 120,
                                value: name(),
                                oninput: move |e| name.set(crate::application::forms::name(e.value())),
                            }
                        }
                        label {
                            "E-mail"
                            input {
                                required: true,
                                r#type: "email",
                                maxlength: 254,
                                value: email(),
                                oninput: move |e| email.set(e.value()),
                            }
                        }
                        label {
                            if org {
                                "Razão social"
                            } else {
                                "Nome completo"
                            }
                            input {
                                required: true,
                                maxlength: 200,
                                value: profile().name,
                                oninput: move |e| profile.write().name = e.value(),
                            }
                        }
                        if org {
                            label {
                                "Nome fantasia"
                                input {
                                    maxlength: 200,
                                    value: profile().trade_name,
                                    oninput: move |e| profile.write().trade_name = e.value(),
                                }
                            }
                        }
                        label {
                            if org {
                                "CNPJ"
                            } else {
                                "CPF"
                            }
                            input {
                                maxlength: 24,
                                required: true,
                                inputmode: "numeric",
                                value: profile().document,
                                oninput: move |e| profile.write().document = crate::application::forms::digits(e.value()),
                            }
                        }
                        label {
                            "Telefone"
                            input {
                                r#type: "tel",
                                required: true,
                                inputmode: "tel",
                                maxlength: 40,
                                value: profile().phone,
                                oninput: move |e| profile.write().phone = crate::application::forms::digits(e.value()),
                            }
                        }
                        for (key, label, value) in [
                            ("responsible", "Responsável", profile().responsible),
                            ("country", "País", profile().country),
                            ("postal_code", "CEP", profile().postal_code),
                            ("street", "Rua", profile().street),
                            ("number", "Número", profile().number),
                            ("complement", "Complemento", profile().complement),
                            ("district", "Bairro", profile().district),
                            ("city", "Cidade", profile().city),
                            ("region", "Estado", profile().region),
                        ]
                        {
                            label {
                                "{label}"
                                input {
                                    maxlength: 200,
                                    required: key != "complement",
                                    inputmode: if matches!(key, "postal_code" | "number") { "numeric" } else { "text" },
                                    value: "{value}",
                                    oninput: move |e| {
                                        let mut p = profile.write();
                                        let value = if matches!(key, "postal_code" | "number") { crate::application::forms::digits(e.value()) }
                                        else if matches!(key, "responsible" | "country" | "city" | "region") { crate::application::forms::name(e.value()) }
                                        else { e.value() };
                                        match key {
                                            "responsible" => p.responsible = value,
                                            "country" => p.country = value,
                                            "postal_code" => p.postal_code = value,
                                            "street" => p.street = value,
                                            "number" => p.number = value,
                                            "complement" => p.complement = value,
                                            "district" => p.district = value,
                                            "city" => p.city = value,
                                            _ => p.region = value,
                                        }
                                    },
                                }
                            }
                        }
                    }
                    numamatsu_ui::Notice { message: error() }
                    button { class: "button primary", disabled: busy(), "Salvar cliente" }
                }
            }
        }
    }
}
