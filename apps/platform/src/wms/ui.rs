use dioxus::prelude::*;
use numamatsu_wms::domain::{display_quantity as q, Draft, Item, Overview};
fn status(value: &str) -> &str {
    match value {
        "sending" => "Enviando",
        "succeeded" => "Recebido pelo fornecedor",
        "failed" => "Falha no envio",
        "uncertain" => "Recebimento não confirmado · automático pausado",
        "cancelled" => "Envio cancelado",
        _ => "Nenhum envio",
    }
}
fn use_poll(mut tick: Signal<u64>, id: &'static str) {
    use_effect(move || {
        spawn(async move {
            let script=format!("const el=document.getElementById('{id}');if(!el)return;const notify=()=>{{if(document.visibilityState==='visible')dioxus.send(true)}};const timer=setInterval(notify,30000);window.addEventListener('focus',notify);window.addEventListener('stock-changed',notify);const observer=new MutationObserver(()=>{{if(!el.isConnected){{clearInterval(timer);window.removeEventListener('focus',notify);window.removeEventListener('stock-changed',notify);observer.disconnect()}}}});observer.observe(document.body,{{childList:true,subtree:true}});");
            let mut eval = document::eval(&script);
            while eval.recv::<bool>().await.is_ok() {
                tick += 1;
            }
        });
    });
}
async fn changed() {
    let _ = document::eval("window.dispatchEvent(new Event('stock-changed'))").await;
}
#[component]
pub fn StockBadge() -> Element {
    let tick = use_signal(|| 0u64);
    use_poll(tick, "stock-notification-badge");
    let data = use_server_future(move || {
        let _ = tick();
        super::api::alerts()
    })?;
    let count = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|v| v.iter().filter(|a| a.unread).count())
        .unwrap_or(0);
    rsx! {span {id:"stock-notification-badge",class:if count==0{"hidden"}else{"rounded-full bg-rose-500 px-2 py-0.5 text-xs font-semibold text-white"},aria_label:format!("{count} avisos de estoque não lidos"),if count>0 {"{count}"}}}
}
#[component]
pub fn StockNotifications() -> Element {
    let tick = use_signal(|| 0u64);
    use_poll(tick, "stock-notifications");
    let mut data = use_server_future(move || {
        let _ = tick();
        super::api::alerts()
    })?;
    let mut error = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let alerts = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let empty = alerts.is_empty();
    rsx! {section {id:"stock-notifications",class:if empty{"hidden"}else{"mb-6 break-words"},
        h2 {class:"mb-4 text-xl font-semibold","Estoque baixo"}
        numamatsu_ui::Notice {message:error()}
        div {class:"grid gap-4 sm:grid-cols-2",for alert in alerts {article {class:"card",key:"{alert.id}",
            div {class:"row-heading",h3 {"{alert.name}"}if alert.unread {span {class:"badge","Novo"}}}
            p {"Saldo: {q(alert.quantity)} {alert.unit} · Limite: {q(alert.threshold)} {alert.unit}. É necessário repor este item."}
            div {class:"actions",Link {to:crate::application::Route::Stock {},class:"button secondary","Ver estoque"}
                if alert.unread {button {class:"button secondary",disabled:busy(),onclick:move |_|{let id=alert.id.clone();async move {busy.set(true);let result=async {let csrf=crate::identity::api::csrf().await?;super::api::read_alert(id,csrf).await}.await;match result{Ok(())=>{data.restart();changed().await;},Err(e)=>error.set(e.to_string())}busy.set(false);}},"Marcar como lida"}}
            }
        }}}
    }}
}
#[component]
pub fn Stock() -> Element {
    let mut search = use_signal(String::new);
    let mut query = use_signal(String::new);
    let tick = use_signal(|| 0u64);
    use_poll(tick, "stock-page");
    let mut data = use_server_future(move || {
        let _ = tick();
        super::api::overview(query())
    })?;
    let mut tab = use_signal(|| "items".to_owned());
    let mut draft = use_signal(|| None::<Draft>);
    let mut movement = use_signal(|| None::<Item>);
    let mut error = use_signal(String::new);
    let mut success = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let overview = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {div {id:"stock-page",
        div {class:"page-heading",p {class:"eyebrow","GESTÃO DE ESTOQUES"}h1 {"Seu estoque, em dia"}p {"Controle os saldos e organize a reposição dos seus produtos e insumos."}
            div {class:"actions mt-5",button {class:"button primary",onclick:move |_|draft.set(Some(Draft::default())),"Novo item"}button {class:"button secondary",disabled:busy(),onclick:move |_|data.restart(),"Atualizar"}}
        }
        numamatsu_ui::Notice {message:error(),success:success()}
        if let Some(Err(e))=&*data.read(){numamatsu_ui::Notice {message:e.to_string()}}
        section {class:"card mb-6 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between",
            div {p {class:"eyebrow !mb-2","REPOSIÇÃO"}h2 {class:"!mb-2",if overview.alerts.len()==1 {"1 item em baixa"}else{"{overview.alerts.len()} itens em baixa"}}p {class:"!mb-0","Confira os avisos e solicite a compra ao fornecedor."}}
            button {class:"button secondary shrink-0",onclick:move |_|tab.set("low".into()),"Ver reposição"}
        }
        nav {class:"dashboard-tabs",aria_label:"Áreas do estoque",for (value,label) in [("items","Itens"),("low","Reposição"),("requests","Envios ao fornecedor"),("movements","Movimentações")] {
            button {r#type:"button",class:if tab()==value{"dashboard-tab dashboard-tab-active !shadow-none"}else{"dashboard-tab !shadow-none"},onclick:move |_|tab.set(value.into()),"{label}"}
        }}
        if tab()=="items" {
            form {class:"mb-6 flex flex-col gap-3 sm:flex-row sm:items-end",onsubmit:move |e|{e.prevent_default();query.set(search());},label {class:"flex-1","Pesquisar por nome" input {value:search(),maxlength:200,placeholder:"Nome do produto ou insumo",oninput:move |e|search.set(e.value())}}button {class:"button secondary",r#type:"submit","Pesquisar"}}
            if overview.items.is_empty(){numamatsu_ui::Empty {title:"Nenhum item encontrado",description:"Cadastre um novo item ou ajuste sua pesquisa."}}
            div {class:"grid gap-4 xl:grid-cols-2",for item in overview.items {StockCard {key:"{item.id}-{item.version}",item:item.clone(),busy:busy(),onedit:move |id:String|async move {busy.set(true);match super::api::edit(id).await{Ok(d)=>draft.set(Some(d)),Err(e)=>{success.set(false);error.set(e.to_string());}}busy.set(false);},onmovement:move |i|movement.set(Some(i)),onchange:move |message:String|{success.set(true);error.set(message);data.restart();spawn(changed());}}}}
            p {class:"mt-4 text-sm text-slate-500","Exibindo até 500 resultados por pesquisa."}
        } else if tab()=="low" {
            if overview.alerts.is_empty(){numamatsu_ui::Empty {title:"Estoque em dia",description:"Nenhum item está abaixo do limite de reposição."}}
            div {class:"grid gap-4 xl:grid-cols-2",for alert in overview.alerts {
                article {class:"card",key:"{alert.id}",div {class:"row-heading",h2 {"{alert.name}"}span {class:"rounded-full bg-amber-50 px-3 py-1 text-xs font-semibold text-amber-800","Repor estoque"}}
                    p {"Saldo: {q(alert.quantity)} {alert.unit}"}p {"Limite de aviso: {q(alert.threshold)} {alert.unit}"}
                    button {class:"button primary",disabled:busy(),onclick:move |_|{let id=alert.item_id.clone();async move {busy.set(true);success.set(false);let result=async {let csrf=crate::identity::api::csrf().await?;super::api::request_purchase(id,csrf).await}.await;match result{Ok(message)=>{success.set(true);error.set(message);},Err(e)=>error.set(e.to_string())}data.restart();busy.set(false);}},"Solicitar compra"}
                }
            }}
            p {class:"mt-4 text-sm text-slate-500","O envio usa o POST configurado no item e pode gerar uma compra no fornecedor."}
        } else if tab()=="requests" {RequestHistory {overview:overview.clone()}}
        else {MovementHistory {overview:overview.clone()}}
        if let Some(d)=draft(){StockEditor {key:"{d.id}-{d.version}",initial:d,onclose:move |_|draft.set(None),onsaved:move |_|{draft.set(None);data.restart();success.set(true);error.set("Item salvo.".into());spawn(changed());}}}
        if let Some(i)=movement(){MovementEditor {item:i,onclose:move |_|movement.set(None),onsaved:move |_|{movement.set(None);data.restart();success.set(true);error.set("Movimentação registrada.".into());spawn(changed());}}}
    }}
}
#[component]
fn StockCard(
    item: Item,
    busy: bool,
    onedit: EventHandler<String>,
    onmovement: EventHandler<Item>,
    onchange: EventHandler<String>,
) -> Element {
    let mut working = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    rsx! {article {class:"card",div {class:"row-heading",h2 {class:"break-words","{item.name}"}span {class:if item.quantity<item.threshold{"rounded-full bg-amber-50 px-3 py-1 text-xs font-semibold text-amber-800"}else{"badge"},if item.quantity<item.threshold {"Estoque baixo"}else{"Em dia"}}}
        p {class:"!mb-2 !text-2xl !font-semibold !text-slate-900","{q(item.quantity)} {item.unit}"}
        p {"Limite de aviso: {q(item.threshold)} {item.unit}"}p {"Compra sugerida: {q(item.order_quantity)} {item.unit}"}
        div {class:"my-4 flex items-center justify-between gap-4 rounded-xl bg-slate-50 p-3",div {p {class:"!m-0 !font-medium !text-slate-800","Envio automático"}p {class:"!m-0","A cada {item.interval_minutes} minutos, enquanto houver baixa."}}
            label {class:"switch",input {r#type:"checkbox",role:"switch",aria_label:format!("Envio automático de {}",item.name),checked:item.automatic,disabled:busy||working()||!item.configured,onchange:{let id=item.id.clone();move |e|{let id=id.clone();let enabled=e.checked();async move{working.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::automation(id,enabled,csrf).await}.await;match result{Ok(())=>onchange.call("Automação atualizada.".into()),Err(e)=>error.set(e.to_string())}working.set(false);}}}}span {}}}
        p {class:"!text-xs","{status(&item.last_status)}"}
        if !item.configured {p {"Configure o POST no botão Editar para liberar os envios ao fornecedor."}}
        div {class:"actions",
            button {class:"button secondary",disabled:busy||working(),onclick:{let id=item.id.clone();move |_|onedit.call(id.clone())},"Editar"}
            button {class:"button secondary",disabled:busy||working(),onclick:{let item=item.clone();move |_|onmovement.call(item.clone())},"Entrada ou saída"}
            button {class:"button danger",disabled:busy||working(),onclick:move |_|confirm.set(true),"Excluir"}
        }
        if confirm(){div {class:"mt-4 rounded-xl border border-rose-200 bg-rose-50 p-4",p {"Excluir este item? O histórico será preservado e os envios automáticos serão desligados."}div {class:"actions",
            button {class:"button danger",disabled:working(),onclick:{let id=item.id.clone();move |_|{let id=id.clone();async move {working.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::remove(id,csrf).await}.await;match result{Ok(())=>onchange.call("Item excluído.".into()),Err(e)=>error.set(e.to_string())}working.set(false);}}},"Confirmar exclusão"}
            button {class:"button secondary",onclick:move |_|confirm.set(false),"Cancelar"}
        }}}
        numamatsu_ui::Notice {message:error()}
    }}
}
#[component]
fn StockEditor(initial: Draft, onclose: EventHandler<()>, onsaved: EventHandler<()>) -> Element {
    let mut draft = use_signal(|| initial);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let editing = !draft().id.is_empty();
    let header_hint = if editing {
        "Já configurados; deixe vazio para manter. Use {} para limpar."
    } else {
        r#"{"Authorization": "Bearer SUA_CHAVE"}"#
    };
    rsx! {div {class:"modal-backdrop",div {class:"modal !max-w-3xl",role:"dialog",aria_modal:true,aria_label:if editing{"Editar item de estoque"}else{"Novo item de estoque"},
        div {class:"row-heading",h2 {if editing {"Editar item"}else{"Novo item"}}button {class:"button secondary",disabled:busy(),onclick:move |_|onclose.call(()),"Fechar"}}
        form {onsubmit:move |e|{e.prevent_default();async move {busy.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::save(draft(),csrf).await}.await;match result{Ok(_)=>onsaved.call(()),Err(e)=>error.set(e.to_string())}busy.set(false);}},
            fieldset {disabled:busy(),
                div {class:"form-grid",
                    label {"Nome do item" input {required:true,maxlength:160,value:draft().name,oninput:move |e|draft.write().name=e.value()}}
                    label {"Unidade" input {required:true,maxlength:24,placeholder:"un, kg, litro…",value:draft().unit,oninput:move |e|draft.write().unit=e.value()}}
                    if !editing {label {"Saldo inicial" input {r#type:"number",min:"0",step:"0.001",required:true,value:draft().initial_quantity,oninput:move |e|draft.write().initial_quantity=e.value()}}}
                    label {"Limite para avisar reposição" input {r#type:"number",min:"0",step:"0.001",required:true,value:draft().threshold,oninput:move |e|draft.write().threshold=e.value()}}
                    label {"Quantidade para comprar" input {r#type:"number",min:"0.001",step:"0.001",required:true,value:draft().order_quantity,oninput:move |e|draft.write().order_quantity=e.value()}}
                }
                p {class:"text-sm text-slate-500","O aviso aparece quando o saldo fica menor que o limite. Para alterar o saldo de um item existente, use Entrada ou saída."}
                section {class:"my-6 rounded-xl border border-slate-200 p-4 sm:p-5",h3 {class:"mb-2 text-lg font-semibold","POST para o fornecedor"}p {"Preencha com os dados de integração fornecidos pelo seu fornecedor. Deixe o endereço vazio se quiser apenas controlar o estoque."}
                    label {"Endereço HTTPS do fornecedor" input {r#type:"url",maxlength:2048,placeholder:"https://fornecedor.com/pedidos",value:draft().supplier_url,oninput:move |e|draft.write().supplier_url=e.value()}}
                    label {"Cabeçalhos do POST (JSON)" textarea {class:"font-mono",rows:3,placeholder:header_hint,value:draft().headers_json,oninput:move |e|draft.write().headers_json=e.value()}}
                    label {"Corpo do POST (JSON)" textarea {class:"font-mono",rows:7,maxlength:65536,value:draft().body_json,oninput:move |e|draft.write().body_json=e.value()}}
                    p {class:"break-words text-xs text-slate-500","Campos automáticos: {{{{item_id}}}}, {{{{name}}}}, {{{{unit}}}}, {{{{quantity}}}}, {{{{threshold}}}}, {{{{order_quantity}}}}, {{{{request_id}}}}. O envio sempre usa o método POST."}
                }
                div {class:"form-grid",
                    label {"Intervalo entre envios (minutos)" input {r#type:"number",min:1,max:10080,required:true,value:draft().interval_minutes,oninput:move |e|{if let Ok(v)=e.value().parse(){draft.write().interval_minutes=v;}}}}
                    label {class:"checkbox-label",input {r#type:"checkbox",checked:draft().automatic,onchange:move |e|draft.write().automatic=e.checked()},"Ativar envio automático deste item"}
                }
                p {class:"text-sm text-slate-500","Desligado: você solicita a compra manualmente. Ligado: o POST se repete no intervalo escolhido, enquanto o estoque continuar abaixo do limite. Cada envio pode gerar uma compra."}
            }
            numamatsu_ui::Notice {message:error()}
            button {class:"button primary full",r#type:"submit",disabled:busy(),if busy(){"Salvando…"}else{"Salvar item"}}
        }
    }}}
}
#[component]
fn MovementEditor(item: Item, onclose: EventHandler<()>, onsaved: EventHandler<()>) -> Element {
    let mut amount = use_signal(String::new);
    let mut reason = use_signal(String::new);
    let mut withdraw = use_signal(|| false);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {div {class:"modal-backdrop",div {class:"modal",role:"dialog",aria_modal:true,aria_label:"Registrar movimentação",
        div {class:"row-heading",h2 {"Entrada ou saída"}button {class:"button secondary",disabled:busy(),onclick:move |_|onclose.call(()),"Fechar"}}
        p {"{item.name} · Saldo: {q(item.quantity)} {item.unit}"}
        form {onsubmit:move |e|{e.prevent_default();let id=item.id.clone();async move{busy.set(true);let result=async{let csrf=crate::identity::api::csrf().await?;super::api::adjust(id,amount(),withdraw(),reason(),csrf).await}.await;match result{Ok(())=>onsaved.call(()),Err(e)=>error.set(e.to_string())}busy.set(false);}},
            fieldset {disabled:busy(),label {"Tipo de movimentação" select {value:if withdraw(){"out"}else{"in"},onchange:move |e|withdraw.set(e.value()=="out"),option {value:"in","Entrada"}option {value:"out","Saída"}}}
                label {"Quantidade" input {r#type:"number",min:"0.001",step:"0.001",required:true,value:amount(),oninput:move |e|amount.set(e.value())}}
                label {"Motivo" input {required:true,maxlength:240,placeholder:"Recebimento de compra, consumo, ajuste…",value:reason(),oninput:move |e|reason.set(e.value())}}
            }
            numamatsu_ui::Notice {message:error()}
            button {class:"button primary full",r#type:"submit",disabled:busy(),"Registrar movimentação"}
        }
    }}}
}
#[component]
fn RequestHistory(overview: Overview) -> Element {
    rsx! {section {h2 {class:"mb-4 text-xl font-semibold","Últimos 50 envios"}if overview.attempts.is_empty(){numamatsu_ui::Empty {title:"Nenhuma solicitação enviada",description:"Configure o POST em um item e envie uma solicitação na aba Reposição."}}
        div {class:"grid gap-4 sm:grid-cols-2",for attempt in overview.attempts {article {class:"card",key:"{attempt.id}",h3 {"{attempt.item_name}"}p {"{status(&attempt.status)}"}p {if attempt.automatic {"Envio automático"}else{"Envio manual"}}if let Some(code)=attempt.http_status {p {"Resposta HTTP: {code}"}}p {class:"break-all !text-xs","Protocolo: {attempt.id}"}p {class:"!text-xs","{date(attempt.created)}"}}}}
    }}
}
#[component]
fn MovementHistory(overview: Overview) -> Element {
    rsx! {section {h2 {class:"mb-4 text-xl font-semibold","Últimas 50 movimentações"}if overview.movements.is_empty(){numamatsu_ui::Empty {title:"Nenhuma movimentação",description:"As entradas, saídas e saldos iniciais serão registrados aqui."}}
        div {class:"grid gap-4 sm:grid-cols-2",for (index,m) in overview.movements.into_iter().enumerate(){article {class:"card",key:"{index}",h3 {"{m.item_name}"}p {if m.delta>=0 {"Entrada: {q(m.delta)}"}else{"Saída: {q(-m.delta)}"}}p {"Saldo após movimentação: {q(m.balance)}"}p {"{m.reason}"}p {class:"!text-xs","{date(m.created)}"}}}}
    }}
}
fn date(timestamp: i64) -> String {
    // Locale-independent UTC time without exposing a raw epoch to the user.
    let days = timestamp.div_euclid(86400);
    let seconds = timestamp.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + i64::from(m <= 2);
    format!(
        "{d:02}/{m:02}/{y} {:02}:{:02} UTC",
        seconds / 3600,
        seconds / 60 % 60
    )
}
