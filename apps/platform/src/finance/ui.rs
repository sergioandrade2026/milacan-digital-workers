use super::api::PricedItem;
use crate::application::Route;
use dioxus::prelude::*;
use numamatsu_finance::domain::{decimal, money, Payment, Report};
fn encode(s: &str) -> String {
    s.bytes().map(|b| format!("%{b:02X}")).collect()
}
#[component]
pub fn Finance() -> Element {
    let mut tab = use_signal(|| "insights".to_owned());
    let mut days = use_signal(|| 30u32);
    let mut search = use_signal(String::new);
    let mut dataset = use_signal(|| None::<bool>);
    let mut data = use_server_future(move || super::api::report(days(), dataset()))?;
    let mut prices = use_server_future(super::api::prices)?;
    let mut editing = use_signal(|| None::<PricedItem>);
    use_effect(move || {
        spawn(async move {
            while let Ok(value)=document::eval("await new Promise(resolve=>setTimeout(resolve,15000)); return document.visibilityState==='visible';").await{if value.as_bool()==Some(true){data.restart();}}
        });
    });
    let report = data
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    let items = prices
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .unwrap_or_default();
    rsx! {div {
        div {class:"page-heading",p {class:"eyebrow","FINANCEIRO"}h1 {"Seu negócio em números"}
            div {class:"actions mt-4",label{r#for:"finance-dataset","Vendas exibidas" select{id:"finance-dataset",aria_label:"Vendas exibidas",value:match dataset(){None=>"current",Some(true)=>"real",Some(false)=>"test"},onchange:move|e|dataset.set(match e.value().as_str(){"real"=>Some(true),"test"=>Some(false),_=>None}),option{value:"current",selected:dataset().is_none(),"Modo atual"}option{value:"real",selected:dataset()==Some(true),"Reais"}option{value:"test",selected:dataset()==Some(false),"De teste"}}}span {class:"badge",if report.production{"Vendas reais"}else{"Vendas de teste"}}label {"Período" select {value:days().to_string(),onchange:move|e|{if let Ok(v)=e.value().parse(){days.set(v)}},option {value:"7",selected:days()==7,"Últimos 7 dias"}option {value:"30",selected:days()==30,"Últimos 30 dias"}option {value:"90",selected:days()==90,"Últimos 90 dias"}option {value:"365",selected:days()==365,"Último ano"}}}}
        }
        if let Some(Err(e))=&*data.read(){numamatsu_ui::Notice{message:e.to_string()}}
        if let Some(Err(e))=&*prices.read(){numamatsu_ui::Notice{message:e.to_string()}}
        nav {class:"dashboard-tabs",aria_label:"Financeiro",for (key,label) in [("insights","Agente financeiro"),("kpis","KPIs e relatórios"),("prices","Preços e descontos"),("sales","Vendas"),("payments","Pagamentos Pix")] {button {r#type:"button",class:if tab()==key{"dashboard-tab dashboard-tab-active !shadow-none"}else{"dashboard-tab !shadow-none"},onclick:move |_|tab.set(key.into()),"{label}"}}}
        if tab()=="payments"{PaymentTransactions{}}else if tab()=="insights" {section {class:"space-y-4",h2 {class:"mb-5 text-xl font-semibold","Insights do período"}for (index,insight) in report.insights.iter().enumerate(){article {class:"card flex items-start gap-4",key:"{index}",span {class:"flex size-10 shrink-0 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600",numamatsu_ui::Icon{name:"modules",class:"size-5"}}p {class:"!m-0 leading-7","{insight}"}}}}}
        else if tab()=="kpis" {Indicators {report:report.clone()}}
        else if tab()=="prices" {
            label {class:"mb-5 block","Pesquisar produto ou serviço" input {value:search(),maxlength:200,oninput:move |e|search.set(e.value())}}
            div {class:"grid max-h-[70vh] gap-4 overflow-y-auto p-1 sm:grid-cols-2",for entry in items.iter().filter(|p|p.item.name.to_lowercase().contains(&search().to_lowercase())) {article {class:"card",key:"{entry.item.id}",div {class:"row-heading",h2 {class:"break-words","{entry.item.name}"}span {class:"badge",if entry.item.kind=="service"{"Serviço"}else{"Produto"}}}p {class:"!text-xl !font-semibold !text-slate-900","{money(entry.price.total())}"}
                if entry.price.discount_bps>0 {p {"Desconto: {entry.price.discount_bps as f64 / 100.0}%"}}
                button {class:"button secondary",onclick:{let p=entry.clone();move |_|editing.set(Some(p.clone()))},"Editar preço"}
            }}}
            if items.is_empty(){numamatsu_ui::Empty {title:"Nenhum item cadastrado",description:"Adicione produtos e serviços no catálogo."}}
        } else {Sales {report:report.clone()}}
        if let Some(p)=editing(){PriceEditor {initial:p,onclose:move |_|editing.set(None),onsaved:move |_|{editing.set(None);prices.restart();data.restart();}}}
    }}
}
#[component]
fn PriceEditor(
    initial: PricedItem,
    onclose: EventHandler<()>,
    onsaved: EventHandler<()>,
) -> Element {
    let name = initial.item.name;
    let mut draft = use_signal(|| initial.price);
    let mut amount = use_signal(|| format!("{}.{:02}", draft().cents / 100, draft().cents % 100));
    let mut discount = use_signal(|| {
        format!(
            "{}.{:02}",
            draft().discount_bps / 100,
            draft().discount_bps % 100
        )
    });
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    rsx! {div {class:"modal-backdrop",div {class:"modal !max-w-xl",role:"dialog",aria_modal:true,aria_label:"Editar preço",
        div {class:"row-heading",h2 {"{name}"}button {class:"button secondary",disabled:busy(),onclick:move |_|onclose.call(()),"Fechar"}}
        form {onsubmit:move |e|{e.prevent_default();async move{busy.set(true);error.set(String::new());let result=async{let mut p=draft();p.cents=decimal(&amount()).map_err(ServerFnError::new)?;p.discount_bps=decimal(&discount()).map_err(ServerFnError::new)?;p.validate().map_err(ServerFnError::new)?;let csrf=crate::identity::api::csrf().await?;super::api::save_price(p,csrf).await}.await;match result{Ok(())=>onsaved.call(()),Err(e)=>error.set(e.to_string())}busy.set(false);}},
            fieldset {disabled:busy(),div {class:"form-grid",label {"Preço (R$)" input {required:true,inputmode:"decimal",value:amount(),oninput:move |e|amount.set(e.value())}}label {"Desconto (%)" input {required:true,inputmode:"decimal",value:discount(),oninput:move |e|discount.set(e.value())}}}
                label {class:"checkbox-label",input {r#type:"checkbox",checked:draft().show_price,onchange:move |e|draft.write().show_price=e.checked()},"Mostrar preço no portfólio"}
                label {class:"checkbox-label",input {r#type:"checkbox",checked:draft().share_price,onchange:move |e|draft.write().share_price=e.checked()},"Compartilhar preço com o Atendente Comercial"}
            }
            numamatsu_ui::Notice {message:error()}
            button {class:"button primary full",disabled:busy(),r#type:"submit",if busy(){"Salvando…"}else{"Salvar"}}
        }
    }}}
}
const COLORS: [&str; 6] = [
    "#4f46e5", "#06b6d4", "#8b5cf6", "#f59e0b", "#10b981", "#64748b",
];
#[component]
fn Indicators(report: Report) -> Element {
    let average = if report.count > 0 {
        report.revenue / report.count
    } else {
        0
    };
    let mut categories: Vec<(String, i64)> = report
        .ranking
        .iter()
        .take(5)
        .map(|m| (m.name.clone(), m.revenue))
        .collect();
    let others: i64 = report.ranking.iter().skip(5).map(|m| m.revenue).sum();
    if others > 0 {
        categories.push(("Outros".into(), others))
    }
    let mut offset = 0.0;
    let segments: Vec<_> = categories
        .iter()
        .enumerate()
        .map(|(i, (name, value))| {
            let share = if report.revenue > 0 {
                *value as f64 / report.revenue as f64 * 100.0
            } else {
                0.0
            };
            let start = offset;
            offset += share;
            (name.clone(), *value, share, start, COLORS[i])
        })
        .collect();
    let max = report
        .daily
        .iter()
        .map(|m| m.revenue)
        .max()
        .unwrap_or(1)
        .max(1);
    rsx! {section {
        div {class:"mb-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-4",for (label,value) in [("Receita",money(report.revenue)),("Vendas",report.count.to_string()),("Ticket médio",money(average)),("Descontos",money(report.discounts))]{article {class:"card",p {class:"!mb-2 !text-sm","{label}"}p {class:"!m-0 !text-2xl !font-semibold !text-slate-900","{value}"}}}}
        if report.count==0{numamatsu_ui::Empty {title:"Nenhuma venda no período",description:"Os gráficos aparecem quando uma compra de teste for concluída."}}
        else {
            div {class:"grid gap-6 xl:grid-cols-2",
                article {class:"card",h2 {"Receita por produto e serviço"}
                    div {class:"mx-auto max-w-[280px]",svg {view_box:"0 0 42 42",role:"img","aria-label":"Gráfico de participação na receita",circle {cx:"21",cy:"21",r:"15.9155",fill:"none",stroke:"#e2e8f0",stroke_width:"8"}
                        for (name,_,share,start,color) in &segments {circle {cx:"21",cy:"21",r:"15.9155",fill:"none",stroke:*color,stroke_width:"8",stroke_dasharray:format!("{share} {}",100.0-share),stroke_dashoffset:format!("{}",-start),transform:"rotate(-90 21 21)",title {"{name}: {share:.1}%"}}}
                    }}
                    ul {class:"space-y-3",for (name,value,share,_,color) in &segments {li {class:"flex items-center gap-3 text-sm",span {class:"size-3 shrink-0 rounded-full",style:format!("background:{color}")}span {class:"min-w-0 flex-1 break-words","{name}"}span {"{share:.1}% · {money(*value)}"}}}}
                }
                article {class:"card",h2 {"Receita por dia"}div {class:"max-h-80 space-y-4 overflow-y-auto",for m in &report.daily {div {div {class:"mb-1 flex justify-between gap-3 text-xs",span {"{m.name}"}span {"{money(m.revenue)}"}}div {class:"h-3 overflow-hidden rounded-full bg-slate-100",div {class:"h-full rounded-full bg-indigo-600",style:format!("width:{}%",m.revenue as f64/max as f64*100.0)}}}}}}
            }
            article {class:"card mt-6",h2 {"Produtos e serviços mais vendidos"}div {class:"space-y-4",for m in report.ranking.iter().take(10){div {class:"flex items-center justify-between gap-4 border-b border-slate-100 pb-3",span {class:"min-w-0 break-words","{m.name}"}span {class:"shrink-0 text-sm text-slate-600","{m.count} vendas · {money(m.revenue)}"}}}}}
        }
    }}
}
fn csv_cell(value: &str) -> String {
    let cleaned = value.replace(['\n', '\r', '\t'], " ");
    let formula = cleaned
        .trim_start_matches(char::is_whitespace)
        .starts_with(['=', '+', '-', '@']);
    format!(
        "\"{}{}\"",
        if formula { "'" } else { "" },
        cleaned.replace('"', "\"\"")
    )
}
#[cfg(test)]
mod csv_tests {
    #[test]
    fn spreadsheet_formulas_after_whitespace_are_inert() {
        for formula in [
            "=cmd()",
            "  =HYPERLINK(\"bad\")",
            "\t+1",
            " -1+2",
            "@SUM(A1)",
        ] {
            assert!(super::csv_cell(formula).starts_with("\"'"));
        }
        assert_eq!(super::csv_cell("Produto"), "\"Produto\"");
    }
}
#[component]
fn Sales(report: Report) -> Element {
    let csv = format!(
        "Produto;Tipo;Comprador;Valor em centavos;Desconto em centavos;Data UTC;Situação\n{}",
        report
            .sales
            .iter()
            .map(|s| {
                let cell = |v: &str| csv_cell(v);
                format!(
                    "{};{};{};{};{};{};{}",
                    cell(&s.name),
                    cell(&s.kind),
                    cell(&s.buyer),
                    s.amount,
                    s.discount,
                    s.created,
                    if report.production {
                        "Real"
                    } else {
                        "Simulada"
                    }
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    );
    rsx! {section {div {class:"row-heading",h2 {"Últimas 100 vendas do período"}a {class:"button secondary",download:if report.production{"vendas-reais.csv"}else{"vendas-simuladas.csv"},href:format!("data:text/csv;charset=utf-8,{}",encode(&csv)),"Exportar CSV"}}
        if report.sales.is_empty(){numamatsu_ui::Empty {title:"Nenhuma venda",description:"As compras concluídas aparecerão aqui."}}
        div {class:"grid gap-4 sm:grid-cols-2",for sale in &report.sales {article {class:"card",key:"{sale.id}",div {class:"row-heading",h3 {class:"break-words","{sale.name}"}span {class:"badge",if report.production{"Real"}else{"Simulada"}}}p {"{sale.buyer}"}p {class:"!font-semibold !text-slate-900","{money(sale.amount)}"}p {class:"!text-xs break-all","Pedido: {sale.id}"}}}}
    }}
}
#[component]
pub fn Checkout(slug: String, item: String) -> Element {
    use numamatsu_finance::inter::PaymentMode;
    let query_slug = slug.clone();
    let query_item = item.clone();
    let mut quote =
        use_server_future(move || super::api::quote(query_slug.clone(), query_item.clone()))?;
    let mut name = use_signal(String::new);
    let mut cpf = use_signal(String::new);
    let mut payment = use_signal(|| None::<Payment>);
    let mut token = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut restoring = use_signal(|| true);
    let mut error = use_signal(String::new);
    let nav = use_navigator();
    let storage_key = encode(&format!("numamatsu-checkout:{slug}:{item}"));
    use_effect({
        let slug = slug.clone();
        let item = item.clone();
        let key = storage_key.clone();
        move || {
            let slug = slug.clone();
            let item = item.clone();
            let key = key.clone();
            spawn(async move {
                let saved = document::eval(&format!(
                    "return sessionStorage.getItem(decodeURIComponent('{key}')) || ''; "
                ))
                .await;
                if let Ok(value) = saved {
                    if let Some(saved) = value
                        .as_str()
                        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    {
                        token.set(saved.into());
                        if let Ok(csrf) = crate::identity::api::csrf().await {
                            if let Ok(p) =
                                super::api::payment_status(slug, item, saved.into(), csrf).await
                            {
                                payment.set(Some(p));
                            }
                        }
                    }
                }
                restoring.set(false);
            });
        }
    });
    use_effect({
        let slug = slug.clone();
        let item = item.clone();
        let key = storage_key.clone();
        move || {
            let slug = slug.clone();
            let item = item.clone();
            let key = key.clone();
            spawn(async move {
                loop {
                    if document::eval(
                        "await new Promise(resolve => setTimeout(resolve, 5000)); return null;",
                    )
                    .await
                    .is_err()
                    {
                        break;
                    }
                    let Some(p) = payment() else { continue };
                    if p.mode != PaymentMode::Production {
                        continue;
                    }
                    if p.paid {
                        let _=document::eval(&format!("sessionStorage.removeItem(decodeURIComponent('{key}')); window.alert('Pagamento confirmado'); return null;")).await;
                        let kind = quote
                            .read()
                            .as_ref()
                            .and_then(|r| r.as_ref().ok())
                            .map(|q| q.kind.clone())
                            .unwrap_or_default();
                        nav.push(crate::portfolio::domains::route(if kind == "service" {
                            Route::PublicService {
                                slug: slug.clone(),
                                item: item.clone(),
                            }
                        } else {
                            Route::PublicProduct {
                                slug: slug.clone(),
                                item: item.clone(),
                            }
                        }));
                        break;
                    }
                    if matches!(p.state.as_str(), "removed") {
                        continue;
                    }
                    let response = async {
                        let csrf = crate::identity::api::csrf().await?;
                        super::api::payment_status(slug.clone(), item.clone(), p.token, csrf).await
                    }
                    .await;
                    if let Ok(updated) = response {
                        payment.set(Some(updated));
                    }
                }
            });
        }
    });
    let q = quote
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .cloned()
        .or_else(|| {
            payment().map(|p| super::api::Quote {
                name: p.name,
                amount: p.amount,
                token: p.token,
                kind: p.kind,
                mode: p.mode,
            })
        });
    rsx! {main{class:"min-h-screen bg-slate-50 px-4 py-8 sm:py-14",
        div{class:"mx-auto max-w-lg",
            Link{class:"mb-6 inline-flex min-h-11 items-center text-sm text-indigo-700",to:crate::portfolio::domains::route(Route::PublicPortfolio{slug:slug.clone()}),"← Voltar ao portfólio"}
            section{class:"card !p-6 sm:!p-8",
                if let Some(q)=q{
                    span{class:"badge mb-5",if payment().as_ref().map(|p|p.mode).unwrap_or(q.mode)==PaymentMode::Production{"Produção · pagamento Pix"}else{"Teste · sem cobrança real"}}
                    h1{class:"mb-2 text-2xl font-semibold text-slate-900",{payment().map(|p|p.name).unwrap_or_else(||q.name.clone())}}
                    p{class:"!mb-6 !text-xl !font-semibold !text-slate-900","{money(payment().as_ref().map(|p|p.amount).unwrap_or(q.amount))}"}
                    if let Some(p)=payment(){
                        if p.paid{h2{class:"!text-lg","Pagamento confirmado"}}
                        else if matches!(p.state.as_str(),"expired"|"removed"){h2{class:"!text-lg","Este pagamento expirou ou foi encerrado"}
                            button{class:"button secondary full mt-4",onclick:{let key=storage_key.clone();move|_|{let key=key.clone();async move{let _=document::eval(&format!("sessionStorage.removeItem(decodeURIComponent('{key}')); return null;")).await;payment.set(None);token.set(String::new());quote.restart();}}},"Iniciar nova compra"}
                        }
                        else if p.state=="review"{h2{class:"!text-lg","Conferindo pagamento"}p{class:"mt-3 text-sm text-slate-600","Aguarde a confirmação do banco. Não pague novamente."}}
                        else if p.qr.is_empty(){h2{class:"!text-lg","Preparando seu Pix"}p{class:"mt-3 text-sm text-slate-600","Aguarde a resposta do Inter. Esta página será atualizada automaticamente."}}
                        else{
                            h2{class:"!text-lg","Pagamento Pix"}
                            img{src:p.qr.clone(),alt:if p.mode==PaymentMode::Production{"QR code Pix para pagamento"}else{"QR code demonstrativo, sem valor de pagamento"},class:"mx-auto my-5 aspect-square w-full max-w-64 rounded-xl border border-slate-200 bg-white p-3"}
                            label{if p.mode==PaymentMode::Production{"Pix copia e cola"}else{"Código de teste"}textarea{readonly:true,rows:3,class:"font-mono text-xs",value:p.code.clone()}}
                            if p.mode==PaymentMode::Production{p{class:"my-4 text-sm text-slate-600","Aguardando pagamento. A confirmação será automática após o recebimento pelo banco."}}
                            button{class:"button primary full",disabled:busy(),onclick:{let slug=slug.clone();let item=item.clone();let kind=q.kind.clone();let key=storage_key.clone();move|_|{let slug=slug.clone();let item=item.clone();let kind=kind.clone();let p=p.clone();let key=key.clone();async move{
                                busy.set(true);error.set(String::new());
                                let result=async{
                                    document::eval(&format!("await navigator.clipboard.writeText(decodeURIComponent('{}')); return null;",encode(&p.code))).await.map_err(|_|ServerFnError::new("Não foi possível copiar. Permita o acesso à área de transferência."))?;
                                    if p.mode==PaymentMode::Test{
                                        let csrf=crate::identity::api::csrf().await?;
                                        super::api::confirm(slug.clone(),item.clone(),p.token,csrf).await?;
                                        document::eval(&format!("sessionStorage.removeItem(decodeURIComponent('{key}')); window.alert('Pagamento efetuado'); return null;")).await.map_err(|_|ServerFnError::new("Pagamento simulado concluído. Volte ao produto."))?;
                                        nav.push(crate::portfolio::domains::route(if kind=="service"{Route::PublicService{slug,item}}else{Route::PublicProduct{slug,item}}));
                                    }
                                    Ok::<_,ServerFnError>(())
                                }.await;
                                if let Err(e)=result{error.set(e.to_string())}busy.set(false);
                            }}},if busy(){"Processando…"}else{"Copiar"}}
                        }
                    }else{
                        h2{class:"!text-lg","Seus dados"}
                        form{onsubmit:{let slug=slug.clone();let item=item.clone();let key=storage_key.clone();move|e|{e.prevent_default();let slug=slug.clone();let item=item.clone();let key=key.clone();let selected=if token().is_empty(){q.token.clone()}else{token()};let mode=q.mode;async move{
                            busy.set(true);error.set(String::new());token.set(selected.clone());
                            let result=async{document::eval(&format!("sessionStorage.setItem(decodeURIComponent('{key}'),'{selected}'); return null;")).await.map_err(|_|ServerFnError::new("Permita o armazenamento da compra nesta aba para continuar."))?;let csrf=crate::identity::api::csrf().await?;super::api::begin(slug,item,selected,name(),cpf(),csrf,mode).await}.await;
                            match result{Ok(p)=>payment.set(Some(p)),Err(e)=>error.set(e.to_string())}busy.set(false);
                        }}},
                            fieldset{disabled:busy()||restoring(),label{"Nome completo" input{required:true,maxlength:120,autocomplete:"name",value:name(),oninput:move|e|name.set(e.value())}}label{"CPF" input{required:true,maxlength:14,inputmode:"numeric",value:cpf(),oninput:move|e|cpf.set(e.value())}}}
                            button{class:"button primary full",r#type:"submit",disabled:busy()||restoring(),if busy(){"Avançando…"}else{"Avançar"}}
                        }
                    }
                }else if let Some(Err(e))=&*quote.read(){numamatsu_ui::Notice{message:e.to_string()}}
                numamatsu_ui::Notice{message:error()}
            }
        }
    }}
}
#[component]
fn PaymentTransactions() -> Element {
    let mut data = use_server_future(super::api::transactions)?;
    rsx! {section{div{class:"row-heading",h2{"Pagamentos Pix"}button{class:"button secondary",onclick:move|_|data.restart(),"Atualizar"}}
        match &*data.read(){Some(Ok(rows))=>rsx!{div{class:"grid gap-4",for row in rows{article{class:"card",h3{class:"break-words font-semibold","{row.name}"}p{"{money(row.amount)}"}p{class:"text-sm text-slate-600",match row.state.as_str(){"paid"=>"Pagamento confirmado","active"=>"Aguardando pagamento","expired"=>"Expirado","removed"=>"Encerrado","review"=>"Precisa de conferência",_=>"Preparando cobrança"}}if !row.error.is_empty(){p{class:"mt-2 text-sm text-rose-700","O banco ainda não confirmou esta consulta. A plataforma continuará verificando."}}p{class:"mt-2 break-all font-mono text-xs text-slate-500","Pedido: {row.id}"}}}}},Some(Err(e))=>rsx!{numamatsu_ui::Notice{message:e.to_string()}},None=>rsx!{p{"Carregando…"}}}
    }}
}
