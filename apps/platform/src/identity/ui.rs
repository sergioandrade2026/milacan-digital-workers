use crate::application::Route;
use dioxus::prelude::*;
use numamatsu_core::{accounts::domain::AccountKind, identity::domain::Registration};
#[component]
fn Frame(title: String, description: String, children: Element) -> Element {
    rsx! {
        div {class:"flex min-h-dvh flex-col",
        crate::application::marketing::PublicHeader {}
        main { class: "auth-page min-h-0 flex-1 py-10",
            div { class: "auth-card",
                p { class: "eyebrow", "SEU NEGÓCIO CONECTADO" }
                h1 { "{title}" }
                p { class: "muted", "{description}" }
                {children}
            }
        }
        crate::application::marketing::PublicFooter {}
        }
    }
}
#[component]
pub fn Login() -> Element {
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let nav = use_navigator();
    rsx! {
        Frame {
            title: "Bem-vindo de volta",
            description: "Entre no seu espaço de trabalho.",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        busy.set(true);
                        error.set(String::new());
                        let r = async {
                            if let Some(session) = super::api::current().await? {
                                return Ok(Some(session));
                            }
                            let csrf = super::api::csrf().await?;
                            if let Err(error) = super::api::login(email(), password(), csrf).await {
                                // Another tab may have authenticated while this form was open.
                                if let Ok(Some(session)) = super::api::current().await {
                                    return Ok(Some(session));
                                }
                                return Err(error);
                            }
                            super::api::current().await
                        }
                            .await;
                        password.set(String::new());
                        match r {
                            Ok(Some(s)) => {
                                nav.replace(
                                    if s.user.must_change_password {
                                        Route::InitialAdmin {}
                                    } else if s.user.platform_admin {
                                        Route::Admin {}
                                    } else if s.template_editor {
                                        Route::TemplateStudio {}
                                    } else {
                                        Route::Profile {}
                                    },
                                );
                            }
                            Ok(None) => error.set("Não foi possível iniciar sua sessão.".into()),
                            Err(e) => error.set(e.to_string()),
                        }
                        busy.set(false);
                    }
                },
                label {
                    "E-mail ou usuário"
                    input {
                        r#type: "text",
                        autocomplete: "username",
                        required: true,
                        maxlength: 254,
                        value: email(),
                        oninput: move |e| email.set(e.value()),
                    }
                }
                label {
                    "Senha"
                    input {
                        r#type: "password",
                        autocomplete: "current-password",
                        required: true,
                        maxlength: 1024,
                        value: password(),
                        oninput: move |e| password.set(e.value()),
                    }
                }
                numamatsu_ui::Notice { message: error() }
                button {
                    class: "button primary full",
                    r#type: "submit",
                    disabled: busy(),
                    if busy() {
                        "Entrando…"
                    } else {
                        "Entrar"
                    }
                }
            }
            div { class: "auth-links",
                Link { to: Route::Recovery {}, "Esqueci minha senha" }
                Link { to: Route::Register {}, "Criar conta" }
            }
        }
    }
}
#[component]
pub fn Register() -> Element {
    let mut input = use_signal(Registration::default);
    let nav = use_navigator();
    let types = use_server_future(super::api::account_types)?;
    use_effect(move || {
        if let Some(Ok(items)) = &*types.read() {
            if !items.iter().any(|t| t.kind == input().kind) {
                if let Some(t) = items.first() {
                    input.write().kind = t.kind;
                }
            }
        }
    });
    let available = types
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        Frame {
            title: "Crie seu espaço",
            description: "Um espaço para você ou sua organização.",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        busy.set(true);
                        success.set(false);
                        let r = async {
                            let csrf = super::api::csrf().await?;
                            let mut registration = input();
                            if registration.kind == AccountKind::Individual {
                                registration.account_name = registration.name.clone();
                            }
                            super::api::register(registration, csrf).await
                        }
                            .await;
                        input.write().password.clear();
                        match r {
                            Ok(()) => {
                                if let Ok(Some(_)) = super::api::current().await {
                                    nav.replace(Route::Profile {});
                                } else {
                                    success.set(true);
                                    message
                                        .set("Consulte o e-mail para concluir o cadastro.".into());
                                }
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    }
                },
                p { class: "muted", "Todos os campos são obrigatórios, exceto nome fantasia e complemento do endereço." }
                label {
                    if input().kind==AccountKind::Organization {"Nome do responsável"} else {"Nome completo"}
                    input {
                        required: true,
                        autocomplete: "name",
                        maxlength: 120,
                        value: input().name,
                        oninput: move |e| input.write().name = crate::application::forms::name(e.value()),
                    }
                }
                label {
                    "E-mail"
                    input {
                        required: true,
                        r#type: "email",
                        autocomplete: "email",
                        maxlength: 254,
                        value: input().email,
                        oninput: move |e| input.write().email = e.value(),
                    }
                }
                label {
                    "Tipo de conta"
                    select {
                        value: input().kind.key(),
                        onchange: move |e| {
                            let mut registration = input.write();
                            registration.profile.document.clear();
                            registration.profile.trade_name.clear();
                            registration.kind = if e.value() == "organization" {
                                AccountKind::Organization
                            } else {
                                AccountKind::Individual
                            };
                        },
                        for t in &available {
                            option { value: t.kind.key(), "{t.label}" }
                        }
                    }
                }
                if input().kind == AccountKind::Organization {
                    label {
                        "Razão social"
                        input {
                            required: true,
                            maxlength: 200,
                            value: input().account_name,
                            oninput: move |e| input.write().account_name = e.value(),
                        }
                    }
                }
                if input().kind == AccountKind::Organization {
                    label {
                        "Nome fantasia (opcional)"
                        input {
                            maxlength: 200,
                            value: input().profile.trade_name,
                            oninput: move |e| input.write().profile.trade_name = e.value(),
                        }
                    }
                }
                div { class: "form-grid",
                    label {
                        if input().kind == AccountKind::Organization {
                            "CNPJ"
                        } else {
                            "CPF"
                        }
                        input {
                            required: true,
                            maxlength: 24,
                            inputmode: "numeric",
                            pattern: if input().kind == AccountKind::Organization { crate::application::forms::CNPJ_PATTERN } else { crate::application::forms::CPF_PATTERN },
                            value: input().profile.document,
                            oninput: move |e| input.write().profile.document = crate::application::forms::digits(e.value()),
                        }
                    }
                    label {
                        "Telefone"
                        input {
                            required: true,
                            r#type: "tel",
                            inputmode: "tel",
                            pattern: crate::application::forms::PHONE_PATTERN,
                            autocomplete: "tel",
                            maxlength: 15,
                            value: input().profile.phone,
                            oninput: move |e| input.write().profile.phone = crate::application::forms::digits(e.value()),
                        }
                    }
                }
                div { class: "signup-address",
                    h2 { class: "section-heading", "Endereço" }
                    div { class: "form-grid",
                        for (key, label, value) in [
                            ("postal_code", "CEP", input().profile.postal_code),
                            ("street", "Rua", input().profile.street),
                            ("number", "Número", input().profile.number),
                            ("complement", "Complemento (opcional)", input().profile.complement),
                            ("district", "Bairro", input().profile.district),
                            ("city", "Cidade", input().profile.city),
                            ("region", "Estado", input().profile.region),
                            ("country", "País", input().profile.country),
                        ]
                        {
                            label {
                                "{label}"
                                input {
                                    required: key != "complement",
                                    inputmode: if matches!(key, "postal_code" | "number") { "numeric" } else { "text" },
                                    pattern: if key == "postal_code" { crate::application::forms::CEP_PATTERN } else if key == "number" { "[0-9]+" } else { ".*" },
                                    maxlength: match key {
                                        "postal_code" => 20,
                                        "number" => 30,
                                        "country" | "region" => 80,
                                        "complement" | "district" | "city" => 100,
                                        _ => 200,
                                    },
                                    value: "{value}",
                                    oninput: move |e| {
                                        let mut i = input.write();
                                        let p = &mut i.profile;
                                        let value = if matches!(key, "postal_code" | "number") {
                                            crate::application::forms::digits(e.value())
                                        } else if matches!(key, "country" | "city" | "region") {
                                            crate::application::forms::name(e.value())
                                        } else { e.value() };
                                        match key {
                                            "postal_code" => p.postal_code = value,
                                            "street" => p.street = value,
                                            "number" => p.number = value,
                                            "complement" => p.complement = value,
                                            "district" => p.district = value,
                                            "city" => p.city = value,
                                            "region" => p.region = value,
                                            _ => p.country = value,
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
                label {
                    "Senha"
                    input {
                        required: true,
                        r#type: "password",
                        autocomplete: "new-password",
                        minlength: 8,
                        maxlength: 128,
                        pattern: crate::application::forms::PASSWORD_PATTERN,
                        value: input().password,
                        oninput: move |e| input.write().password = e.value(),
                    }
                    small { "{crate::application::forms::PASSWORD_HINT}" }
                }
                numamatsu_ui::Notice { message: message(), success: success() }
                button {
                    class: "button primary full",
                    disabled: busy() || success() || available.is_empty(),
                    if busy() {
                        "Criando…"
                    } else {
                        "Criar conta"
                    }
                }
            }
            Link { to: Route::Login {}, class: "text-link w-full text-center", "Já tenho uma conta" }
        }
    }
}
#[component]
pub fn Recovery() -> Element {
    let mut email = use_signal(String::new);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        Frame {
            title: "Recuperar acesso",
            description: "Informe o e-mail da sua conta.",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        busy.set(true);
                        let r = async {
                            let csrf = super::api::csrf().await?;
                            super::api::recover(email(), csrf).await
                        }
                            .await;
                        match r {
                            Ok(()) => {
                                success.set(true);
                                message
                                    .set(
                                        "Se houver uma conta elegível, a instrução de recuperação será disponibilizada."
                                            .into(),
                                    );
                            }
                            Err(e) => {
                                success.set(false);
                                message.set(e.to_string());
                            }
                        }
                        busy.set(false);
                    }
                },
                label {
                    "E-mail"
                    input {
                        required: true,
                        r#type: "email",
                        autocomplete: "email",
                        value: email(),
                        oninput: move |e| email.set(e.value()),
                    }
                }
                numamatsu_ui::Notice { message: message(), success: success() }
                button { class: "button primary full", disabled: busy(), "Solicitar recuperação" }
            }
            Link { to: Route::Login {}, class: "text-link", "Voltar para entrar" }
        }
    }
}
#[component]
pub fn Confirm(token: String) -> Element {
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        Frame {
            title: "Confirme sua conta",
            description: "Conclua a confirmação para acessar sua dashboard.",
            numamatsu_ui::Notice { message: message(), success: success() }
            if success() {
                Link { to: Route::Login {}, class: "button primary full", "Entrar na plataforma" }
            } else {
                button {
                    class: "button primary full",
                    disabled: busy(),
                    onclick: move |_| {
                        let token = token.clone();
                        async move {
                            busy.set(true);
                            let r = async {
                                let csrf = super::api::csrf().await?;
                                super::api::confirm(token, csrf).await
                            }
                                .await;
                            match r {
                                Ok(()) => {
                                    success.set(true);
                                    message.set("Conta confirmada. Você já pode entrar.".into());
                                }
                                Err(e) => message.set(e.to_string()),
                            }
                            busy.set(false);
                        }
                    },
                    "Confirmar conta"
                }
            }
        }
    }
}
#[component]
pub fn Reset(token: String) -> Element {
    let mut password = use_signal(String::new);
    let mut message = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    rsx! {
        Frame {
            title: "Defina uma nova senha",
            description: "Os acessos anteriores serão encerrados.",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    let token = token.clone();
                    async move {
                        busy.set(true);
                        let r = async {
                            let csrf = super::api::csrf().await?;
                            super::api::reset(token, password(), csrf).await
                        }
                            .await;
                        password.set(String::new());
                        match r {
                            Ok(()) => {
                                success.set(true);
                                message.set("Senha atualizada. Entre novamente.".into());
                            }
                            Err(e) => message.set(e.to_string()),
                        }
                        busy.set(false);
                    }
                },
                label {
                    "Nova senha"
                    input {
                        r#type: "password",
                        required: true,
                        minlength: 8,
                        maxlength: 128,
                        pattern: crate::application::forms::PASSWORD_PATTERN,
                        autocomplete: "new-password",
                        value: password(),
                        oninput: move |e| password.set(e.value()),
                    }
                }
                numamatsu_ui::Notice { message: message(), success: success() }
                button {
                    class: "button primary full",
                    disabled: busy() || success(),
                    "Atualizar senha"
                }
            }
            Link { to: Route::Login {}, class: "text-link", "Voltar para entrar" }
        }
    }
}

#[component]
pub fn InitialAdmin() -> Element {
    let current = use_server_future(super::api::current)?;
    let loaded = current.suspend()?;
    let nav = use_navigator();
    let destination = match loaded() {
        Ok(Some(s)) if s.user.platform_admin && s.user.must_change_password => None,
        Ok(Some(s)) if s.user.platform_admin => Some(Route::Admin {}),
        Ok(Some(_)) => Some(Route::Profile {}),
        _ => Some(Route::Login {}),
    };
    use_effect(move || {
        if let Some(route) = destination.clone() {
            nav.replace(route);
        }
    });
    let mut current_password = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut confirmation = use_signal(String::new);
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    if !matches!(loaded(), Ok(Some(s)) if s.user.platform_admin && s.user.must_change_password) {
        return rsx! { p { "Verificando seu acesso…" } };
    }
    rsx! {
        Frame {
            title: "Defina sua senha de administrador",
            description: "Informe a senha usada para entrar e escolha uma nova senha para liberar o painel. Use de 8 a 128 caracteres, com maiúscula, número e símbolo.",
            form {
                onsubmit: move |e| {
                    e.prevent_default();
                    async move {
                        error.set(String::new());
                        if password() != confirmation() {
                            error.set("As senhas devem ser iguais.".into());
                            return;
                        }
                        busy.set(true);
                        let result = async {
                            let csrf = super::api::csrf().await?;
                            super::api::complete_initial_admin(current_password(), password(), csrf).await
                        }.await;
                        current_password.set(String::new());
                        password.set(String::new());
                        confirmation.set(String::new());
                        match result {
                            Ok(_) => {
                                let _ = document::eval("window.location.replace('/admin')").await;
                            }
                            Err(e) => error.set(e.to_string()),
                        }
                        busy.set(false);
                    }
                },
                label {
                    "Senha atual"
                    input {
                        r#type: "password",
                        autocomplete: "current-password",
                        required: true,
                        maxlength: 1024,
                        value: current_password(),
                        oninput: move |e| current_password.set(e.value()),
                    }
                }
                label {
                    "Nova senha"
                    input {
                        r#type: "password",
                        autocomplete: "new-password",
                        required: true,
                        minlength: 8,
                        maxlength: 128,
                        pattern: crate::application::forms::PASSWORD_PATTERN,
                        value: password(),
                        oninput: move |e| password.set(e.value()),
                    }
                }
                label {
                    "Confirme a nova senha"
                    input {
                        r#type: "password",
                        autocomplete: "new-password",
                        required: true,
                        minlength: 8,
                        maxlength: 128,
                        value: confirmation(),
                        oninput: move |e| confirmation.set(e.value()),
                    }
                }
                numamatsu_ui::Notice { message: error() }
                button {
                    class: "button primary full",
                    r#type: "submit",
                    disabled: busy(),
                    if busy() { "Salvando…" } else { "Salvar senha e acessar painel" }
                }
            }
        }
    }
}
