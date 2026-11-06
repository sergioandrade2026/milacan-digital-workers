use super::*;
fn repo() -> Repository {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        std::env::set_var(
            "NUMAMATSU_DATA_DIR",
            std::env::temp_dir().join(format!("wms-tests-{}", std::process::id())),
        )
    });
    Repository::open(numamatsu_storage::test_connection("wms").unwrap()).unwrap()
}
fn draft() -> Draft {
    Draft {
        name: "Farinha".into(),
        unit: "kg".into(),
        initial_quantity: "2".into(),
        threshold: "3".into(),
        supplier_url: "https://supplier.example/orders".into(),
        headers_json: r#"{"Authorization":"Bearer private-test-key"}"#.into(),
        ..Default::default()
    }
}
fn configure(r: &mut Repository, account: &str, mut draft: Draft) -> Result<String, String> {
    let product = numamatsu_catalog::items::StockProduct {
        id: id(),
        name: draft.name.clone(),
        active: true,
    };
    r.sync_catalog(account, std::slice::from_ref(&product))?;
    draft.id = product.id;
    r.adjust(
        account,
        "owner",
        &draft.id,
        &draft.initial_quantity,
        false,
        "Contagem inicial no WMS",
    )?;
    draft.version = r.edit(account, &draft.id)?.version;
    r.save(account, "owner", draft)
}
#[test]
fn stock_alerts_are_strict_deduplicated_per_episode_and_per_user() {
    let mut r = repo();
    let id = configure(&mut r, "a", draft()).unwrap();
    assert_eq!(r.alerts("a", "owner").unwrap().len(), 1);
    let alert = r.alerts("a", "owner").unwrap().remove(0);
    assert!(alert.unread);
    r.read_alert("b", "owner", &alert.id).unwrap();
    assert!(r.alerts("a", "owner").unwrap()[0].unread);
    r.read_alert("a", "owner", &alert.id).unwrap();
    assert!(!r.alerts("a", "owner").unwrap()[0].unread);
    assert!(r.alerts("a", "employee").unwrap()[0].unread);
    r.adjust("a", "owner", &id, "0.5", true, "Consumo").unwrap();
    assert_eq!(r.alerts("a", "owner").unwrap()[0].id, alert.id);
    r.adjust("a", "owner", &id, "1.5", false, "Recebimento")
        .unwrap();
    assert!(
        r.alerts("a", "owner").unwrap().is_empty(),
        "At exactly the threshold no warning is due"
    );
    r.adjust("a", "owner", &id, "0.001", true, "Consumo")
        .unwrap();
    let new = r.alerts("a", "owner").unwrap().remove(0);
    assert_ne!(new.id, alert.id);
    assert!(new.unread);
    assert_eq!(new.quantity, 2999);
    assert!(r.adjust("a", "owner", &id, "4", true, "Consumo").is_err());
    assert_eq!(
        r.overview("a", "owner", "").unwrap().items[0].quantity,
        2999
    );
}
#[test]
fn tenant_scope_versions_encryption_and_deletion_are_enforced() {
    let mut r = repo();
    let id = configure(&mut r, "a", draft()).unwrap();
    assert!(r.edit("b", &id).is_err());
    assert!(r.overview("b", "owner", "").unwrap().items.is_empty());
    assert!(r
        .adjust("b", "owner", &id, "1", false, "Recebimento")
        .is_err());
    assert!(r.remove("b", &id).is_err());
    assert!(r.automation("b", &id, true).is_err());
    assert!(r.claim("b", &id, false).is_err());
    let mut edited = r.edit("a", &id).unwrap();
    assert!(edited.headers_json.is_empty());
    edited.name = "Farinha integral".into();
    let mut stale = edited.clone();
    r.save("a", "owner", edited).unwrap();
    stale.name = "Farinha antiga".into();
    assert!(r.save("a", "owner", stale).is_err());
    let stored: String = r
        .connection
        .query_row(
            "SELECT supplier FROM wms_items WHERE account='a' AND id=$1",
            params![id],
            |v| v.get(0),
        )
        .unwrap();
    assert!(!stored.contains("private-test-key"));
    assert!(cipher::open(&format!("b:{id}"), &stored).is_err());
    let job = r.claim("a", &id, false).unwrap();
    assert_eq!(
        job.supplier.headers["Authorization"],
        "Bearer private-test-key"
    );
    assert!(r.claim("a", &id, false).is_err());
    assert!(r.remove("a", &id).is_err());
    r.finish("b", &job.request_id, "succeeded", Some(200))
        .unwrap();
    assert!(
        r.claim("a", &id, false).is_err(),
        "Another tenant cannot complete the request"
    );
    r.finish("a", &job.request_id, "succeeded", Some(202))
        .unwrap();
    assert_eq!(
        r.overview("a", "owner", "").unwrap().items[0].quantity,
        2000,
        "A purchase request must not fabricate a stock receipt"
    );
    r.sync_catalog("a", &[]).unwrap();
    assert!(r.alerts("a", "owner").unwrap().is_empty());
    let history = r.overview("a", "owner", "").unwrap();
    assert!(history.items.is_empty());
    assert_eq!(history.attempts.len(), 1);
    assert_eq!(history.movements.len(), 2);
}
#[test]
fn scheduler_respects_interval_switch_stock_and_uncertain_delivery() {
    let mut r = repo();
    let mut d = draft();
    d.automatic = true;
    let id = configure(&mut r, "a", d).unwrap();
    assert!(r.due().unwrap().is_empty());
    assert!(r.claim("a", &id, true).is_err());
    r.connection
        .execute(
            "UPDATE wms_items SET next_due=0 WHERE account='a' AND id=$1",
            params![id],
        )
        .unwrap();
    assert_eq!(r.due().unwrap().len(), 1);
    let job = r.claim("a", &id, true).unwrap();
    assert!(r.due().unwrap().is_empty());
    assert!(r.claim("a", &id, true).is_err());
    r.finish("a", &job.request_id, "uncertain", None).unwrap();
    assert!(!r.overview("a", "owner", "").unwrap().items[0].automatic);
    r.automation("a", &id, true).unwrap();
    assert!(r.claim("a", &id, true).is_err());
    let second = r.claim("a", &id, false).unwrap();
    r.connection
        .execute(
            "UPDATE wms_requests SET created=$2 WHERE account='a' AND id=$1",
            params![second.request_id, now() - 301],
        )
        .unwrap();
    r.recover_stale().unwrap();
    let overview = r.overview("a", "owner", "").unwrap();
    assert!(!overview.items[0].automatic);
    assert!(overview.attempts.iter().all(|a| a.status == "uncertain"));
    r.adjust("a", "owner", &id, "1", false, "Reposição")
        .unwrap();
    assert!(r.claim("a", &id, false).is_err());
}
#[test]
fn concurrent_claims_send_only_one_purchase() {
    let mut r = repo();
    let id = configure(&mut r, "a", draft()).unwrap();
    let schema: String = r
        .connection
        .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
        .unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let schema = schema.clone();
            let id = id.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut repo = Repository::open(Connection::in_schema(&schema).unwrap()).unwrap();
                barrier.wait();
                repo.claim("a", &id, false).is_ok()
            })
        })
        .collect();
    assert_eq!(
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .filter(|ok| *ok)
            .count(),
        1
    );
    assert_eq!(r.overview("a", "owner", "").unwrap().attempts.len(), 1);
}
#[test]
fn payload_is_json_and_never_executes_customer_content() {
    let mut r = repo();
    let mut d = draft();
    d.name = "Farinha \"especial\"".into();
    d.order_quantity = "1.125".into();
    let id = configure(&mut r, "a", d).unwrap();
    let job = r.claim("a", &id, false).unwrap();
    let value = payload(job.supplier.body, &job.item, "a", &job.request_id);
    assert_eq!(value["item"], "Farinha \"especial\"");
    assert_eq!(value["quantidade"], serde_json::json!(1.125));
    assert_eq!(value["item_id"], id);
    assert!(serde_json::to_string(&value).is_ok());
}

#[test]
fn queued_purchase_rechecks_live_stock_and_automatic_switch() {
    let mut r = repo();
    let mut d = draft();
    d.automatic = true;
    let id = configure(&mut r, "a", d).unwrap();
    r.connection
        .execute(
            "UPDATE wms_items SET next_due=0 WHERE account='a' AND id=$1",
            params![id],
        )
        .unwrap();
    let job = r.claim("a", &id, true).unwrap();
    assert!(r.can_dispatch("a", &id, &job.request_id).unwrap());
    assert!(!r.can_dispatch("b", &id, &job.request_id).unwrap());
    r.automation("a", &id, false).unwrap();
    assert!(!r.can_dispatch("a", &id, &job.request_id).unwrap());
    r.automation("a", &id, true).unwrap();
    assert!(r.can_dispatch("a", &id, &job.request_id).unwrap());
    r.adjust("a", "owner", &id, "1", false, "Recebimento")
        .unwrap();
    assert!(!r.can_dispatch("a", &id, &job.request_id).unwrap());
}

#[test]
fn catalog_is_the_only_product_source_and_balances_survive_refresh() {
    let mut r = repo();
    assert!(r.save("a", "owner", draft()).is_err());
    let mut source = numamatsu_catalog::items::StockProduct {
        id: id(),
        name: "Produto do catálogo".into(),
        active: true,
    };
    r.sync_catalog("a", std::slice::from_ref(&source)).unwrap();
    r.adjust(
        "a",
        "owner",
        &source.id,
        "8",
        false,
        "Contagem inicial no WMS",
    )
    .unwrap();
    let initial = r.overview("a", "owner", "").unwrap();
    assert_eq!(initial.items.len(), 1);
    assert_eq!(initial.items[0].id, source.id);
    assert_eq!(initial.items[0].quantity, 8000);
    assert_eq!(initial.movements.len(), 2);
    let mut config = r.edit("a", &source.id).unwrap();
    config.name = "Nome adulterado".into();
    config.initial_quantity = "999".into();
    config.threshold = "10".into();
    r.save("a", "owner", config).unwrap();
    assert_eq!(r.edit("a", &source.id).unwrap().name, source.name);
    assert_eq!(
        r.overview("a", "owner", "").unwrap().items[0].quantity,
        8000
    );
    r.adjust("a", "owner", &source.id, "2", true, "Consumo")
        .unwrap();
    source.name = "Nome atualizado no catálogo".into();
    r.sync_catalog("a", std::slice::from_ref(&source)).unwrap();
    let refreshed = r.overview("a", "owner", "").unwrap();
    assert_eq!(refreshed.items[0].name, source.name);
    assert_eq!(refreshed.items[0].quantity, 6000);
    assert_eq!(refreshed.movements.len(), 3);
    assert_eq!(refreshed.alerts.len(), 1);
    assert!(r.overview("b", "owner", "").unwrap().items.is_empty());
    source.active = false;
    r.sync_catalog("a", std::slice::from_ref(&source)).unwrap();
    assert!(r.alerts("a", "owner").unwrap().is_empty());
    assert!(r.claim("a", &source.id, false).is_err());
    assert!(!r.overview("a", "owner", "").unwrap().items[0].catalog_active);
    r.sync_catalog("a", &[]).unwrap();
    let removed = r.overview("a", "owner", "").unwrap();
    assert!(removed.items.is_empty());
    assert_eq!(removed.movements.len(), 3);
}

#[test]
fn legacy_independent_items_are_archived_without_losing_balances_or_history() {
    let c = numamatsu_storage::test_connection("wms_legacy").unwrap();
    c.execute_batch(
        "CREATE TABLE wms_migrations(version BIGINT PRIMARY KEY,checksum TEXT NOT NULL)",
    )
    .unwrap();
    c.execute_batch(include_str!("001.sql")).unwrap();
    c.execute(
        "INSERT INTO wms_migrations VALUES(1,$1)",
        params![numamatsu_storage::checksum(include_str!("001.sql"))],
    )
    .unwrap();
    let legacy = id();
    c.execute("INSERT INTO wms_items(account,id,name,unit,quantity,threshold,order_quantity,supplier,automatic) VALUES('a',$1,'Produto','un',5000,6000,1000,'legacy-protected',1)",params![legacy]).unwrap();
    c.execute(
        "INSERT INTO wms_movements VALUES('a',$1,$2,'owner',5000,5000,'Saldo inicial',$3)",
        params![id(), legacy, now()],
    )
    .unwrap();
    c.execute("INSERT INTO wms_requests(account,id,item_id,automatic,status,created) VALUES('a',$1,$2,1,'sending',$3)",params![id(),legacy,now()]).unwrap();
    let mut r = Repository::open(c).unwrap();
    let history = r.overview("a", "owner", "").unwrap();
    assert!(history.items.is_empty());
    assert_eq!(history.movements[0].balance, 5000);
    assert_eq!(history.attempts[0].status, "uncertain");
    let product = numamatsu_catalog::items::StockProduct {
        id: id(),
        name: "Produto".into(),
        active: true,
    };
    r.sync_catalog("a", std::slice::from_ref(&product)).unwrap();
    r.adjust(
        "a",
        "owner",
        &product.id,
        "8",
        false,
        "Contagem inicial no WMS",
    )
    .unwrap();
    let current = r.overview("a", "owner", "").unwrap();
    assert_eq!(current.items.len(), 1);
    assert_eq!(current.items[0].id, product.id);
    assert_eq!(current.items[0].quantity, 8000);
    let preserved: i64 = r
        .connection
        .query_row(
            "SELECT quantity FROM wms_items WHERE account='a' AND id=$1",
            params![legacy],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(preserved, 5000);
}

#[test]
fn legacy_catalog_balances_move_once_and_never_overwrite_wms_movements() {
    let mut r = repo();
    let existing = id();
    let new = id();
    let other = id();
    let source = numamatsu_catalog::items::StockProduct {
        id: existing.clone(),
        name: "Produto".into(),
        active: true,
    };
    r.sync_catalog("a", &[source]).unwrap();
    r.adjust("a", "owner", &existing, "1.125", false, "Recebimento WMS")
        .unwrap();
    r.connection.execute_batch("CREATE TABLE items(account TEXT NOT NULL,id TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(account,id));DELETE FROM wms_migrations WHERE version=3").unwrap();
    for (account, id, stock) in [("a", &existing, 999), ("a", &new, 7), ("b", &other, 5)] {
        let data=serde_json::json!({"id":id,"name":"Produto","kind":"product","active":true,"stock":stock}).to_string();
        r.connection
            .execute(
                "INSERT INTO items VALUES($1,$2,$3)",
                params![account, id, data],
            )
            .unwrap();
    }
    let r = Repository::open(r.connection).unwrap();
    assert_eq!(r.balances("a").unwrap()[&existing], 1125);
    assert_eq!(r.balances("a").unwrap()[&new], 7000);
    assert!(!r.balances("a").unwrap().contains_key(&other));
    assert_eq!(r.balances("b").unwrap()[&other], 5000);
    let old: bool = r
        .connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM items WHERE data::jsonb ? 'stock')",
            params![],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!old);
    let before = r.overview("a", "owner", "").unwrap().movements.len();
    let r = Repository::open(r.connection).unwrap();
    assert_eq!(
        r.overview("a", "owner", "").unwrap().movements.len(),
        before
    );
}

#[test]
fn a_newer_database_is_not_opened_by_an_older_stock_binary() {
    let r = repo();
    let schema: String = r
        .connection
        .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
        .unwrap();
    r.connection
        .execute("INSERT INTO wms_migrations VALUES(999,'future')", params![])
        .unwrap();
    assert!(Repository::open(Connection::in_schema(&schema).unwrap()).is_err());
}
