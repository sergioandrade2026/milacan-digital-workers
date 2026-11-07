use crate::{
    accounts::domain::AccountKind,
    identity::{application as identity, domain::Registration},
    memberships::{application as team, domain::MemberRole},
    plans::domain::PlanDraft,
    runtime::database::Database,
};
const PASSWORD: &str = "TestSecure123!";
#[test]
fn concurrent_registrations_cannot_share_a_document() {
    let fixture = numamatsu_storage::test_connection("core").unwrap();
    let path: String = fixture
        .query_row(
            "SELECT current_schema()::text",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    drop(Database::open(&path).unwrap());
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = ["first@example.com", "second@example.com"]
        .into_iter()
        .map(|email| {
            let path = path.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut db = Database::open(&path).unwrap();
                barrier.wait();
                identity::register(
                    &mut db,
                    Registration {
                        name: "Test Person".into(),
                        email: email.into(),
                        password: PASSWORD.into(),
                        kind: AccountKind::Individual,
                        account_name: "Test Person".into(),
                        profile: crate::test_support::profile("same document", false),
                    },
                )
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    let db = Database::open(&path).unwrap();
    let counts: (i64, i64) = db
        .connection
        .query_row(
            "SELECT (SELECT count(*) FROM core_users),(SELECT count(*) FROM core_accounts)",
            numamatsu_storage::params![],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (1, 1));
}
fn customer(db: &mut Database, email: &str) -> crate::identity::domain::Session {
    let (_, token) = identity::register(
        db,
        Registration {
            name: "Test Person".into(),
            email: email.into(),
            password: PASSWORD.into(),
            kind: AccountKind::Individual,
            account_name: "Test Person".into(),
            profile: crate::test_support::profile(email, false),
        },
    )
    .unwrap()
    .unwrap();
    identity::confirm(db, &token).unwrap();
    let token = identity::login(db, email, PASSWORD).unwrap();
    identity::session(db, &token).unwrap()
}
#[test]
fn concurrent_invitation_acceptances_cannot_exceed_plan_quota() {
    let fixture = numamatsu_storage::test_connection("core").unwrap();
    let path: String = fixture
        .query_row(
            "SELECT current_schema()::text",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    let mut db = Database::open(&path).unwrap();
    identity::provision_admin(&mut db, "admin@example.com", PASSWORD, false).unwrap();
    let token = identity::login(&mut db, "admin@example.com", PASSWORD).unwrap();
    let ad = identity::session(&db, &token).unwrap();
    let a = customer(&mut db, "a@example.com");
    let b = customer(&mut db, "b@example.com");
    let c = customer(&mut db, "c@example.com");
    db.connection
        .execute(
            "UPDATE core_accounts SET kind='organization' WHERE id=$1",
            numamatsu_storage::params![a.account_id],
        )
        .unwrap();
    crate::plans::application::save(
        &mut db,
        &ad,
        PlanDraft {
            key: "two".into(),
            name: "Two".into(),
            enabled: true,
            max_members: 2,
            max_items: 100,
            max_domains: 0,
            modules: vec![],
        },
    )
    .unwrap();
    crate::subscriptions::admin_assign(&mut db, &ad, a.account_id.as_deref().unwrap(), "two")
        .unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut handles = Vec::new();
    for recipient in [b, c] {
        let invitation =
            team::invite(&mut db, &a, &recipient.user.id, MemberRole::Viewer, vec![]).unwrap();
        let path = path.clone();
        let barrier = barrier.clone();
        handles.push(std::thread::spawn(move || {
            let mut db = Database::open(&path).unwrap();
            barrier.wait();
            team::respond(&mut db, &recipient, &invitation, true)
        }));
    }
    let outcomes = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(team::list(&db, &a).unwrap().len(), 2);
}
#[test]
fn persisted_data_reopens_and_changed_migration_history_is_rejected() {
    let fixture = numamatsu_storage::test_connection("core").unwrap();
    let path: String = fixture
        .query_row(
            "SELECT current_schema()::text",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    let mut db = Database::open(&path).unwrap();
    let a = customer(&mut db, "a@example.com");
    let id = a.user.id.clone();
    drop(db);
    let db = Database::open(&path).unwrap();
    assert_eq!(
        crate::identity::infrastructure::repository::by_id(&db.connection, &id)
            .unwrap()
            .unwrap()
            .email,
        "a@example.com"
    );
    db.connection
        .execute(
            "UPDATE core_migrations SET checksum='tampered' WHERE feature='identity'",
            numamatsu_storage::params![],
        )
        .unwrap();
    drop(db);
    assert!(Database::open(&path).is_err());
}
#[test]
fn delegated_team_access_cannot_grant_unowned_permissions() {
    let mut db = Database::memory();
    let mut actor = customer(&mut db, "a@example.com");
    actor.permissions = vec![numamatsu_contracts::access::Permission::TeamManage];
    assert!(
        team::add(&mut db, &actor, "b@example.com", MemberRole::Manager)
            .unwrap_err()
            .contains("delegar")
    );
    assert!(team::update(
        &mut db,
        &actor,
        "other",
        MemberRole::Editor,
        vec![numamatsu_contracts::access::Permission::PlansManage]
    )
    .unwrap_err()
    .contains("delegar"));
}

#[test]
fn concurrent_password_reset_link_consumption_succeeds_only_once() {
    let fixture = numamatsu_storage::test_connection("reset_once").unwrap();
    let schema: String = fixture
        .query_row(
            "SELECT current_schema()::text",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    let mut db = Database::open(&schema).unwrap();
    identity::provision_admin(&mut db, "secure-admin@example.com", PASSWORD, false).unwrap();
    let (_, token) = identity::recovery(&mut db, "secure-admin@example.com")
        .unwrap()
        .unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = ["NewPassword123!", "OtherPassword123!"]
        .into_iter()
        .map(|password| {
            let schema = schema.clone();
            let token = token.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut db = Database::open(&schema).unwrap();
                barrier.wait();
                identity::reset(&mut db, &token, password)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(identity::reset(&mut db, &token, "ThirdPassword123!").is_err());
}

#[test]
fn administrative_reset_revokes_recovery_links_and_step_up_requires_the_current_password() {
    let mut db = Database::memory();
    identity::provision_admin(&mut db, "secure-admin@example.com", PASSWORD, false).unwrap();
    let session = identity::login(&mut db, "secure-admin@example.com", PASSWORD).unwrap();
    let (_, recovery) = identity::recovery(&mut db, "secure-admin@example.com")
        .unwrap()
        .unwrap();
    assert!(
        crate::identity::infrastructure::use_cases::reauthenticate(&mut db, &session, "wrong")
            .is_err()
    );
    assert!(crate::identity::infrastructure::use_cases::reauthenticate(
        &mut db, &session, PASSWORD
    )
    .is_ok());
    identity::provision_admin(&mut db, "secure-admin@example.com", "NewPassword123!", true)
        .unwrap();
    assert!(identity::reset(&mut db, &recovery, "HijackPassword123!").is_err());
    assert!(crate::identity::infrastructure::use_cases::reauthenticate(
        &mut db, &session, PASSWORD
    )
    .is_err());
}
