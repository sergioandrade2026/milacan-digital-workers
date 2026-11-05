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
#[test]
fn stock_alerts_are_strict_deduplicated_per_episode_and_per_user() {
    let mut r = repo();
    let id = r.save("a", "owner", draft()).unwrap();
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
    let id = r.save("a", "owner", draft()).unwrap();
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
    r.remove("a", &id).unwrap();
    assert!(r.alerts("a", "owner").unwrap().is_empty());
    let history = r.overview("a", "owner", "").unwrap();
    assert!(history.items.is_empty());
    assert_eq!(history.attempts.len(), 1);
    assert_eq!(history.movements.len(), 1);
}
#[test]
fn scheduler_respects_interval_switch_stock_and_uncertain_delivery() {
    let mut r = repo();
    let mut d = draft();
    d.automatic = true;
    let id = r.save("a", "owner", d).unwrap();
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
    let id = r.save("a", "owner", draft()).unwrap();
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
    let id = r.save("a", "owner", d).unwrap();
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
    let id = r.save("a", "owner", d).unwrap();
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
