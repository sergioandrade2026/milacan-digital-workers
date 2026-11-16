use dioxus::prelude::*;
use numamatsu_contracts::access::Permission;
use numamatsu_core::memberships::domain::{Member, MemberRole};
#[component]
pub fn Team() -> Element {
    let session: numamatsu_core::identity::domain::Session = use_context();
    let organization = session.accounts.iter().any(|a| {
        Some(&a.id) == session.account_id.as_ref()
            && a.kind == numamatsu_core::accounts::domain::AccountKind::Organization
    });
    if !organization || session.role != Some(MemberRole::Owner) {
        return rsx! {numamatsu_ui::Empty {title:"Equipe da empresa",description:"Selecione uma conta de empresa da qual você seja proprietário para convidar integrantes."}};
    }
    rsx! {TeamManager {}}
}
#[component]
fn TeamManager() -> Element {
    let session: numamatsu_core::identity::domain::Session = use_context();
    let mut data = use_server_future(super::api::overview)?;
    let mut user = use_signal(String::new);
    let mut role = use_signal(|| MemberRole::Viewer);
    let mut permissions = use_signal(Vec::<Permission>::new);
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let overview = data.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    rsx! {
        div {class:"page-heading",p {class:"eyebrow","EQUIPE DA EMPRESA"}h1 {"Convide as pessoas do seu negócio"}p {"Cada pessoa entra com seu próprio acesso. O convite precisa ser aceito em Notificações antes de liberar a empresa."}}
        if let Some(info)=&overview {
            section {class:"card mb-6",h2 {"Integrantes da empresa"}p {"Integrantes: {info.members.len()} · O proprietário está incluído."}p {class:"text-sm text-slate-500","A equipe é gerenciada pela Milacan. Convites pendentes só concedem acesso depois do aceite."}}
        }
        form {class:"card mb-6",onsubmit:move |e|{e.prevent_default();async move {busy.set(true);let result=async {let csrf=crate::identity::api::csrf().await?;super::api::invite(user(),role(),permissions(),csrf).await}.await;match result {Ok(_)=>{user.set(String::new());message.set("Convite enviado. Aguarde o aceite em Notificações.".into());data.restart();},Err(e)=>message.set(e.to_string())}busy.set(false);}},
            h2 {"Convidar por ID"}
            p {class:"text-sm text-slate-500","Peça à pessoa o ID que aparece no perfil individual dela. O convite é válido por 7 dias."}
            div {class:"form-grid",
                label {"ID do usuário" input {required:true,maxlength:36,placeholder:"Cole o ID do perfil individual",value:user(),oninput:move |e|user.set(e.value())}}
                label {"Perfil de acesso" select {value:role().key(),onchange:move |e|{let r=parse(&e.value());role.set(r);permissions.set(Permission::ALL.into_iter().filter(|p|*p!=Permission::TeamManage && *p!=Permission::PlansManage && r.permits(*p) && session.permissions.contains(p)).collect());},option {value:"viewer","Consulta"}option {value:"editor","Editor"}option {value:"manager","Gestor"}}}
            }
            fieldset {legend {"O que esta pessoa poderá fazer"}div {class:"permission-grid",
                for permission in Permission::ALL.into_iter().filter(|p|*p!=Permission::TeamManage && *p!=Permission::PlansManage && session.permissions.contains(p)) {
                    label {class:"checkbox-label",input {r#type:"checkbox",checked:permissions().contains(&permission),onchange:move |e|{let mut selected=permissions.write();selected.retain(|p|*p!=permission);if e.checked(){selected.push(permission);}}},"{permission.label()}"}
                }
            }}
            p {class:"text-xs text-slate-500","A gestão da equipe permanece exclusiva do proprietário. Você poderá ajustar estas permissões depois do aceite."}
            button {r#type:"submit",class:"button primary",disabled:busy()||overview.as_ref().is_some_and(|i|i.members.len()>=i.max_members as usize),"Enviar convite"}
        }
        numamatsu_ui::Notice {message:message(),success:message().starts_with("Convite enviado")}
        if let Some(info)=overview.clone() {
            if !info.invitations.is_empty() {
                section {class:"card mb-6",h2 {"Convites pendentes"}
                    for invitation in info.invitations {
                        div {key:"{invitation.id}",class:"flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 py-4",
                            div {p {class:"!m-0 font-medium","{invitation.recipient}"}p {class:"!m-0 text-xs text-slate-500","Aguardando aceite · {invitation.role.label()}"}}
                            button {r#type:"button",class:"button secondary",disabled:busy(),onclick:move |_|{let id=invitation.id.clone();async move {busy.set(true);let result=async {let csrf=crate::identity::api::csrf().await?;super::api::cancel(id,csrf).await}.await;match result {Ok(())=>{message.set("Convite cancelado.".into());data.restart();},Err(e)=>message.set(e.to_string())}busy.set(false);}},"Cancelar convite"}
                        }
                    }
                }
            }
            h2 {class:"mb-4 text-lg font-semibold","Integrantes da empresa"}
            div {class:"stack",for member in info.members {MemberCard {key:"{member.user_id}",member,onchange:move |_|data.restart()}}}
        } else if let Some(Err(e))=&*data.read() {numamatsu_ui::Notice {message:e.to_string()}}
    }
}
#[component]
pub fn Notifications() -> Element {
    let mut data = use_server_future(super::api::received)?;
    let mut message = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let invitations = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {
        div {class:"page-heading",p {class:"eyebrow","NOTIFICAÇÕES"}h1 {"Suas notificações"}p {"Veja os avisos da sua conta e os convites para participar de empresas."}}
        crate::wms::ui::StockNotifications {}
        h2 {class:"mb-4 text-xl font-semibold","Convites para empresas"}
        numamatsu_ui::Notice {message:message()}
        if invitations.is_empty() {section {class:"card",h2 {"Nenhum convite pendente"}p {"Depois de aceitar um convite, a empresa aparece no seletor Conta em uso. Você pode alternar entre ela e sua conta individual."}}}
        div {class:"stack",
            for invitation in invitations {
                article {key:"{invitation.id}",class:"card",
                    h2 {"{invitation.company}"}
                    p {"{invitation.inviter} convidou você para a equipe como {invitation.role.label()}."}
                    p {class:"text-sm font-medium","Permissões propostas"}
                    if invitation.permissions.is_empty() {p {"Sem permissões de alteração. O proprietário poderá ajustar seu acesso após o aceite."}}
                    else {ul {class:"mb-5 list-disc space-y-2 pl-5 text-sm text-slate-600",for permission in invitation.permissions.iter().filter(|p|**p!=Permission::PlansManage) {li {"{permission.label()}"}}}}
                    p {class:"text-xs text-slate-500","O convite expira em 7 dias após o envio. A empresa e as permissões do convite precisam continuar válidas no momento do aceite."}
                    div {class:"actions",
                        for (accept,label) in [(true,"Aceitar convite"),(false,"Recusar convite")] {
                            button {r#type:"button",class:if accept {"button primary"} else {"button secondary"},disabled:busy(),onclick:{let id=invitation.id.clone();move |_|{let id=id.clone();async move {busy.set(true);let result=async {let csrf=crate::identity::api::csrf().await?;super::api::respond(id,accept,csrf).await}.await;match result {Ok(())=>{if accept {let _=document::eval("window.location.reload()").await;}else {message.set("Convite recusado.".into());data.restart();}},Err(e)=>message.set(e.to_string())}busy.set(false);}}},"{label}"}
                        }
                    }
                }
            }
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
                            permissions.set(Permission::ALL.into_iter().filter(|p| *p!=Permission::TeamManage && *p!=Permission::PlansManage && r.permits(*p)).collect());
                        },
                        option { value: "viewer", "Leitor" }
                        option { value: "editor", "Editor" }
                        option { value: "manager", "Gestor" }
                    }
                }
                fieldset {
                    legend { "Permissões nesta conta" }
                    div { class: "permission-grid",
                        for p in Permission::ALL.into_iter().filter(|p|*p!=Permission::TeamManage && *p!=Permission::PlansManage) {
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
