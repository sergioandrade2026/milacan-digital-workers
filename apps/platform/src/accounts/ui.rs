use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::{accounts::domain::Profile as AccountProfile, identity::domain::Session};
#[component]
pub fn Profile() -> Element {
    let data = use_server_future(super::api::profile)?;
    let loaded = data.suspend()?;
    match loaded() {
        Ok(p) => rsx! {
            PlanStatus {}
            UserIdentifier {}
            ProfileForm { initial: p.clone() }
            Credentials {}
        },
        Err(e) => rsx! {
            numamatsu_ui::Notice { message: e.to_string() }
        },
    }
}
#[component]
fn ProfileForm(initial: AccountProfile) -> Element {
    let s: Session = use_context();
    let writable = s.permissions.contains(&Permission::ProfileWrite);
    let mut p = use_signal(|| initial);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let kind = s
        .accounts
        .iter()
        .find(|a| Some(&a.id) == s.account_id.as_ref())
        .map(|a| a.kind);
    let org = kind == Some(numamatsu_core::accounts::domain::AccountKind::Organization);
    rsx! {
        div { class: "page-heading",
            p { class: "eyebrow", "MEU PERFIL" }
            h1 { "Meu perfil" }
        }
        form {
            class: "card",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    busy.set(true);
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::save_profile(p(), csrf).await
                    }
                        .await;
                    match r {
                        Ok(()) => {
                            success.set(true);
                            message.set("Perfil salvo.".into());
                        }
                        Err(e) => {
                            success.set(false);
                            message.set(e.to_string());
                        }
                    }
                    busy.set(false);
                }
            },
            fieldset { disabled: !writable || busy(),
                legend { "Identificação" }
                div { class: "form-grid",
                    label {
                        if org {
                            "Razão social"
                        } else {
                            "Nome completo"
                        }
                        input {
                            required: true,
                            maxlength: 200,
                            value: p().name,
                            oninput: move |e| p.write().name = if org { e.value() } else { crate::application::forms::name(e.value()) },
                        }
                    }
                    if org {
                        label {
                            "Nome fantasia"
                            input {
                                maxlength: 200,
                                value: p().trade_name,
                                oninput: move |e| p.write().trade_name = e.value(),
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
                            required: true,
                            inputmode: "numeric",
                            pattern: if org { crate::application::forms::CNPJ_PATTERN } else { crate::application::forms::CPF_PATTERN },
                            maxlength: 24,
                            value: p().document,
                            oninput: move |e| p.write().document = crate::application::forms::digits(e.value()),
                        }
                    }
                    label {
                        "Telefone"
                        input {
                            r#type: "tel",
                            required: true,
                            inputmode: "tel",
                            pattern: crate::application::forms::PHONE_PATTERN,
                            maxlength: 40,
                            value: p().phone,
                            oninput: move |e| p.write().phone = crate::application::forms::digits(e.value()),
                        }
                    }
                    label {
                        "Responsável"
                        input {
                            required: true,
                            readonly: !org,
                            maxlength: 120,
                            value: if org { p().responsible } else { p().name },
                            oninput: move |e| p.write().responsible = crate::application::forms::name(e.value()),
                        }
                    }
                }
            }
            fieldset { disabled: !writable || busy(),
                legend { "Endereço" }
                div { class: "form-grid",
                    for (key, label, value) in [
                        ("country", "País", p().country),
                        ("postal_code", "CEP", p().postal_code),
                        ("street", "Rua", p().street),
                        ("number", "Número", p().number),
                        ("complement", "Complemento", p().complement),
                        ("district", "Bairro", p().district),
                        ("city", "Cidade", p().city),
                        ("region", "Estado", p().region),
                    ]
                    {
                        label {
                            "{label}"
                            if key == "complement" { " (opcional)" }
                            input {
                                required: key != "complement",
                                inputmode: if matches!(key, "postal_code" | "number") { "numeric" } else { "text" },
                                maxlength: 200,
                                value: "{value}",
                                oninput: move |e| {
                                    let mut p = p.write();
                                    let value = if matches!(key, "postal_code" | "number") {
                                        crate::application::forms::digits(e.value())
                                    } else if matches!(key, "country" | "city" | "region") {
                                        crate::application::forms::name(e.value())
                                    } else { e.value() };
                                    match key {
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
            }
            numamatsu_ui::Notice { message: message(), success: success() }
            if writable {
                button { class: "button primary", disabled: busy(),
                    if busy() {
                        "Salvando…"
                    } else {
                        "Salvar perfil"
                    }
                }
            }
        }
    }
}
#[component]
fn PlanStatus() -> Element {
    let data = use_server_future(crate::plans::api::subscription)?;
    rsx! {
        if let Some(Ok(sub)) = &*data.read() {
            div { class: format!("card profile-plan tier-{}", sub.plan.key),
                div {
                    p { class: "eyebrow", "SEU PLANO" }
                    h2 { "{sub.plan.name}" }
                    p { class: "plan-description", "Até {sub.plan.max_items} produtos e serviços" }
                    p { class: "plan-description", "Limite máximo de integrantes: {sub.plan.max_members}" }
                }
                Link {
                    to: crate::application::Route::Plans {
                    },
                    class: "button secondary",
                    "Ver planos"
                }
            }
        }
    }
}
#[component]
fn Credentials() -> Element {
    let session: Session = use_context();
    let mut name = use_signal(|| session.user.name.clone());
    let mut email = use_signal(|| session.user.email.clone());
    let mut current = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirmation = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    rsx! {
        form {
            class: "card credentials-card",
            onsubmit: move |e| {
                e.prevent_default();
                async move {
                    if password() != confirmation() {
                        error.set("As senhas não correspondem.".into());
                        return;
                    }
                    busy.set(true);
                    let r = async {
                        let csrf = crate::identity::api::csrf().await?;
                        crate::identity::api::update_identity(
                                name(),
                                email(),
                                current(),
                                password(),
                                csrf,
                            )
                            .await
                            .map(|_| ())
                    }
                        .await;
                    current.set(String::new());
                    password.set(String::new());
                    confirmation.set(String::new());
                    match r {
                        Ok(()) => {
                            let _ = document::eval("window.location.reload()").await;
                        }
                        Err(e) => {
                            error.set(e.to_string());
                            busy.set(false);
                        }
                    }
                }
            },
            h2 { "Contato e segurança" }
            label {
                "Identificador do usuário"
                input { value: "{session.user.id}", readonly: true }
            }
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
                        r#type: "email",
                        required: true,
                        maxlength: 254,
                        autocomplete: "email",
                        value: email(),
                        oninput: move |e| email.set(e.value()),
                    }
                }
                label {
                    "Senha atual"
                    input {
                        r#type: "password",
                        required: true,
                        autocomplete: "current-password",
                        maxlength: 1024,
                        value: current(),
                        oninput: move |e| current.set(e.value()),
                    }
                }
                label {
                    "Nova senha (opcional)"
                    input {
                        r#type: "password",
                        minlength: 8,
                        maxlength: 128,
                        pattern: crate::application::forms::PASSWORD_PATTERN,
                        autocomplete: "new-password",
                        value: password(),
                        oninput: move |e| password.set(e.value()),
                    }
                }
                label {
                    "Confirmar nova senha"
                    input {
                        r#type: "password",
                        maxlength: 128,
                        autocomplete: "new-password",
                        value: confirmation(),
                        oninput: move |e| confirmation.set(e.value()),
                    }
                }
            }
            p { class: "muted",
                "Informe sua senha atual para alterar o acesso."
            }
            numamatsu_ui::Notice { message: error() }
            button { class: "button primary", disabled: busy(), "Salvar dados de acesso" }
        }
    }
}

#[component]
fn UserIdentifier() -> Element {
    let session: Session = use_context();
    rsx! {section {class:"card mb-6",h2 {"Seu ID de usuário"}p {class:"text-sm text-slate-500","Compartilhe este ID com o proprietário da empresa para receber um convite. O acesso só é liberado após você aceitar em Notificações."}label {"ID do usuário" input {readonly:true,value:session.user.id.clone(),class:"font-mono text-xs",onclick:move |_|{let _=document::eval("document.activeElement?.select?.()");}}}}}
}
