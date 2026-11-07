use crate::{
    accounts::domain::{AccountKind, Profile},
    identity::{application as identity, domain::Registration},
    memberships::{application as team, domain::MemberRole},
    module_access::application as modules,
    plans::{application as plans, domain::PlanDraft},
    runtime::database::Database,
};
use numamatsu_contracts::{access::Permission, modules::ModuleManifest};
use numamatsu_storage::params;
const PASSWORD: &str = "TestSecure123!";

#[test]
fn password_policy_and_registration_validation() {
    use crate::identity::domain::password;
    for valid in ["Abc123!x", "A12345678901234!", "A1234567890123456!"] {
        assert!(password(valid).is_ok());
    }
    for invalid in ["Ab1!", "abcdef1!", "ABCdefgh!", "Abc12345", "Abc12 !x"] {
        assert!(password(invalid).is_err(), "{invalid}");
    }
    assert!(password(&format!("A1!{}", "x".repeat(126))).is_err());
    let valid = Registration {
        name: "Alice Silva".into(),
        email: "alice@example.com".into(),
        password: PASSWORD.into(),
        account_name: "Alice Silva".into(),
        kind: AccountKind::Individual,
        profile: crate::test_support::profile("validation", false),
    };
    assert!(valid.clone().validate().is_ok());
    let mut organization = valid.clone();
    organization.kind = AccountKind::Organization;
    organization.account_name = "Empresa Horizonte".into();
    organization.profile = crate::test_support::profile("organization-validation", true);
    organization.profile.responsible.clear();
    let organization = organization.validate().unwrap();
    assert_eq!(organization.profile.responsible, organization.name);
    let mut numeric_name = valid.clone();
    numeric_name.name = "Alice 123".into();
    assert!(numeric_name.validate().is_err());
    for key in [
        "document",
        "phone",
        "country",
        "postal_code",
        "street",
        "number",
        "district",
        "city",
        "region",
    ] {
        let mut missing = valid.clone();
        match key {
            "document" => missing.profile.document.clear(),
            "phone" => missing.profile.phone.clear(),
            "country" => missing.profile.country.clear(),
            "postal_code" => missing.profile.postal_code.clear(),
            "street" => missing.profile.street.clear(),
            "number" => missing.profile.number.clear(),
            "district" => missing.profile.district.clear(),
            "city" => missing.profile.city.clear(),
            _ => missing.profile.region.clear(),
        }
        assert!(missing.validate().is_err(), "{key}");
    }
    let mut bad = valid.clone();
    bad.profile.phone = "abc11999999999".into();
    assert!(bad.validate().is_err());
    let mut bad = valid.clone();
    bad.profile.number = "abc".into();
    assert!(bad.validate().is_err());
    let mut bad = valid;
    bad.profile.city = "City 1".into();
    assert!(bad.validate().is_err());
}

#[test]
fn generated_username_and_password_change_preserve_only_current_session() {
    let mut db = db();
    let (old, s) = customer(&mut db, "alice@example.com");
    let other = identity::login(&mut db, "alice@example.com", PASSWORD).unwrap();
    assert_eq!(s.user.id.len(), 32);
    assert!(!s.user.id.contains(' '));
    let by_id = identity::login(&mut db, &s.user.id, PASSWORD).unwrap();
    let new = crate::identity::infrastructure::use_cases::update_identity(
        &mut db,
        &s,
        "Alice Silva",
        "alice@example.com",
        PASSWORD,
        "NewSecure123!",
        &old,
    )
    .unwrap();
    assert!(identity::session(&db, &old).is_err());
    assert!(identity::session(&db, &other).is_err());
    assert!(identity::session(&db, &by_id).is_err());
    assert_eq!(identity::session(&db, &new).unwrap().user.id, s.user.id);
    assert!(identity::login(&mut db, "alice@example.com", PASSWORD).is_err());
    assert!(identity::login(&mut db, &s.user.id, "NewSecure123!").is_ok());
    identity::logout(&mut db, &new).unwrap();
    assert!(identity::session(&db, &new).is_err());
}

#[test]
fn unique_documents_are_atomic_and_profile_failures_do_not_lose_data() {
    let mut db = db();
    let (_, a) = customer(&mut db, "alice@example.com");
    let (_, b) = customer(&mut db, "bob@example.com");
    let original = crate::accounts::application::get(&db, &b).unwrap();
    let mut changed = original.clone();
    changed.document = crate::accounts::application::get(&db, &a).unwrap().document;
    assert!(crate::accounts::application::update(&mut db, &b, changed).is_err());
    assert_eq!(
        crate::accounts::application::get(&db, &b).unwrap(),
        original
    );
    let reg = Registration {
        name: "Another Person".into(),
        email: "other@example.com".into(),
        password: PASSWORD.into(),
        kind: AccountKind::Individual,
        account_name: "Another Person".into(),
        profile: crate::accounts::application::get(&db, &a).unwrap(),
    };
    assert!(identity::register(&mut db, reg).is_err());
    let count: i64 = db
        .connection
        .query_row(
            "SELECT count(*) FROM core_users",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    assert!(db.connection.execute("UPDATE core_accounts SET document=(SELECT document FROM core_accounts WHERE id=$1) WHERE id=$2",params![a.account_id,b.account_id]).is_err());
}
fn db() -> Database {
    let mut db = Database::memory();
    crate::module_registry::register(
        &mut db,
        &[
            numamatsu_commercial_attendant::registration::manifest(),
            ModuleManifest {
                key: "portfolio".into(),
                name: "Portfolio".into(),
                description: "Test".into(),
                version: "1".into(),
                available: true,
            },
            ModuleManifest {
                key: "wms".into(),
                name: "WMS".into(),
                description: "Test".into(),
                version: "1".into(),
                available: false,
            },
        ],
    )
    .unwrap();
    // Reserved tiers are enabled only in this isolated fixture to exercise upgrades.
    db.connection
        .execute(
            "UPDATE core_plans SET enabled=1,published=1 WHERE key='pro'",
            numamatsu_storage::params![],
        )
        .unwrap();
    db
}
fn customer(db: &mut Database, email: &str) -> (String, crate::identity::domain::Session) {
    let (_, verify) = identity::register(
        db,
        Registration {
            name: "Test".into(),
            email: email.into(),
            password: PASSWORD.into(),
            kind: AccountKind::Individual,
            account_name: "Test Person".into(),
            profile: crate::test_support::profile(email, false),
        },
    )
    .unwrap()
    .unwrap();
    assert!(identity::login(db, email, PASSWORD).is_err());
    identity::confirm(db, &verify).unwrap();
    let token = identity::login(db, email, PASSWORD).unwrap();
    let s = identity::session(db, &token).unwrap();
    (token, s)
}
fn admin(db: &mut Database) -> crate::identity::domain::Session {
    identity::provision_admin(db, "admin@example.com", PASSWORD, false).unwrap();
    let token = identity::login(db, "admin@example.com", PASSWORD).unwrap();
    identity::session(db, &token).unwrap()
}
#[test]
fn identity_confirmation_reset_rotation_and_hashes() {
    let mut db = db();
    let (token, s) = customer(&mut db, "alice@example.com");
    assert!(!s.user.platform_admin);
    assert_eq!(s.role, Some(MemberRole::Owner));
    let (_, reset) = identity::recovery(&mut db, "alice@example.com")
        .unwrap()
        .unwrap();
    identity::reset(&mut db, &reset, "NewSecure123!").unwrap();
    assert!(identity::session(&db, &token).is_err());
    assert!(identity::reset(&mut db, &reset, PASSWORD).is_err());
    assert!(identity::login(&mut db, "alice@example.com", PASSWORD).is_err());
    assert!(identity::login(&mut db, "alice@example.com", "NewSecure123!").is_ok());
    let hash: String = db
        .connection
        .query_row(
            "SELECT password_hash FROM core_users WHERE id=$1",
            numamatsu_storage::params![s.user.id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    let plaintext: i64 = db
        .connection
        .query_row(
            "SELECT count(*) FROM core_sessions WHERE token_hash=$1",
            numamatsu_storage::params![token],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(plaintext, 0);
}
#[test]
fn confirmation_and_reset_tokens_expire_and_are_single_use() {
    let mut db = db();
    let (_, v) = identity::register(
        &mut db,
        Registration {
            name: "Test".into(),
            email: "expiry@example.com".into(),
            password: PASSWORD.into(),
            kind: AccountKind::Organization,
            account_name: "Org".into(),
            profile: crate::test_support::profile("expiry", true),
        },
    )
    .unwrap()
    .unwrap();
    db.connection
        .execute(
            "UPDATE core_tokens SET expires_at=0",
            numamatsu_storage::params![],
        )
        .unwrap();
    assert!(identity::confirm(&mut db, &v).is_err());
    db.connection
        .execute(
            "UPDATE core_tokens SET expires_at=(extract(epoch from now())::bigint)+60",
            numamatsu_storage::params![],
        )
        .unwrap();
    identity::confirm(&mut db, &v).unwrap();
    assert!(identity::confirm(&mut db, &v).is_err());
}
#[test]
fn isolation_and_customer_cannot_escalate() {
    let mut db = db();
    let (ta, a) = customer(&mut db, "a@example.com");
    let (_, b) = customer(&mut db, "b@example.com");
    assert!(identity::switch_account(&mut db, &ta, b.account_id.as_deref().unwrap()).is_err());
    assert!(crate::administration::application::users(&db, &a, "", 0).is_err());
    assert!(crate::subscriptions::admin_assign(
        &mut db,
        &a,
        b.account_id.as_deref().unwrap(),
        "ultimate"
    )
    .is_err());
    assert!(modules::global_toggle(&mut db, &a, "portfolio", false).is_err());
    assert!(plans::save(&mut db, &a, PlanDraft::default()).is_err());
    let p = Profile {
        name: "Only A".into(),
        ..crate::accounts::application::get(&db, &a).unwrap()
    };
    crate::accounts::application::update(&mut db, &a, p).unwrap();
    assert_ne!(
        crate::accounts::application::get(&db, &b).unwrap().name,
        "Only A"
    );
    assert!(team::remove(&mut db, &a, &b.user.id).is_err());
}
#[test]
fn plan_is_unique_versioned_and_downgrade_preserves_usage() {
    let mut db = db();
    let ad = admin(&mut db);
    let (_, a) = customer(&mut db, "a@example.com");
    let id = a.account_id.as_deref().unwrap();
    crate::subscriptions::admin_assign(&mut db, &ad, id, "pro").unwrap();
    let previous = crate::subscriptions::get(&db, id).unwrap();
    let historical:Vec<String>=db.connection.prepare("SELECT module_key FROM core_plan_modules WHERE plan_key='pro' AND version=$1 ORDER BY module_key").unwrap().query_map(params![previous.plan.version],|r|r.get(0)).unwrap().collect::<Result<_,_>>().unwrap();
    let draft = PlanDraft {
        key: "pro".into(),
        name: "Pro".into(),
        enabled: true,
        max_members: 2,
        max_items: 200,
        max_domains: 0,
        modules: vec!["portfolio".into()],
    };
    plans::save(&mut db, &ad, draft).unwrap();
    let preserved:Vec<String>=db.connection.prepare("SELECT module_key FROM core_plan_modules WHERE plan_key='pro' AND version=$1 ORDER BY module_key").unwrap().query_map(params![previous.plan.version],|r|r.get(0)).unwrap().collect::<Result<_,_>>().unwrap();
    assert_eq!(historical, preserved);
    let current = crate::subscriptions::get(&db, id).unwrap();
    assert_eq!(current.plan.max_members, 2);
    assert_eq!(current.plan.max_items, 200);
    assert!(current.plan.version > previous.plan.version);
    // An account saved by an older release must also resolve current conditions on read.
    db.connection
        .execute(
            "UPDATE core_subscriptions SET plan_version=$1 WHERE account_id=$2",
            params![previous.plan.version, id],
        )
        .unwrap();
    assert_eq!(crate::subscriptions::get(&db, id).unwrap(), current);
    modules::toggle(&mut db, &a, "portfolio", true).unwrap();
    let mut checked_limit = false;
    crate::module_registry::catalog_mutation(&mut db, &a, |_, limit, _| {
        assert_eq!(limit, 200);
        checked_limit = true;
        Ok(((), 0, 0))
    })
    .unwrap();
    assert!(checked_limit);
    assert_eq!(
        plans::list(&db)
            .unwrap()
            .iter()
            .find(|p| p.key == "pro")
            .unwrap()
            .version,
        2
    );
    db.connection
        .execute(
            "UPDATE core_usage SET items=500 WHERE account_id=$1",
            numamatsu_storage::params![id],
        )
        .unwrap();
    assert!(crate::subscriptions::admin_assign(&mut db, &ad, id, "basic").is_err());
    assert_eq!(crate::subscriptions::get(&db, id).unwrap().plan.key, "pro");
    assert_eq!(
        db.connection
            .query_row(
                "SELECT count(*) FROM core_subscriptions WHERE account_id=$1",
                numamatsu_storage::params![id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
}
#[test]
fn module_access_checks_implementation_global_entitlement_permission_and_toggle() {
    let mut db = db();
    let ad = admin(&mut db);
    let (_, a) = customer(&mut db, "a@example.com");
    assert!(modules::require(&db, &a, "portfolio").is_err());
    modules::toggle(&mut db, &a, "portfolio", true).unwrap();
    assert!(modules::require(&db, &a, "portfolio").is_ok());
    assert!(modules::toggle(&mut db, &a, "wms", true).is_err());
    modules::global_toggle(&mut db, &ad, "portfolio", false).unwrap();
    assert!(modules::require(&db, &a, "portfolio").is_err());
    modules::global_toggle(&mut db, &ad, "portfolio", true).unwrap();
    let mut reduced = a.clone();
    reduced.permissions.clear();
    assert!(modules::require(&db, &reduced, "portfolio").is_err());
    assert!(modules::toggle(&mut db, &reduced, "portfolio", false).is_err());
    let draft = PlanDraft {
        key: "empty".into(),
        name: "Empty".into(),
        enabled: true,
        max_members: 1,
        max_items: 100,
        max_domains: 0,
        modules: vec![],
    };
    plans::save(&mut db, &ad, draft).unwrap();
    crate::subscriptions::admin_assign(&mut db, &ad, a.account_id.as_deref().unwrap(), "empty")
        .unwrap();
    assert!(modules::require(&db, &a, "portfolio").is_err());
    assert!(
        !modules::list(&db, &a)
            .unwrap()
            .iter()
            .find(|m| m.manifest.key == "portfolio")
            .unwrap()
            .enabled
    );
}
#[test]
fn team_limits_owner_protection_and_immediate_revocation() {
    let mut db = db();
    let ad = admin(&mut db);
    let (_, a) = customer(&mut db, "a@example.com");
    db.connection
        .execute(
            "UPDATE core_accounts SET kind='organization' WHERE id=$1",
            params![a.account_id],
        )
        .unwrap();
    let (bt, b) = customer(&mut db, "b@example.com");
    assert!(team::add(&mut db, &a, &b.user.id, MemberRole::Editor).is_err());
    crate::subscriptions::admin_assign(&mut db, &ad, a.account_id.as_deref().unwrap(), "pro")
        .unwrap();
    team::add(&mut db, &a, &b.user.id, MemberRole::Viewer).unwrap();
    let invitation = team::received(&db, &b).unwrap().remove(0);
    team::respond(&mut db, &b, &invitation.id, true).unwrap();
    identity::switch_account(&mut db, &bt, a.account_id.as_deref().unwrap()).unwrap();
    let reader = identity::session(&db, &bt).unwrap();
    assert!(crate::accounts::application::update(
        &mut db,
        &reader,
        Profile {
            name: "Attack".into(),
            ..Default::default()
        }
    )
    .is_err());
    assert!(team::remove(&mut db, &a, &a.user.id).is_err());
    team::update(
        &mut db,
        &a,
        &b.user.id,
        MemberRole::Editor,
        vec![Permission::PortfolioUse],
    )
    .unwrap();
    assert!(identity::session(&db, &bt).is_err());
    let bt = identity::login(&mut db, "b@example.com", PASSWORD).unwrap();
    identity::switch_account(&mut db, &bt, a.account_id.as_deref().unwrap()).unwrap();
    assert_eq!(
        identity::session(&db, &bt).unwrap().permissions,
        vec![Permission::PortfolioUse]
    );
    team::remove(&mut db, &a, &b.user.id).unwrap();
    assert!(identity::session(&db, &bt).is_err());
}
#[test]
fn platform_admin_and_account_suspension_fail_closed() {
    let mut db = db();
    let ad = admin(&mut db);
    assert!(
        crate::administration::application::user_state(&mut db, &ad, &ad.user.id, false, true)
            .is_err()
    );
    let (token, a) = customer(&mut db, "a@example.com");
    assert!(
        crate::administration::application::user_state(&mut db, &ad, &a.user.id, false, true)
            .is_err()
    );
    crate::administration::application::account_state(
        &mut db,
        &ad,
        a.account_id.as_deref().unwrap(),
        false,
    )
    .unwrap();
    assert!(identity::session(&db, &token).is_err());
    crate::administration::application::user_state(&mut db, &ad, &a.user.id, false, true).unwrap();
    assert!(crate::administration::application::account_state(
        &mut db,
        &ad,
        a.account_id.as_deref().unwrap(),
        true
    )
    .is_err());
}
#[test]
fn invalid_inputs_duplicates_sql_payload_and_login_without_timed_lockout() {
    let mut db = db();
    let (_, a) = customer(&mut db, "a@example.com");
    let count: i64 = db
        .connection
        .query_row(
            "SELECT count(*) FROM core_accounts",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .unwrap();
    let result = identity::register(
        &mut db,
        Registration {
            name: "Test".into(),
            email: "A@example.com".into(),
            password: PASSWORD.into(),
            kind: AccountKind::Individual,
            account_name: "Second".into(),
            profile: crate::test_support::profile("duplicate", false),
        },
    );
    assert!(result.is_err());
    assert_eq!(
        count,
        db.connection
            .query_row(
                "SELECT count(*) FROM core_accounts",
                numamatsu_storage::params![],
                |r| r.get::<_, i64>(0)
            )
            .unwrap()
    );
    assert!(crate::accounts::application::update(
        &mut db,
        &a,
        Profile {
            name: "Test".into(),
            document: "11111111111".into(),
            ..Default::default()
        }
    )
    .is_err());
    assert!(crate::identity::domain::email("x' OR 1=1 --").is_err());
    assert!(crate::identity::domain::password("short").is_err());
    for _ in 0..6 {
        assert!(identity::login(&mut db, "a@example.com", "WrongPassword1!")
            .unwrap_err()
            .contains("E-mail ou senha inválidos"));
    }
    // Previously persisted lockouts must not stop a correct login after deployment.
    for key in ["login:global", "login:a@example.com"] {
        db.connection.execute("INSERT INTO core_attempts(key,count,window_start) VALUES($1,1000,$2) ON CONFLICT(key) DO UPDATE SET count=1000,window_start=excluded.window_start", params![key,crate::runtime::clock::now()]).unwrap();
    }
    assert!(identity::login(&mut db, "a@example.com", PASSWORD).is_ok());
    let foreign = db.connection.execute(
        "INSERT INTO core_members VALUES($1,$2,'owner')",
        params![a.user.id, "not-an-account"],
    );
    assert!(foreign.is_err());
}

#[test]
fn commercial_attendant_basic_controls_are_isolated_and_respect_admin_availability() {
    const KEY: &str = "commercial-attendant";
    let mut db = db();
    let ad = admin(&mut db);
    let (_, a) = customer(&mut db, "attendant-a@example.com");
    let (_, b) = customer(&mut db, "attendant-b@example.com");
    let state = |db: &Database, session: &crate::identity::domain::Session| {
        modules::list(db, session)
            .unwrap()
            .into_iter()
            .find(|m| m.manifest.key == KEY)
            .unwrap()
    };
    let initial = state(&db, &a);
    assert_eq!(initial.manifest.name, "Atendente Comercial");
    assert!(initial.manifest.available && initial.globally_enabled && initial.entitled);
    assert!(!initial.enabled);
    assert!(plans::list(&db)
        .unwrap()
        .iter()
        .find(|p| p.key == "basic")
        .unwrap()
        .modules
        .contains(&KEY.to_owned()));
    assert!(state(&db, &ad).globally_enabled);
    assert!(modules::global_toggle(&mut db, &a, KEY, false).is_err());
    let mut restricted = a.clone();
    restricted.permissions.clear();
    assert!(modules::toggle(&mut db, &restricted, KEY, true).is_err());

    modules::toggle(&mut db, &a, KEY, true).unwrap();
    assert!(state(&db, &a).usable());
    assert!(!state(&db, &b).enabled);
    modules::toggle(&mut db, &a, KEY, false).unwrap();
    assert!(!state(&db, &a).enabled);
    modules::toggle(&mut db, &a, KEY, true).unwrap();
    modules::global_toggle(&mut db, &ad, KEY, false).unwrap();
    assert!(!state(&db, &a).enabled);
    assert!(!state(&db, &ad).globally_enabled);
    assert!(modules::toggle(&mut db, &a, KEY, true).is_err());
    crate::module_registry::register(
        &mut db,
        &[numamatsu_commercial_attendant::registration::manifest()],
    )
    .unwrap();
    assert!(!state(&db, &ad).globally_enabled);
    modules::global_toggle(&mut db, &ad, KEY, true).unwrap();
    assert!(!state(&db, &a).enabled);
    modules::toggle(&mut db, &a, KEY, true).unwrap();
    assert!(state(&db, &a).usable());

    // Availability alone must not grant access to accounts on another plan.
    crate::subscriptions::admin_assign(&mut db, &ad, b.account_id.as_deref().unwrap(), "pro")
        .unwrap();
    assert!(!state(&db, &b).entitled);
    assert!(modules::toggle(&mut db, &b, KEY, true).is_err());
}

#[test]
fn commercial_attendant_migration_upgrades_existing_basic_versions_without_changing_limits() {
    const KEY: &str = "commercial-attendant";
    let mut db = db();
    // Model a database from before the additive migration, with a customized Basic version.
    db.connection
        .execute_batch(
            "DELETE FROM core_plan_modules WHERE module_key='commercial-attendant';
             DELETE FROM core_migrations WHERE feature='plans' AND version=3;
             INSERT INTO core_plan_versions VALUES('basic',2,3,250,1);
             INSERT INTO core_plan_modules VALUES('basic',2,'portfolio');",
        )
        .unwrap();
    let (_, a) = customer(&mut db, "existing-basic@example.com");
    let previous = crate::subscriptions::get(&db, a.account_id.as_deref().unwrap()).unwrap();
    let schema: String = db
        .connection
        .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
        .unwrap();
    drop(db);
    let db = Database::open(&schema).unwrap();
    let upgraded = crate::subscriptions::get(&db, a.account_id.as_deref().unwrap()).unwrap();
    assert_eq!(upgraded.plan.version, previous.plan.version);
    assert_eq!(upgraded.plan.max_members, 3);
    assert_eq!(upgraded.plan.max_items, 250);
    assert_eq!(upgraded.plan.max_domains, 1);
    assert_eq!(upgraded.updated_at, previous.updated_at);
    for version in [1, 2] {
        let plan =
            crate::plans::infrastructure::get(&db.connection, "basic", Some(version)).unwrap();
        assert!(plan.modules.contains(&KEY.to_owned()));
        assert!(plan.modules.contains(&"portfolio".to_owned()));
    }
    assert!(modules::list(&db, &a)
        .unwrap()
        .iter()
        .any(|m| m.manifest.key == KEY && m.entitled && !m.enabled));
    // Subsequent startups must respect later administrator edits to the plan.
    db.connection
        .execute(
            "DELETE FROM core_plan_modules WHERE module_key=$1",
            params![KEY],
        )
        .unwrap();
    drop(db);
    let db = Database::open(&schema).unwrap();
    assert!(
        !crate::plans::infrastructure::get(&db.connection, "basic", None)
            .unwrap()
            .modules
            .contains(&KEY.to_owned())
    );
}

#[test]
fn initial_admin_requires_a_strong_password_and_is_never_reset_on_restart() {
    use crate::identity::infrastructure::use_cases::{bootstrap_initial_admin, update_identity};
    let mut db = db();
    bootstrap_initial_admin(&mut db).unwrap();
    let token = identity::login(&mut db, "admin", "admin").unwrap();
    let s = identity::session(&db, &token).unwrap();
    assert!(s.user.platform_admin && s.user.must_change_password);
    assert!(crate::authorization::application::admin(&s).is_err());
    assert!(crate::administration::application::users(&db, &s, "", 0).is_err());
    bootstrap_initial_admin(&mut db).unwrap();
    assert!(identity::session(&db, &token).is_ok());
    // A recovery reset may leave a temporary password while still requiring setup.
    use crate::identity::ports::Secrets;
    let temporary = "Temporary123!";
    let hash = crate::identity::infrastructure::secrets::ArgonSecrets
        .hash(temporary)
        .unwrap();
    db.connection
        .execute(
            "UPDATE core_users SET password_hash=$1 WHERE id=$2",
            params![hash, s.user.id],
        )
        .unwrap();
    for weak in ["", "admin"] {
        assert!(update_identity(
            &mut db,
            &s,
            &s.user.name,
            &s.user.email,
            temporary,
            weak,
            &token
        )
        .is_err());
    }
    let other = identity::login(&mut db, "admin", temporary).unwrap();
    let next = update_identity(
        &mut db,
        &s,
        &s.user.name,
        &s.user.email,
        temporary,
        PASSWORD,
        &token,
    )
    .unwrap();
    assert!(identity::session(&db, &token).is_err());
    assert!(identity::session(&db, &other).is_err());
    let initialized = identity::session(&db, &next).unwrap();
    assert!(!initialized.user.must_change_password);
    assert!(crate::authorization::application::admin(&initialized).is_ok());
    bootstrap_initial_admin(&mut db).unwrap();
    assert!(identity::session(&db, &next).is_ok());
    assert!(identity::login(&mut db, "admin", "admin").is_err());
    assert!(identity::login(&mut db, "admin", PASSWORD).is_ok());
    let count: i64 = db
        .connection
        .query_row(
            "SELECT count(*) FROM core_users WHERE platform_admin=1",
            params![],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn initial_admin_does_not_replace_an_existing_or_disabled_administrator() {
    let mut db = db();
    let ad = admin(&mut db);
    for active in [true, false] {
        db.connection
            .execute(
                "UPDATE core_users SET active=$1 WHERE id=$2",
                params![active, ad.user.id],
            )
            .unwrap();
        crate::identity::infrastructure::use_cases::bootstrap_initial_admin(&mut db).unwrap();
        let count: i64 = db
            .connection
            .query_row(
                "SELECT count(*) FROM core_users WHERE email='admin@numamatsu.local'",
                params![],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        let stored =
            crate::identity::infrastructure::repository::by_id(&db.connection, &ad.user.id)
                .unwrap()
                .unwrap();
        assert_eq!(stored.active, active);
        assert!(!stored.must_change_password);
    }
}

#[test]
fn concurrent_initial_admin_bootstrap_creates_only_one_user() {
    let mut db = db();
    let schema: String = db
        .connection
        .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
        .unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let schema = schema.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut db = Database::open(&schema).unwrap();
                barrier.wait();
                crate::identity::infrastructure::use_cases::bootstrap_initial_admin(&mut db)
                    .unwrap();
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    let count: i64 = db
        .connection
        .query_row(
            "SELECT count(*) FROM core_users WHERE platform_admin=1",
            params![],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    assert!(identity::login(&mut db, "admin", "admin").is_ok());
}

fn company(db: &mut Database, email: &str) -> crate::identity::domain::Session {
    let (_, confirmation) = identity::register(
        db,
        Registration {
            name: "Responsável Empresa".into(),
            email: email.into(),
            password: PASSWORD.into(),
            kind: AccountKind::Organization,
            account_name: "Empresa de testes".into(),
            profile: crate::test_support::profile(email, true),
        },
    )
    .unwrap()
    .unwrap();
    identity::confirm(db, &confirmation).unwrap();
    let token = identity::login(db, email, PASSWORD).unwrap();
    identity::session(db, &token).unwrap()
}
#[test]
fn invitations_require_consent_and_scope_permissions_to_the_company() {
    let mut db = db();
    let ad = admin(&mut db);
    let owner = company(&mut db, "empresa@example.com");
    let (token, person) = customer(&mut db, "pessoa@example.com");
    let (_, other) = customer(&mut db, "outro@example.com");
    let account = owner.account_id.as_deref().unwrap();
    crate::subscriptions::admin_assign(&mut db, &ad, account, "pro").unwrap();
    let invitation = team::invite(
        &mut db,
        &owner,
        &person.user.id,
        MemberRole::Editor,
        vec![Permission::PortfolioUse],
    )
    .unwrap();
    assert_eq!(team::list(&db, &owner).unwrap().len(), 1);
    assert!(identity::switch_account(&mut db, &token, account).is_err());
    assert!(team::respond(&mut db, &other, &invitation, true).is_err());
    assert!(team::received(&db, &other).unwrap().is_empty());
    assert_eq!(
        team::received(&db, &person).unwrap()[0].company,
        "Empresa de testes"
    );
    assert!(team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).is_err());
    team::respond(&mut db, &person, &invitation, true).unwrap();
    assert!(team::respond(&mut db, &person, &invitation, true).is_err());
    assert_eq!(team::list(&db, &owner).unwrap().len(), 2);
    identity::switch_account(&mut db, &token, account).unwrap();
    let member = identity::session(&db, &token).unwrap();
    assert_eq!(member.permissions, vec![Permission::PortfolioUse]);
    assert_eq!(member.accounts.len(), 2);
    assert!(team::invite(&mut db, &member, &other.user.id, MemberRole::Viewer, vec![]).is_err());
    assert!(team::update(
        &mut db,
        &member,
        &owner.user.id,
        MemberRole::Manager,
        vec![]
    )
    .is_err());
    identity::switch_account(&mut db, &token, person.account_id.as_deref().unwrap()).unwrap();
    assert!(identity::session(&db, &token)
        .unwrap()
        .permissions
        .contains(&Permission::PlansManage));
    team::remove(&mut db, &owner, &person.user.id).unwrap();
    assert!(
        identity::session(&db, &token).is_ok(),
        "Revogar a empresa não encerra a sessão individual"
    );
    assert!(identity::switch_account(&mut db, &token, account).is_err());
}
#[test]
fn invitations_can_be_declined_cancelled_expired_and_rechecked_against_capacity() {
    let mut db = db();
    let ad = admin(&mut db);
    let owner = company(&mut db, "empresa2@example.com");
    let (_, person) = customer(&mut db, "pessoa2@example.com");
    let account = owner.account_id.as_deref().unwrap();
    assert!(
        team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).is_err(),
        "Basic inclui apenas o proprietário"
    );
    crate::subscriptions::admin_assign(&mut db, &ad, account, "pro").unwrap();
    let invite =
        team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).unwrap();
    team::respond(&mut db, &person, &invite, false).unwrap();
    assert_eq!(team::list(&db, &owner).unwrap().len(), 1);
    let invite =
        team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).unwrap();
    team::cancel(&mut db, &owner, &invite).unwrap();
    assert!(team::respond(&mut db, &person, &invite, true).is_err());
    let invite =
        team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).unwrap();
    db.connection
        .execute(
            "UPDATE core_team_invitations SET expires_at=0 WHERE id=$1",
            params![invite],
        )
        .unwrap();
    assert!(team::respond(&mut db, &person, &invite, true).is_err());
    let invite =
        team::invite(&mut db, &owner, &person.user.id, MemberRole::Viewer, vec![]).unwrap();
    plans::save(
        &mut db,
        &ad,
        PlanDraft {
            key: "pro".into(),
            name: "Pro".into(),
            enabled: true,
            max_members: 1,
            max_items: 50,
            max_domains: 0,
            modules: vec!["portfolio".into()],
        },
    )
    .unwrap();
    db.connection
        .execute(
            "UPDATE core_subscriptions SET plan_version=1 WHERE account_id=$1",
            params![account],
        )
        .unwrap();
    assert_eq!(
        crate::subscriptions::get(&db, account)
            .unwrap()
            .plan
            .max_members,
        1
    );

    assert!(team::respond(&mut db, &person, &invite, true)
        .unwrap_err()
        .contains("Limite máximo"));
    assert_eq!(team::list(&db, &owner).unwrap().len(), 1);
    assert!(
        team::invite(&mut db, &person, &owner.user.id, MemberRole::Viewer, vec![]).is_err(),
        "Conta individual não gerencia equipes"
    );
}
#[test]
fn administrative_save_is_atomic_and_preserves_contract_when_only_status_changes() {
    let mut db = db();
    let ad = admin(&mut db);
    let owner = company(&mut db, "empresa3@example.com");
    let account = owner.account_id.as_deref().unwrap();
    crate::subscriptions::admin_assign(&mut db, &ad, account, "pro").unwrap();
    db.connection
        .execute(
            "UPDATE core_usage SET items=500 WHERE account_id=$1",
            params![account],
        )
        .unwrap();
    assert!(
        crate::administration::infrastructure::use_cases::save_account_settings(
            &mut db, &ad, account, "basic", false
        )
        .is_err()
    );
    assert_eq!(
        crate::subscriptions::get(&db, account).unwrap().plan.key,
        "pro"
    );
    assert!(db
        .connection
        .query_row(
            "SELECT active FROM core_accounts WHERE id=$1",
            params![account],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
    crate::administration::infrastructure::use_cases::save_account_settings(
        &mut db, &ad, account, "pro", false,
    )
    .unwrap();
    assert!(!db
        .connection
        .query_row(
            "SELECT active FROM core_accounts WHERE id=$1",
            params![account],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
    assert!(
        crate::administration::infrastructure::use_cases::save_account_settings(
            &mut db, &owner, account, "pro", true
        )
        .is_err()
    );
}
