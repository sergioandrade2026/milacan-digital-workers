use super::security::{name, origin};
use numamatsu_core::{
    accounts::domain::{AccountKind, Profile},
    identity::{application as identity, domain::Registration},
    runtime::database::Database,
};
struct Environment {
    data: Option<std::ffi::OsString>,
    demo: Option<std::ffi::OsString>,
    schema: Option<std::ffi::OsString>,
}
impl Drop for Environment {
    fn drop(&mut self) {
        for (key, value) in [
            ("NUMAMATSU_DATA_DIR", &self.data),
            ("NUMAMATSU_DEMO_BILLING", &self.demo),
            ("NUMAMATSU_DATABASE_SCHEMA", &self.schema),
        ] {
            if let Some(v) = value {
                std::env::set_var(key, v)
            } else {
                std::env::remove_var(key)
            }
        }
    }
}
fn context(token: &str, csrf: &str) -> dioxus::fullstack::FullstackContext {
    let req = http::Request::builder()
        .uri("/api/test")
        .header("origin", origin())
        .header(
            "cookie",
            format!("{}={token}; {}={csrf}", name("session"), name("csrf")),
        )
        .body(())
        .unwrap();
    dioxus::fullstack::FullstackContext::new(req.into_parts().0)
}
#[tokio::test]
async fn http_customer_cannot_change_another_tenant_or_platform_configuration() {
    assert!(
        std::env::var("DATABASE_TEST_URL").is_ok(),
        "Use a separate PostgreSQL test database"
    );
    let _restore = Environment {
        data: std::env::var_os("NUMAMATSU_DATA_DIR"),
        demo: std::env::var_os("NUMAMATSU_DEMO_BILLING"),
        schema: std::env::var_os("NUMAMATSU_DATABASE_SCHEMA"),
    };
    let directory = std::env::temp_dir().join(format!(
        "numamatsu-api-{}",
        numamatsu_core::identity::infrastructure::secrets::id()
    ));
    std::env::set_var("NUMAMATSU_DATA_DIR", &directory);
    std::env::set_var(
        "NUMAMATSU_DATABASE_SCHEMA",
        format!(
            "test_api_{}",
            numamatsu_core::identity::infrastructure::secrets::id()
        ),
    );
    std::env::remove_var("NUMAMATSU_DEMO_BILLING");
    let mut db = Database::configured().unwrap();
    numamatsu_core::module_registry::register(
        &mut db,
        &[
            numamatsu_portfolio::registration::manifest(),
            numamatsu_wms::registration::manifest(),
            numamatsu_commercial_attendant::registration::manifest(),
        ],
    )
    .unwrap();
    // Exercise the initial administrator through the same HTTP security and API layers.
    numamatsu_core::identity::infrastructure::use_cases::bootstrap_initial_admin(&mut db).unwrap();
    let initial = identity::login(&mut db, "admin", "admin").unwrap();
    let setup_csrf = "b".repeat(64);
    context(&initial, &setup_csrf)
        .scope(async {
            assert!(
                crate::identity::api::current()
                    .await
                    .unwrap()
                    .unwrap()
                    .user
                    .must_change_password
            );
            assert!(super::security::read().is_err());
            assert!(super::security::write(&setup_csrf).is_err());
            assert!(crate::administration::api::users(String::new(), 0)
                .await
                .is_err());
            assert!(crate::identity::api::complete_initial_admin(
                "StrongSecure123!".into(),
                "invalid".into()
            )
            .await
            .is_err());
            assert!(crate::identity::api::complete_initial_admin(
                "admin".into(),
                setup_csrf.clone()
            )
            .await
            .is_err());
        })
        .await;
    context("", &setup_csrf)
        .scope(async {
            assert!(crate::identity::api::complete_initial_admin(
                "StrongSecure123!".into(),
                setup_csrf.clone()
            )
            .await
            .is_err());
        })
        .await;
    let initialized = context(&initial, &setup_csrf)
        .scope(async {
            crate::identity::api::complete_initial_admin(
                "StrongSecure123!".into(),
                setup_csrf.clone(),
            )
            .await
        })
        .await
        .unwrap()
        .into_response();
    let setup_cookies: Vec<_> = initialized.headers().get_all("set-cookie").iter().collect();
    assert_eq!(setup_cookies.len(), 2);
    let setup_token = setup_cookies
        .iter()
        .map(|v| v.to_str().unwrap())
        .find(|v| v.starts_with(&name("session")))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .split_once('=')
        .unwrap()
        .1
        .to_owned();
    assert!(identity::session(&db, &initial).is_err());
    assert!(
        !identity::session(&db, &setup_token)
            .unwrap()
            .user
            .must_change_password
    );
    context(&setup_token, &setup_csrf)
        .scope(async {
            assert!(super::security::read().is_ok());
            assert!(crate::administration::api::users(String::new(), 0)
                .await
                .is_ok());
            assert!(crate::identity::api::complete_initial_admin(
                "AnotherSecure1!".into(),
                setup_csrf.clone()
            )
            .await
            .is_err());
        })
        .await;
    let mut tokens = Vec::new();
    let mut sessions = Vec::new();
    for email in ["alice@example.com", "bob@example.com"] {
        let (_, v) = identity::register(
            &mut db,
            Registration {
                name: "Test Person".into(),
                email: email.into(),
                password: "TestSecure123!".into(),
                kind: AccountKind::Individual,
                account_name: "Test Person".into(),
                profile: fixture_profile(email),
            },
        )
        .unwrap()
        .unwrap();
        identity::confirm(&mut db, &v).unwrap();
        let token = identity::login(&mut db, email, "TestSecure123!").unwrap();
        sessions.push(identity::session(&db, &token).unwrap());
        tokens.push(token);
    }
    let csrf = "a".repeat(64);
    let c = context(&tokens[0], &csrf);
    c.clone()
        .scope(async {
            assert!(crate::accounts::api::save_profile(
                Profile {
                    name: "Alice Business".into(),
                    ..fixture_profile("a@example.com")
                },
                csrf.clone()
            )
            .await
            .is_ok());
            assert!(crate::identity::api::switch_account(
                sessions[1].account_id.clone().unwrap(),
                csrf.clone()
            )
            .await
            .is_err());
            assert!(crate::administration::api::users(String::new(), 0)
                .await
                .is_err());
            assert!(crate::administration::api::assign_plan(
                sessions[1].account_id.clone().unwrap(),
                "ultimate".into(),
                csrf.clone()
            )
            .await
            .is_err());
            assert!(crate::administration::api::user_state(
                sessions[0].user.id.clone(),
                true,
                true,
                csrf.clone()
            )
            .await
            .is_err());
            assert!(
                crate::plans::api::select_plan("ultimate".into(), csrf.clone())
                    .await
                    .is_err()
            );
            assert!(
                crate::modules::api::toggle("portfolio".into(), true, csrf.clone())
                    .await
                    .is_ok()
            );
            assert!(
                crate::modules::api::global_toggle("portfolio".into(), true, csrf.clone())
                    .await
                    .is_err()
            );
            assert!(crate::memberships::api::remove_member(
                sessions[1].user.id.clone(),
                csrf.clone()
            )
            .await
            .is_err());
        })
        .await;
    context(&tokens[1], &csrf)
        .scope(async {
            assert_eq!(
                crate::accounts::api::profile().await.unwrap().name,
                "Test Person"
            );
        })
        .await;
    let headers = c.take_response_headers().unwrap();
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
    // A password change must deliver both cookies without overwriting Set-Cookie.
    use dioxus::fullstack::response::IntoResponse;
    let changed = context(&tokens[0], &csrf)
        .scope(async {
            crate::identity::api::update_identity(
                "Alice Silva".into(),
                "alice@example.com".into(),
                "TestSecure123!".into(),
                "NewSecure123!".into(),
                csrf.clone(),
            )
            .await
        })
        .await
        .unwrap()
        .into_response();
    let cookies: Vec<_> = changed
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect();
    assert_eq!(cookies.len(), 2);
    let next = cookies
        .iter()
        .find(|v| v.starts_with(&name("session")))
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .split_once('=')
        .unwrap()
        .1
        .to_owned();
    assert!(identity::session(&db, &tokens[0]).is_err());
    assert!(identity::session(&db, &next).is_ok());
    let logged_out = context(&next, &csrf)
        .scope(async { crate::identity::api::logout(csrf.clone()).await })
        .await
        .unwrap()
        .into_response();
    assert_eq!(logged_out.headers().get_all("set-cookie").iter().count(), 2);
    assert!(logged_out
        .headers()
        .get_all("set-cookie")
        .iter()
        .all(|v| v.to_str().unwrap().contains("Max-Age=0")));
    assert!(identity::session(&db, &next).is_err());
    identity::logout(&mut db, &tokens[0]).unwrap();
    assert!(identity::session(&db, &tokens[0]).is_err());
}

fn fixture_profile(email: &str) -> Profile {
    Profile {
        document: if email == "alice@example.com" || email == "a@example.com" {
            "52998224725"
        } else {
            "11144477735"
        }
        .into(),
        phone: "11987654321".into(),
        country: "Brasil".into(),
        postal_code: "01001000".into(),
        street: "Rua das Flores".into(),
        number: "10".into(),
        district: "Centro".into(),
        city: "São Paulo".into(),
        region: "SP".into(),
        ..Default::default()
    }
}
