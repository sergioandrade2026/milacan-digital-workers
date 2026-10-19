use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::memberships::domain::{Member, MemberRole};
#[component]
pub fn Team() -> Element {
    let mut data = use_server_future(super::api::members)?;
    let mut email = use_signal(String::new);
    let mut role = use_signal(|| MemberRole::Viewer);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "EQUIPE" }
            h1 { "As pessoas do seu negócio." }
        }
        form {
            class: "card inline-form",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::add_member(email(), role(), csrf).await
                    }
                        .await;
                    match r {
                        Ok(()) => {
                            email.set(String::new());
                            message.set("Integrante adicionado.".into());
                            data.restart();
                        }
                        Err(e) => message.set(e.to_string()),
                    }
                    busy.set(false);
                }
            },
            label {
                "E-mail do integrante"
                input {
                    required: true,
                    r#type: "email",
                    value: email(),
                    oninput: move |e| email.set(e.value()),
                }
            }
            label {
                "Papel"
                select {
                    value: role().key(),
                    onchange: move |e| role.set(parse(&e.value())),
                    option { value: "viewer", "Leitor" }
                    option { value: "editor", "Editor" }
                    option { value: "manager", "Gestor" }
                }
            }
            button { class: "button primary", disabled: busy(), "Adicionar integrante" }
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
        match &*data.read() {
            Some(Ok(members)) => rsx! {
                div { class: "stack",
                    for member in members {
                        MemberCard { member: member.clone(), onchange: move |_| data.restart() }
                    }
                }
            },
            Some(Err(e)) => rsx! {
                numamatsu_ui::Notice { message: e.to_string() }
            },
            None => rsx! {
                p { "Carregando equipe…" }
            },
        }
    }
}
fn parse(value: &str) -> MemberRole {
    match value {
        "manager" => MemberRole::Manager,
        "editor" => MemberRole::Editor,
        _ => MemberRole::Viewer,
    }
}
#[component]
fn MemberCard(member: Member, onchange: EventHandler<()>) -> Element {
    let mut role = use_signal(|| member.role);
    let mut permissions = use_signal(|| member.permissions.clone());
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut confirm = use_signal(|| false);
    let owner = member.role == MemberRole::Owner;
    rsx! {
        article { class: "card",
            div { class: "row-heading",
                div {
                    h2 { "{member.name}" }
                    p { class: "muted", "{member.email}" }
                }
                span { class: "badge", "{member.role.label()}" }
            }
            if !owner {
                label {
                    "Papel"
                    select {
                        value: role().key(),
                        onchange: move |e| {
                            let r = parse(&e.value());
                            role.set(r);
                            permissions.set(Permission::ALL.into_iter().filter(|p| r.permits(*p)).collect());
                        },
                        option { value: "viewer", "Leitor" }
                        option { value: "editor", "Editor" }
                        option { value: "manager", "Gestor" }
                    }
                }
                fieldset {
                    legend { "Permissões nesta conta" }
                    div { class: "permission-grid",
                        for p in Permission::ALL {
                            label { class: "checkbox-label",
                                input {
                                    r#type: "checkbox",
                                    checked: permissions().contains(&p),
                                    onchange: move |e| {
                                        let mut items = permissions.write();
                                        items.retain(|x| x != &p);
                                        if e.checked() {
                                            items.push(p);
                                        }
                                    },
                                }
                                "{p.label()}"
                            }
                        }
                    }
                }
                div { class: "actions",
                    button {
                        class: "button primary",
                        disabled: busy(),
                        onclick: {
                            let id = member.user_id.clone();
                            move |_| {
                                let id = id.clone();
                                async move {
                                    busy.set(true);
                                    let r = async {
                                        let csrf = crate::identity::api::csrf().await?;
                                        super::api::update_member(id, role(), permissions(), csrf).await
                                    }
                                        .await;
                                    match r {
                                        Ok(()) => {
                                            message.set("Permissões atualizadas.".into());
                                            onchange.call(());
                                        }
                                        Err(e) => message.set(e.to_string()),
                                    }
                                    busy.set(false);
                                }
                            }
                        },
                        "Salvar permissões"
                    }
                    button {
                        class: "button danger",
                        disabled: busy(),
                        onclick: move |_| confirm.set(true),
                        "Remover integrante"
                    }
                }
                if confirm() {
                    div { class: "notice",
                        p { "Remover este integrante da conta?" }
                        div { class: "actions",
                            button {
                                class: "button danger",
                                disabled: busy(),
                                onclick: {
                                    let id = member.user_id.clone();
                                    move |_| {
                                        let id = id.clone();
                                        async move {
                                            busy.set(true);
                                            let r = async {
                                                let csrf = crate::identity::api::csrf().await?;
                                                super::api::remove_member(id, csrf).await
                                            }
                                                .await;
                                            match r {
                                                Ok(()) => onchange.call(()),
                                                Err(e) => message.set(e.to_string()),
                                            }
                                            busy.set(false);
                                        }
                                    }
                                },
                                "Confirmar remoção"
                            }
                            button {
                                class: "button secondary",
                                onclick: move |_| confirm.set(false),
                                "Cancelar"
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
        }
    }
}
