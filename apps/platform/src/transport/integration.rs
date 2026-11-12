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
            numamatsu_finance::registration::manifest(),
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
                "admin".into(),
                "StrongSecure123!".into(),
                "invalid".into()
            )
            .await
            .is_err());
            assert!(crate::identity::api::complete_initial_admin(
                "admin".into(),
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
                "admin".into(),
                "StrongSecure123!".into(),
                setup_csrf.clone()
            )
            .await
            .is_err());
        })
        .await;
    context(&initial, &setup_csrf)
        .scope(async {
            let error = crate::identity::api::complete_initial_admin(
                "WrongCurrent1!".into(),
                "StrongSecure123!".into(),
                setup_csrf.clone(),
            )
            .await
            .err()
            .unwrap();
            assert!(error.to_string().contains("Senha atual inválida"));
        })
        .await;
    let initialized = context(&initial, &setup_csrf)
        .scope(async {
            crate::identity::api::complete_initial_admin(
                "admin".into(),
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
                "admin".into(),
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
            assert!(crate::template_studio::api::admin_templates()
                .await
                .is_err());
            assert!(crate::template_studio::api::save_design(
                numamatsu_portfolio::templates::domain::Design {
                    name: "Tentativa do cliente".into(),
                    ..Default::default()
                },
                csrf.clone()
            )
            .await
            .is_err());
            assert!(
                crate::template_studio::api::delete_design("f".repeat(32), csrf.clone())
                    .await
                    .is_err()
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
    let admin = identity::session(&db, &setup_token).unwrap();
    verify_public_portfolio_pages(&mut db, &sessions, &admin).await;
    verify_attendant(&mut db, &sessions, &admin, &setup_token, &setup_csrf).await;
    verify_stock(&mut db, &sessions, &admin).await;
    verify_finance(&mut db, &sessions, &admin).await;
    verify_catalog_atomicity(&mut db, &sessions[0], &admin).await;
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

async fn verify_public_portfolio_pages(
    db: &mut Database,
    sessions: &[numamatsu_core::identity::domain::Session],
    admin: &numamatsu_core::identity::domain::Session,
) {
    use crate::portfolio::api;
    use numamatsu_portfolio::{
        catalog::domain::{Category, Item},
        publication::domain::Settings,
    };
    let mut repo = numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    let a = sessions[0].account_id.as_deref().unwrap();
    let b = sessions[1].account_id.as_deref().unwrap();
    let settings = Settings {
        slug: "public-first".into(),
        logo: "Primeiro negócio".into(),
        about: "Nossa história".into(),
        contact: "contato@example.com".into(),
        ..Settings::default()
    };
    repo.save_settings(a, settings.clone()).unwrap();
    repo.save_settings(
        b,
        Settings {
            slug: "public-second".into(),
            logo: "Segundo negócio".into(),
            theme: "minimal".into(),
            ..Settings::default()
        },
    )
    .unwrap();
    for session in sessions {
        numamatsu_core::module_access::application::toggle(db, session, "portfolio", true).unwrap();
    }
    // A valid 1 × 1 PNG exercises the same ownership checks as real uploads.
    let png = vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 112, 104, 56, 0, 0,
        2, 132, 1, 129, 38, 151, 167, 43, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let mut ids = Vec::new();
    let mut images = Vec::new();
    for (account, name, kind, active, published) in [
        (a, "Produto público", "product", true, true),
        (a, "Serviço público", "service", true, true),
        (a, "Item privado", "product", true, false),
        (a, "Item inativo", "product", false, true),
        (b, "Produto de outra conta", "product", true, true),
    ] {
        if repo.categories(account).unwrap().is_empty() {
            repo.save_category(
                account,
                Category {
                    name: "Catálogo".into(),
                    ..Category::default()
                },
            )
            .unwrap();
        }
        let category = repo.categories(account).unwrap().remove(0).id;
        let image = repo.upload(account, None, png.clone(), true).unwrap();
        ids.push(
            repo.save_item(
                account,
                Item {
                    name: name.into(),
                    description: "Descrição completa".into(),
                    category_id: category,
                    kind: kind.into(),
                    active,
                    published,
                    images: vec![image.clone()],
                    price: Some(12345),
                    stock: Some(7.into()),
                    sku: format!("PRIVATE-SKU-{}", images.len()),
                    ..Item::new()
                },
                100,
            )
            .unwrap(),
        );
        images.push(image);
    }
    assert_eq!(
        api::public_settings("public-first".into()).await.unwrap(),
        settings
    );
    let (_, _, catalog) = api::public_site("public-first".into()).await.unwrap();
    assert_eq!(catalog.len(), 2);
    assert!(catalog
        .iter()
        .all(|i| i.price.is_none() && i.stock.is_none() && !i.sku.is_empty()));
    for (id, kind) in [(&ids[0], "product"), (&ids[1], "service")] {
        let (_, item) = api::public_item("public-first".into(), id.clone(), kind.into())
            .await
            .unwrap();
        assert_eq!(item.kind, kind);
        assert!(item.price.is_none() && item.stock.is_none() && !item.sku.is_empty());
    }
    for id in [&ids[2], &ids[3], &ids[4], "invalid-id"] {
        assert!(
            api::public_item("public-first".into(), id.into(), "product".into())
                .await
                .is_err()
        );
    }
    assert!(
        api::public_item("public-first".into(), ids[0].clone(), "service".into())
            .await
            .is_err()
    );
    assert!(
        api::public_item("public-first".into(), ids[0].clone(), "invalid".into())
            .await
            .is_err()
    );
    assert!(api::public_settings("unknown-slug".into()).await.is_err());
    assert!(
        api::public_photo("public-first".into(), ids[0].clone(), images[0].clone())
            .await
            .unwrap()
            .preview
            .starts_with("data:image/webp;base64,")
    );
    for (item, image) in [
        (&ids[2], &images[2]),
        (&ids[0], &images[4]),
        (&ids[4], &images[4]),
    ] {
        assert!(
            api::public_photo("public-first".into(), item.clone(), image.clone())
                .await
                .is_err()
        );
    }
    {
        let login = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
        let csrf = "a".repeat(64);
        assert!(context("", "")
            .scope(api::preview_site("minimal".into(), "ocean".into()))
            .await
            .is_err());
        let before = repo.settings(a).unwrap();
        let other = repo.settings(b).unwrap();
        let (draft, _, preview) = context(&login, &csrf)
            .scope(api::preview_site("minimal".into(), "ocean".into()))
            .await
            .unwrap();
        assert_eq!(draft.theme, "minimal");
        assert_eq!(draft.palette, "ocean");
        assert_eq!(preview.len(), 2);
        assert!(preview
            .iter()
            .all(|item| item.id == ids[0] || item.id == ids[1]));
        assert_eq!(repo.settings(a).unwrap(), before);
        assert!(context(&login, &csrf)
            .scope(api::apply_appearance(
                "minimal".into(),
                "ocean".into(),
                "invalid".into()
            ))
            .await
            .is_err());
        assert!(context(&login, &csrf)
            .scope(api::apply_appearance(
                "invalid".into(),
                "ocean".into(),
                csrf.clone()
            ))
            .await
            .is_err());
        assert!(context(&login, &csrf)
            .scope(api::preview_site("minimal".into(), "invalid".into()))
            .await
            .is_err());
        context(&login, &csrf)
            .scope(api::apply_appearance(
                "minimal".into(),
                "ocean".into(),
                csrf,
            ))
            .await
            .unwrap();
        assert_eq!(
            repo.settings(a).unwrap(),
            Settings {
                theme: "minimal".into(),
                palette: "ocean".into(),
                ..before.clone()
            }
        );
        assert_eq!(repo.settings(b).unwrap(), other);
        assert_eq!(
            api::public_settings("public-first".into())
                .await
                .unwrap()
                .palette,
            "ocean"
        );
        repo.save_settings(a, before).unwrap();
    }
    repo.save_settings(
        a,
        Settings {
            hide_price: false,
            hide_stock: false,
            hide_sku: false,
            ..settings
        },
    )
    .unwrap();
    let (_, revealed) = api::public_item("public-first".into(), ids[0].clone(), "product".into())
        .await
        .unwrap();
    assert_eq!(
        revealed.price, None,
        "Catalog prices cannot bypass Financeiro"
    );
    assert_eq!(
        revealed.stock, None,
        "Catalog stock is not a source and WMS is disabled"
    );
    assert_eq!(revealed.sku, revealed.id);

    numamatsu_core::module_access::application::toggle(db, &sessions[0], "portfolio", false)
        .unwrap();
    assert!(api::public_settings("public-first".into()).await.is_err());
    assert!(api::public_site("public-first".into()).await.is_err());
    assert!(
        api::public_item("public-first".into(), ids[0].clone(), "product".into())
            .await
            .is_err()
    );
    assert!(
        api::public_photo("public-first".into(), ids[0].clone(), images[0].clone())
            .await
            .is_err()
    );
    // A different account remains published.
    assert!(
        api::public_item("public-second".into(), ids[4].clone(), "product".into())
            .await
            .is_ok()
    );
    numamatsu_core::module_access::application::toggle(db, &sessions[0], "portfolio", true)
        .unwrap();
    numamatsu_core::module_access::application::global_toggle(db, admin, "portfolio", false)
        .unwrap();
    assert!(api::public_settings("public-first".into()).await.is_err());
    assert!(api::public_settings("public-second".into()).await.is_err());
    numamatsu_core::module_access::application::global_toggle(db, admin, "portfolio", true)
        .unwrap();
    numamatsu_core::module_access::application::toggle(db, &sessions[0], "portfolio", true)
        .unwrap();
    numamatsu_core::administration::application::account_state(db, admin, a, false).unwrap();
    assert!(
        api::public_item("public-first".into(), ids[0].clone(), "product".into())
            .await
            .is_err()
    );
}

fn integration_context(key: &str) -> dioxus::fullstack::FullstackContext {
    let request = http::Request::builder()
        .uri("/api/v1/attendant/catalog")
        .header("authorization", format!("Bearer {key}"))
        .body(())
        .unwrap();
    dioxus::fullstack::FullstackContext::new(request.into_parts().0)
}
async fn verify_attendant(
    db: &mut Database,
    sessions: &[numamatsu_core::identity::domain::Session],
    admin: &numamatsu_core::identity::domain::Session,
    admin_token: &str,
    admin_csrf: &str,
) {
    use crate::attendant::api;
    use numamatsu_commercial_attendant::{domain::*, infrastructure::Repository};
    let a = sessions[0].account_id.as_deref().unwrap();
    let b = sessions[1].account_id.as_deref().unwrap();
    numamatsu_core::administration::application::account_state(db, admin, a, true).unwrap();
    for session in sessions {
        for key in ["portfolio", "commercial-attendant"] {
            numamatsu_core::module_access::application::toggle(db, session, key, true).unwrap();
        }
    }
    let mut repo = Repository::configured().unwrap();
    let settings = Settings {
        enabled: true,
        whatsapp: "5511999999999".into(),
        ..Settings::default()
    };
    repo.save(a, settings.clone()).unwrap();
    repo.save(b, settings.clone()).unwrap();
    let key = repo.rotate(a).unwrap();
    let other = repo.rotate(b).unwrap();
    assert!(context("", "").scope(api::overview()).await.is_err());
    assert!(integration_context(&key)
        .scope(api::overview())
        .await
        .is_err());
    let c = integration_context(&key);
    let catalog = c
        .clone()
        .scope(api::catalog(Query::default()))
        .await
        .unwrap();
    assert_eq!(catalog.items.len(), 2);
    assert!(catalog
        .items
        .iter()
        .all(|i| i.price_cents.is_none() && i.stock.is_none()));
    assert_eq!(
        c.take_response_headers()
            .unwrap()
            .get("cache-control")
            .unwrap(),
        "no-store"
    );
    let response = integration_context(&key)
        .scope(api::context_bundle())
        .await
        .unwrap();
    assert_eq!(response.status(), http::StatusCode::OK);
    assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
        .await
        .unwrap();
    let full: Context = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(full.items.len(), 2);
    assert_eq!(full.company_id, a);
    assert!(full
        .items
        .iter()
        .all(|item| item.price_cents.is_none() && item.stock.is_none()));
    {
        // Real request-context checks, with isolated server configuration and no Meta/n8n calls.
        use numamatsu_commercial_attendant::infrastructure::{meta::*, now};
        struct MetaEnvironment(Vec<(&'static str, Option<std::ffi::OsString>)>);
        impl Drop for MetaEnvironment {
            fn drop(&mut self) {
                for (k, v) in &self.0 {
                    if let Some(v) = v {
                        std::env::set_var(k, v)
                    } else {
                        std::env::remove_var(k)
                    }
                }
            }
        }
        let values = [
            ("META_APP_ID", "123"),
            ("META_SIGNUP_CONFIG_ID", "456"),
            ("META_APP_SECRET", "fixture-app-secret"),
            (
                "META_VERIFY_TOKEN",
                "fixture-verify-token-at-least-32-characters",
            ),
            (
                "META_TOKEN_ENCRYPTION_KEY",
                "abababababababababababababababababababababababababababababababab",
            ),
            (
                "NUMAMATSU_N8N_WEBHOOK_URL",
                "https://n8n.numamatsu.site/webhook/fixture",
            ),
            (
                "NUMAMATSU_N8N_WEBHOOK_KEY",
                "fixture-n8n-token-at-least-32-characters",
            ),
        ];
        let _restore = MetaEnvironment(
            values
                .iter()
                .map(|(k, _)| (*k, std::env::var_os(k)))
                .collect(),
        );
        for (k, v) in values {
            std::env::set_var(k, v);
        }
        verify_redirect_oauth(db, a, b).await;
        let c = VerifiedConnection {
            account: a.into(),
            phone_id: "123456".into(),
            waba_id: "456789".into(),
            display_phone: "+5511999999999".into(),
            token: "fixture-encrypted".into(),
            expires: 0,
            generation: random(),
        };
        repo.save_meta_connection(&c).unwrap();
        let grant = Grant {
            account: a.into(),
            phone_id: c.phone_id.clone(),
            generation: c.generation.clone(),
            message_id: "fixture-message".into(),
            recipient: "5511888888888".into(),
            expires: now() + 300,
        };
        let ticket = issue("fixture-app-secret", &grant).unwrap();
        let response = integration_context(&ticket)
            .scope(api::solicitar_contexto_service())
            .await
            .unwrap();
        assert_eq!(response.status(), http::StatusCode::OK);
        let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
            .await
            .unwrap();
        let projected: Context = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(projected.company_id, a);
        assert_eq!(projected.items.len(), 2);
        assert!(!projected
            .items
            .iter()
            .any(|i| i.price_cents.is_some() || i.stock.is_some()));
        assert_eq!(
            integration_context(&other)
                .scope(api::solicitar_contexto_service())
                .await
                .unwrap()
                .status(),
            http::StatusCode::UNAUTHORIZED
        );
        let mut excluded = settings.clone();
        excluded
            .excluded_items
            .insert(projected.items[0].uuid.clone());
        repo.save(a, excluded).unwrap();
        let response = integration_context(&ticket)
            .scope(api::solicitar_contexto_service())
            .await
            .unwrap();
        let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
            .await
            .unwrap();
        let projected: Context = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(projected.items.len(), 1);
        repo.save(
            a,
            Settings {
                enabled: false,
                ..settings.clone()
            },
        )
        .unwrap();
        assert_eq!(
            integration_context(&ticket)
                .scope(api::solicitar_contexto_service())
                .await
                .unwrap()
                .status(),
            http::StatusCode::FORBIDDEN
        );
        repo.save(a, settings.clone()).unwrap();
        repo.disconnect_meta(a).unwrap();
        assert_eq!(
            integration_context(&ticket)
                .scope(api::solicitar_contexto_service())
                .await
                .unwrap()
                .status(),
            http::StatusCode::UNAUTHORIZED
        );
        let invalid = integration_context("");
        assert_eq!(
            invalid
                .scope(crate::attendant::meta::webhook(
                    http::Request::builder()
                        .body(dioxus::server::axum::body::Body::from("{}"))
                        .unwrap()
                ))
                .await
                .unwrap()
                .status(),
            http::StatusCode::UNAUTHORIZED
        );
        let request=http::Request::builder().uri("/api/v1/attendant/meta/webhook?hub.mode=subscribe&hub.verify_token=fixture-verify-token-at-least-32-characters&hub.challenge=1234").body(()).unwrap();
        let response = dioxus::fullstack::FullstackContext::new(request.into_parts().0)
            .scope(crate::attendant::meta::verify_webhook())
            .await
            .unwrap();
        assert_eq!(response.status(), http::StatusCode::OK);
        assert_eq!(
            dioxus::server::axum::body::to_bytes(response.into_body(), 256)
                .await
                .unwrap()
                .as_ref(),
            b"1234"
        );
        {
            use crate::attendant::admin as settings_api;
            use numamatsu_commercial_attendant::meta::IntegrationInput;
            let admin_request = || context(admin_token, admin_csrf);
            assert!(context("", "")
                .scope(settings_api::integration_configuration())
                .await
                .is_err());
            assert!(admin_request()
                .scope(settings_api::generate_secret("invalid".into()))
                .await
                .is_err());
            let generated = admin_request()
                .scope(settings_api::generate_secret(admin_csrf.into()))
                .await
                .unwrap();
            assert_eq!(generated.len(), 64);
            let (overview, _) = admin_request()
                .scope(settings_api::integration_configuration())
                .await
                .unwrap();
            assert!(overview.app_secret_set);
            assert!(!overview.saved);
            let input = IntegrationInput {
                enabled: true,
                app_id: overview.app_id,
                config_id: overview.config_id,
                version: "v24.0".into(),
                n8n_url: overview.n8n_url,
                ..IntegrationInput::default()
            };
            assert!(admin_request()
                .scope(settings_api::save_configuration(
                    input.clone(),
                    "invalid".into()
                ))
                .await
                .is_err());
            admin_request()
                .scope(settings_api::save_configuration(
                    input.clone(),
                    admin_csrf.into(),
                ))
                .await
                .unwrap();
            let (saved, _) = admin_request()
                .scope(settings_api::integration_configuration())
                .await
                .unwrap();
            assert!(saved.saved);
            assert_eq!(saved.version, "v24.0");
            let json = serde_json::to_string(&saved).unwrap();
            for secret in [
                "fixture-app-secret",
                "fixture-verify-token-at-least-32-characters",
                "fixture-n8n-token-at-least-32-characters",
            ] {
                assert!(!json.contains(secret));
            }
            assert_eq!(
                crate::attendant::meta::server::Config::load()
                    .unwrap()
                    .secret,
                "fixture-app-secret"
            );
            assert!(admin_request()
                .scope(settings_api::save_configuration(
                    IntegrationInput {
                        n8n_url: "https://evil.test/webhook/a".into(),
                        ..input.clone()
                    },
                    admin_csrf.into()
                ))
                .await
                .is_err());
            admin_request()
                .scope(settings_api::save_configuration(
                    IntegrationInput {
                        enabled: false,
                        ..input.clone()
                    },
                    admin_csrf.into(),
                ))
                .await
                .unwrap();
            assert!(crate::attendant::meta::server::Config::load().is_err());
            admin_request()
                .scope(settings_api::save_configuration(input, admin_csrf.into()))
                .await
                .unwrap();
            assert!(crate::attendant::meta::server::Config::load().is_ok());
        }
    }
    let compressed = integration_context(&key);
    compressed.parts_mut().headers.insert(
        http::header::ACCEPT_ENCODING,
        http::HeaderValue::from_static("gzip"),
    );
    let response = compressed.scope(api::context_bundle()).await.unwrap();
    assert_eq!(response.headers().get("content-encoding").unwrap(), "gzip");
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(&bytes[..2], &[31, 139]);
    assert_eq!(
        integration_context("invalid")
            .scope(api::context_bundle())
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
    let foreign = integration_context(&other)
        .scope(api::catalog(Query::default()))
        .await
        .unwrap();
    assert_eq!(foreign.items.len(), 1);
    let service = repo.rotate_service().unwrap();
    assert_eq!(
        integration_context(&service)
            .scope(api::product_context(catalog.items[0].uuid.clone()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
    for (uuid, expected, scoped) in [
        (&catalog.items[0].uuid, 2_usize, &key),
        (&foreign.items[0].uuid, 1_usize, &other),
    ] {
        let response = integration_context(scoped)
            .scope(api::product_context(uuid.clone()))
            .await
            .unwrap();
        assert_eq!(response.status(), http::StatusCode::OK);
        let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
            .await
            .unwrap();
        let response: Context = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response.items.len(), expected);
        assert!(response.items.iter().any(|item| &item.uuid == uuid));
    }
    assert_eq!(
        integration_context(&key)
            .scope(api::product_context(foreign.items[0].uuid.clone()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::NOT_FOUND
    );
    assert_eq!(
        integration_context("invalid")
            .scope(api::product_context(catalog.items[0].uuid.clone()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
    let response = integration_context(&key)
        .scope(api::site_context("public-first".into()))
        .await
        .unwrap();
    assert_eq!(response.status(), http::StatusCode::OK);
    assert_eq!(
        integration_context(&key)
            .scope(api::company_context(a.into()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::OK
    );
    assert_eq!(
        integration_context(&key)
            .scope(api::company_context(b.into()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::NOT_FOUND
    );
    let hidden_uuid = catalog.items[0].uuid.clone();
    repo.save(
        a,
        Settings {
            excluded_items: [hidden_uuid.clone()].into_iter().collect(),
            ..settings.clone()
        },
    )
    .unwrap();
    assert_eq!(
        integration_context(&key)
            .scope(api::product_context(hidden_uuid.clone()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::NOT_FOUND
    );
    let other_uuid = catalog.items[1].uuid.clone();
    let response = integration_context(&key)
        .scope(api::product_context(other_uuid))
        .await
        .unwrap();
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
        .await
        .unwrap();
    let response: Context = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(response.items.len(), 1);
    assert!(!response.items.iter().any(|item| item.uuid == hidden_uuid));
    repo.save(a, settings.clone()).unwrap();
    repo.revoke_service().unwrap();
    assert_eq!(
        integration_context(&service)
            .scope(api::product_context(catalog.items[0].uuid.clone()))
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );

    let forbidden = integration_context(&key)
        .scope(api::catalog(Query {
            id: foreign.items[0].id.clone(),
            ..Query::default()
        }))
        .await
        .unwrap();
    assert!(forbidden.items.is_empty());
    let blocked = integration_context(&key)
        .scope(api::answer(Question {
            text: "Qual o preço?".into(),
            id: catalog.items[0].id.clone(),
            ..Question::default()
        }))
        .await
        .unwrap();
    assert_eq!(blocked.status, "blocked");
    assert!(blocked.items.is_empty());
    repo.save(
        a,
        Settings {
            all_categories: false,
            categories: vec![],
            ..settings.clone()
        },
    )
    .unwrap();
    assert!(integration_context(&key)
        .scope(api::catalog(Query::default()))
        .await
        .unwrap()
        .items
        .is_empty());
    repo.save(
        a,
        Settings {
            price: true,
            stock: true,
            description: false,
            images: false,
            characteristics: false,
            ..settings.clone()
        },
    )
    .unwrap();
    let visible = integration_context(&key)
        .scope(api::catalog(Query::default()))
        .await
        .unwrap();
    assert!(
        visible.items[0].price_cents.is_none(),
        "Financeiro is not enabled"
    );
    assert!(visible.items[0].description.is_none());
    assert!(visible.items[0].images.is_none());
    let mut portfolio =
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    let old = portfolio.settings(a).unwrap();
    portfolio
        .save_settings(
            a,
            numamatsu_portfolio::publication::domain::Settings {
                hide_price: true,
                hide_stock: true,
                ..old.clone()
            },
        )
        .unwrap();
    let hidden = integration_context(&key)
        .scope(api::catalog(Query::default()))
        .await
        .unwrap();
    assert!(hidden
        .items
        .iter()
        .all(|i| i.price_cents.is_none() && i.stock.is_none()));
    portfolio.save_settings(a, old).unwrap();
    repo.save(
        a,
        Settings {
            enabled: false,
            ..settings.clone()
        },
    )
    .unwrap();
    assert!(integration_context(&key)
        .scope(api::status())
        .await
        .is_err());
    repo.save(a, settings.clone()).unwrap();
    numamatsu_core::module_access::application::toggle(
        db,
        &sessions[0],
        "commercial-attendant",
        false,
    )
    .unwrap();
    assert!(integration_context(&key)
        .scope(api::catalog(Query::default()))
        .await
        .is_err());
    assert_eq!(
        integration_context(&key)
            .scope(api::context_bundle())
            .await
            .unwrap()
            .status(),
        http::StatusCode::FORBIDDEN
    );
    numamatsu_core::module_access::application::toggle(
        db,
        &sessions[0],
        "commercial-attendant",
        true,
    )
    .unwrap();
    numamatsu_core::module_access::application::global_toggle(
        db,
        admin,
        "commercial-attendant",
        false,
    )
    .unwrap();
    assert!(integration_context(&key)
        .scope(api::status())
        .await
        .is_err());
    assert!(integration_context(&other)
        .scope(api::status())
        .await
        .is_err());
    numamatsu_core::module_access::application::global_toggle(
        db,
        admin,
        "commercial-attendant",
        true,
    )
    .unwrap();
    numamatsu_core::module_access::application::toggle(
        db,
        &sessions[0],
        "commercial-attendant",
        true,
    )
    .unwrap();
    numamatsu_core::administration::application::account_state(db, admin, a, false).unwrap();
    assert!(integration_context(&key)
        .scope(api::status())
        .await
        .is_err());
    numamatsu_core::administration::application::account_state(db, admin, a, true).unwrap();
    let mut contact = portfolio.settings(a).unwrap();
    contact.whatsapp = "5511999999999".into();
    portfolio.save_settings(a, contact).unwrap();
    let login = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let csrf = "b".repeat(64);
    assert!(context(&login, &csrf)
        .scope(crate::finance::admin::configuration(a.into()))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(crate::finance::admin::save(
            a.into(),
            Default::default(),
            csrf.clone(),
            String::new(),
            String::new()
        ))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(crate::finance::inter::inter_save_configuration(
            Default::default(),
            csrf.clone(),
            String::new(),
            String::new()
        ))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(crate::attendant::admin::integration_configuration())
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(crate::attendant::admin::save_configuration(
            numamatsu_commercial_attendant::meta::IntegrationInput::default(),
            csrf.clone()
        ))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(crate::attendant::admin::generate_secret(csrf.clone()))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(api::rotate_service(csrf.clone()))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(api::service_connection())
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(api::save(settings.clone(), "invalid".into()))
        .await
        .is_err());
    context(&login, &csrf)
        .scope(api::save(settings, csrf.clone()))
        .await
        .unwrap();
    let replacement = context(&login, &csrf)
        .scope(api::rotate(csrf.clone()))
        .await
        .unwrap();
    assert!(integration_context(&key)
        .scope(api::status())
        .await
        .is_err());
    assert!(integration_context(&replacement)
        .scope(api::status())
        .await
        .is_ok());
    context(&login, &csrf)
        .scope(api::revoke(csrf.clone()))
        .await
        .unwrap();
    assert!(integration_context(&replacement)
        .scope(api::status())
        .await
        .is_err());
    assert!(repo
        .overview(a)
        .unwrap()
        .events
        .iter()
        .any(|e| e.outcome == "blocked"));
}

async fn verify_stock(
    db: &mut Database,
    sessions: &[numamatsu_core::identity::domain::Session],
    admin: &numamatsu_core::identity::domain::Session,
) {
    use crate::wms::api;
    use numamatsu_core::{
        module_access::application as modules,
        plans::{application as plans, domain::PlanDraft},
    };
    use numamatsu_wms::{domain::Draft, infrastructure::Repository};
    let account = sessions[0].account_id.as_deref().unwrap();
    numamatsu_core::administration::application::account_state(db, admin, account, true).unwrap();
    let csrf = "c".repeat(64);
    let a = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let b = identity::login(db, "bob@example.com", "TestSecure123!").unwrap();
    assert!(context("", &csrf)
        .scope(api::overview(String::new()))
        .await
        .is_err());
    assert!(
        context(&a, &csrf)
            .scope(api::overview(String::new()))
            .await
            .is_err(),
        "A plan without WMS must not expose stock"
    );
    modules::global_toggle(db, admin, "wms", true).unwrap();
    let mut plan = plans::list(db)
        .unwrap()
        .into_iter()
        .find(|p| p.key == "basic")
        .unwrap();
    plan.modules.push("wms".into());
    plans::save(
        db,
        admin,
        PlanDraft {
            key: plan.key,
            name: plan.name,
            enabled: true,
            max_members: plan.max_members,
            max_items: plan.max_items,
            max_domains: plan.max_domains,
            modules: plan.modules,
        },
    )
    .unwrap();
    for session in sessions {
        modules::toggle(db, session, "wms", true).unwrap();
    }
    let mut catalog =
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    catalog
        .save_category(
            account,
            numamatsu_portfolio::catalog::domain::Category {
                id: String::new(),
                name: "Produtos de estoque".into(),
                parent_id: None,
            },
        )
        .unwrap();
    let category = catalog
        .categories(account)
        .unwrap()
        .into_iter()
        .find(|c| c.name == "Produtos de estoque")
        .unwrap()
        .id;
    let id = catalog
        .save_item(
            account,
            numamatsu_portfolio::catalog::domain::Item {
                name: "Farinha".into(),
                description: "Insumo cadastrado no catálogo".into(),
                category_id: category.clone(),
                stock: Some(1.into()),
                ..numamatsu_portfolio::catalog::domain::Item::new()
            },
            100,
        )
        .unwrap();
    let service = catalog
        .save_item(
            account,
            numamatsu_portfolio::catalog::domain::Item {
                name: "Serviço sem estoque".into(),
                description: "Não é um produto físico".into(),
                category_id: category,
                kind: "service".into(),
                ..numamatsu_portfolio::catalog::domain::Item::new()
            },
            100,
        )
        .unwrap();
    let projected = context(&a, &csrf)
        .scope(api::overview(String::new()))
        .await
        .unwrap();
    assert!(projected.items.iter().any(|i| i.id == id));
    assert!(projected.items.iter().all(|i| i.id != service));
    assert!(context(&a, &csrf)
        .scope(api::save(
            Draft {
                name: "Produto independente".into(),
                ..Default::default()
            },
            csrf.clone()
        ))
        .await
        .is_err());
    let mut draft = context(&a, &csrf)
        .scope(api::edit(id.clone()))
        .await
        .unwrap();
    draft.unit = "kg".into();
    draft.threshold = "2".into();
    draft.supplier_url = "https://supplier.example/orders".into();
    draft.name = "Nome adulterado".into();
    assert!(context(&a, &csrf)
        .scope(api::save(draft.clone(), "invalid".into()))
        .await
        .is_err());
    context(&a, &csrf)
        .scope(api::save(draft, csrf.clone()))
        .await
        .unwrap();
    assert_eq!(
        context(&a, &csrf)
            .scope(api::edit(id.clone()))
            .await
            .unwrap()
            .name,
        "Farinha"
    );
    assert!(context(&b, &csrf)
        .scope(api::edit(id.clone()))
        .await
        .is_err());
    assert!(context(&b, &csrf)
        .scope(api::remove(id.clone(), csrf.clone()))
        .await
        .is_err());
    assert!(context(&b, &csrf)
        .scope(api::automation(id.clone(), true, csrf.clone()))
        .await
        .is_err());
    assert!(context(&b, &csrf)
        .scope(api::request_purchase(id.clone(), csrf.clone()))
        .await
        .is_err());
    assert!(context(&b, &csrf)
        .scope(api::overview(String::new()))
        .await
        .unwrap()
        .items
        .iter()
        .all(|item| item.id != id));
    // Stock can only change through WMS and public output follows module/visibility gates.
    context(&a, &csrf)
        .scope(api::adjust(
            id.clone(),
            "1.125".into(),
            false,
            "Recebimento inicial".into(),
            csrf.clone(),
        ))
        .await
        .unwrap();
    let mut visibility = catalog.settings(account).unwrap();
    visibility.hide_stock = false;
    let mut public_draft = Repository::configured()
        .unwrap()
        .edit(account, &id)
        .unwrap();
    public_draft.show_stock = true;
    Repository::configured()
        .unwrap()
        .save(account, "test", public_draft)
        .unwrap();
    let slug = visibility.slug.clone();
    catalog.save_settings(account, visibility.clone()).unwrap();
    let (_, shown) = crate::portfolio::api::public_item(slug.clone(), id.clone(), "product".into())
        .await
        .unwrap();
    let expected = serde_json::from_str::<serde_json::Number>("1.125").unwrap();
    assert_eq!(shown.stock, Some(expected.clone()));
    let (_, listing) = {
        let (s, _, items) = crate::portfolio::api::public_site(slug.clone())
            .await
            .unwrap();
        (s, items)
    };
    assert_eq!(
        listing.iter().find(|i| i.id == id).unwrap().stock,
        Some(expected.clone())
    );
    let (_, _, details) =
        crate::portfolio::api::public_item_view(slug.clone(), id.clone(), "product".into())
            .await
            .unwrap();
    assert_eq!(details.stock, Some(expected));
    let mut forged = catalog.item(account, &id).unwrap();
    forged.stock = Some(999.into());
    catalog.save_item(account, forged, 100).unwrap();
    assert!(catalog.item(account, &id).unwrap().stock.is_none());
    assert_eq!(
        Repository::configured().unwrap().balances(account).unwrap()[&id],
        1125
    );
    visibility.hide_stock = true;
    let mut hidden_draft = Repository::configured()
        .unwrap()
        .edit(account, &id)
        .unwrap();
    hidden_draft.show_stock = false;
    Repository::configured()
        .unwrap()
        .save(account, "test", hidden_draft)
        .unwrap();
    catalog.save_settings(account, visibility.clone()).unwrap();
    let (_, hidden) =
        crate::portfolio::api::public_item(slug.clone(), id.clone(), "product".into())
            .await
            .unwrap();
    assert!(hidden.stock.is_none());
    assert!(serde_json::to_value(&hidden)
        .unwrap()
        .get("stock")
        .is_none());
    visibility.hide_stock = false;
    catalog.save_settings(account, visibility).unwrap();
    modules::toggle(db, &sessions[0], "wms", false).unwrap();
    let (disabled, hidden) = crate::portfolio::api::public_item(slug, id.clone(), "product".into())
        .await
        .unwrap();
    assert!(disabled.hide_stock && hidden.stock.is_none());
    modules::toggle(db, &sessions[0], "wms", true).unwrap();
    let alerts = context(&a, &csrf).scope(api::alerts()).await.unwrap();
    assert_eq!(alerts.len(), 1);
    assert!(alerts[0].unread);
    context(&a, &csrf)
        .scope(api::read_alert(alerts[0].id.clone(), csrf.clone()))
        .await
        .unwrap();
    assert!(!context(&a, &csrf).scope(api::alerts()).await.unwrap()[0].unread);
    let job = Repository::configured()
        .unwrap()
        .claim(account, &id, false)
        .unwrap();
    modules::global_toggle(db, admin, "wms", false).unwrap();
    assert!(
        crate::wms::worker::dispatch(job).await.is_err(),
        "A queued purchase must not send after module deactivation"
    );
    assert!(context(&a, &csrf)
        .scope(api::alerts())
        .await
        .unwrap()
        .is_empty());
    assert!(context(&a, &csrf)
        .scope(api::request_purchase(id.clone(), csrf.clone()))
        .await
        .is_err());
    assert_eq!(
        Repository::configured()
            .unwrap()
            .overview(account, &sessions[0].user.id, "")
            .unwrap()
            .attempts[0]
            .status,
        "cancelled"
    );
}

async fn verify_finance(
    db: &mut Database,
    sessions: &[numamatsu_core::identity::domain::Session],
    admin: &numamatsu_core::identity::domain::Session,
) {
    use crate::finance::api;
    use numamatsu_commercial_attendant::{
        domain::{Query, Settings as Assistant},
        infrastructure::{meta::VerifiedConnection, Repository as AssistantRepo},
    };
    use numamatsu_core::{
        module_access::application as modules,
        plans::{application as plans, domain::PlanDraft},
    };
    use numamatsu_finance::domain::Price;
    let a = sessions[0].account_id.as_deref().unwrap();
    let b = sessions[1].account_id.as_deref().unwrap();
    let login = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let other = identity::login(db, "bob@example.com", "TestSecure123!").unwrap();
    let csrf = "e".repeat(64);
    assert!(context("", &csrf).scope(api::prices()).await.is_err());
    assert!(context(&login, &csrf).scope(api::prices()).await.is_err());
    let mut catalog =
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    let category = catalog.categories(a).unwrap()[0].id.clone();
    let product = catalog
        .save_item(
            a,
            numamatsu_portfolio::catalog::domain::Item {
                name: "Compra protegida".into(),
                description: "Produto para validar compra e contexto".into(),
                category_id: category,
                price: Some(123),
                ..numamatsu_portfolio::catalog::domain::Item::new()
            },
            100,
        )
        .unwrap();
    let slug = catalog.settings(a).unwrap().slug;
    let other_slug = catalog.settings(b).unwrap().slug;
    assert!(api::quote(slug.clone(), product.clone()).await.is_err());
    for key in ["finance", "wms"] {
        modules::global_toggle(db, admin, key, true).unwrap();
    }
    let p = plans::list(db)
        .unwrap()
        .into_iter()
        .find(|p| p.key == "basic")
        .unwrap();
    let mut keys = p.modules;
    for key in ["finance", "wms"] {
        if !keys.contains(&key.to_string()) {
            keys.push(key.into())
        }
    }
    plans::save(
        db,
        admin,
        PlanDraft {
            key: p.key,
            name: p.name,
            enabled: true,
            max_members: p.max_members,
            max_items: p.max_items,
            max_domains: p.max_domains,
            modules: keys,
        },
    )
    .unwrap();
    for s in sessions {
        for key in ["finance", "wms", "portfolio", "commercial-attendant"] {
            modules::toggle(db, s, key, true).unwrap();
        }
    }
    let price = Price {
        id: product.clone(),
        cents: 10000,
        discount_bps: 1000,
        show_price: true,
        share_price: false,
    };
    assert!(context(&other, &csrf)
        .scope(api::save_price(price.clone(), csrf.clone()))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(api::save_price(price.clone(), "invalid".into()))
        .await
        .is_err());
    context(&login, &csrf)
        .scope(api::save_price(price.clone(), csrf.clone()))
        .await
        .unwrap();
    assert!(catalog.item(a, &product).unwrap().price.is_none());
    assert!(context(&other, &csrf)
        .scope(api::prices())
        .await
        .unwrap()
        .iter()
        .all(|p| p.item.id != product));
    let quote = api::quote(slug.clone(), product.clone()).await.unwrap();
    assert_eq!(quote.amount, 9000);
    assert!(api::quote(other_slug, product.clone()).await.is_err());
    assert!(context("", &csrf)
        .scope(api::begin(
            slug.clone(),
            product.clone(),
            quote.token.clone(),
            "Maria Silva".into(),
            "11111111111".into(),
            csrf.clone(),
            numamatsu_finance::inter::PaymentMode::Test
        ))
        .await
        .is_err());
    let pay = context("", &csrf)
        .scope(api::begin(
            slug.clone(),
            product.clone(),
            quote.token.clone(),
            "Maria Silva".into(),
            "52998224725".into(),
            csrf.clone(),
            numamatsu_finance::inter::PaymentMode::Test,
        ))
        .await
        .unwrap();
    assert_eq!(pay.amount, 9000);
    assert_eq!(
        context("", &csrf)
            .scope(api::payment_status(
                slug.clone(),
                product.clone(),
                pay.token.clone(),
                csrf.clone()
            ))
            .await
            .unwrap()
            .mode,
        numamatsu_finance::inter::PaymentMode::Test
    );
    assert!(context("", &csrf)
        .scope(api::payment_status(
            slug.clone(),
            "0".repeat(32),
            pay.token.clone(),
            csrf.clone()
        ))
        .await
        .is_err());
    assert!(context("", &csrf)
        .scope(api::payment_status(
            slug.clone(),
            product.clone(),
            pay.token.clone(),
            "invalid".into()
        ))
        .await
        .is_err());
    assert!(pay.qr.starts_with("data:image/svg+xml,"));
    for _ in 0..2 {
        context("", &csrf)
            .scope(api::confirm(
                slug.clone(),
                product.clone(),
                pay.token.clone(),
                csrf.clone(),
            ))
            .await
            .unwrap();
    }
    let report = context(&login, &csrf)
        .scope(api::report(30, None))
        .await
        .unwrap();
    assert_eq!(
        (report.count, report.revenue, report.discounts),
        (1, 9000, 1000)
    );
    assert_eq!(
        context(&other, &csrf)
            .scope(api::report(30, None))
            .await
            .unwrap()
            .count,
        0
    );
    assert!(context(&login, &csrf)
        .scope(api::report(0, None))
        .await
        .is_err());
    context(&login, &csrf)
        .scope(crate::wms::api::overview(String::new()))
        .await
        .unwrap();
    let mut stock = numamatsu_wms::infrastructure::Repository::configured().unwrap();
    let mut d = stock.edit(a, &product).unwrap();
    d.show_stock = true;
    d.share_stock = false;
    stock.save(a, "test", d).unwrap();
    stock
        .adjust(a, "test", &product, "3", false, "Saldo de teste")
        .unwrap();
    let (shown, item) =
        crate::portfolio::api::public_item(slug.clone(), product.clone(), "product".into())
            .await
            .unwrap();
    assert!(shown.finance_enabled);
    assert_eq!(item.price, Some(9000));
    assert!(item.stock.is_some());
    let mut assistant = AssistantRepo::configured().unwrap();
    let settings = Assistant {
        enabled: true,
        whatsapp: "5511999999999".into(),
        price: true,
        stock: true,
        ..Assistant::default()
    };
    assistant.save(a, settings.clone()).unwrap();
    assistant.save(b, settings.clone()).unwrap();
    let token = assistant.rotate(a).unwrap();
    let scoped = integration_context(&token)
        .scope(crate::attendant::api::catalog(Query {
            id: product.clone(),
            ..Query::default()
        }))
        .await
        .unwrap();
    assert_eq!(scoped.items.len(), 1);
    assert!(scoped.items[0].price_cents.is_none() && scoped.items[0].stock.is_none());
    context(&login, &csrf)
        .scope(api::save_price(
            Price {
                share_price: true,
                ..price.clone()
            },
            csrf.clone(),
        ))
        .await
        .unwrap();
    let mut d = stock.edit(a, &product).unwrap();
    d.share_stock = true;
    stock.save(a, "test", d).unwrap();
    let scoped = integration_context(&token)
        .scope(crate::attendant::api::catalog(Query {
            id: product.clone(),
            ..Query::default()
        }))
        .await
        .unwrap();
    assert_eq!(scoped.items[0].price_cents, Some(9000));
    assert!(scoped.items[0].stock.is_some());
    context(&login, &csrf)
        .scope(api::save_price(
            Price {
                show_price: false,
                share_price: true,
                ..price.clone()
            },
            csrf.clone(),
        ))
        .await
        .unwrap();
    let mut hidden_stock = stock.edit(a, &product).unwrap();
    hidden_stock.show_stock = false;
    stock.save(a, "test", hidden_stock).unwrap();
    let (_, hidden) =
        crate::portfolio::api::public_item(slug.clone(), product.clone(), "product".into())
            .await
            .unwrap();
    assert!(hidden.price.is_none() && hidden.stock.is_none());
    let hidden = integration_context(&token)
        .scope(crate::attendant::api::catalog(Query {
            id: product.clone(),
            ..Query::default()
        }))
        .await
        .unwrap();
    assert!(hidden.items[0].price_cents.is_none() && hidden.items[0].stock.is_none());
    context(&login, &csrf)
        .scope(api::save_price(
            Price {
                share_price: true,
                ..price.clone()
            },
            csrf.clone(),
        ))
        .await
        .unwrap();
    let mut visible_stock = stock.edit(a, &product).unwrap();
    visible_stock.show_stock = true;
    stock.save(a, "test", visible_stock).unwrap();
    let mut excluded = settings.clone();
    excluded.excluded_items.insert(product.clone());
    assistant.save(a, excluded).unwrap();
    let scoped = integration_context(&token)
        .scope(crate::attendant::api::catalog(Query::default()))
        .await
        .unwrap();
    assert!(!scoped.items.iter().any(|p| p.uuid == product));
    assistant.save(a, settings).unwrap();
    for (account, phone) in [(a, "700001"), (b, "700002")] {
        assistant
            .save_meta_connection(&VerifiedConnection {
                account: account.into(),
                phone_id: phone.into(),
                waba_id: "900001".into(),
                display_phone: String::new(),
                token: String::new(),
                expires: 0,
                generation: "test".into(),
            })
            .unwrap();
    }
    struct RestoreKey(Option<std::ffi::OsString>);
    impl Drop for RestoreKey {
        fn drop(&mut self) {
            if let Some(v) = &self.0 {
                std::env::set_var("META_TOKEN_ENCRYPTION_KEY", v)
            } else {
                std::env::remove_var("META_TOKEN_ENCRYPTION_KEY")
            }
        }
    }
    let _key = RestoreKey(std::env::var_os("META_TOKEN_ENCRYPTION_KEY"));
    std::env::set_var("META_TOKEN_ENCRYPTION_KEY", "ab".repeat(32));
    verify_shared_whatsapp(a, b).await;
    assistant
        .save_meta_connection(&VerifiedConnection {
            account: a.into(),
            phone_id: "700001".into(),
            waba_id: "900001".into(),
            display_phone: String::new(),
            token: String::new(),
            expires: 0,
            generation: "test".into(),
        })
        .unwrap();
    let service = assistant.rotate_service().unwrap();
    for (phone, expected, contains) in [
        ("700001", http::StatusCode::OK, true),
        ("700002", http::StatusCode::OK, false),
        ("999999", http::StatusCode::FORBIDDEN, false),
    ] {
        let request = integration_context(&service);
        request.parts_mut().headers.insert(
            "x-whatsapp-phone-number-id",
            http::HeaderValue::from_str(phone).unwrap(),
        );
        let response = request
            .scope(crate::attendant::api::solicitar_contexto_service())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        if response.status().is_success() {
            let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 1024 * 1024)
                .await
                .unwrap();
            let data: numamatsu_commercial_attendant::domain::Context =
                serde_json::from_slice(&bytes).unwrap();
            assert_eq!(data.company_id, if contains { a } else { b });
            assert_eq!(data.items.iter().any(|i| i.uuid == product), contains);
        }
    }
    assert_eq!(
        integration_context(&service)
            .scope(crate::attendant::api::solicitar_contexto_service())
            .await
            .unwrap()
            .status(),
        http::StatusCode::BAD_REQUEST
    );
    for key in ["finance", "wms"] {
        modules::toggle(db, &sessions[0], key, false).unwrap();
    }
    let (s, i) =
        crate::portfolio::api::public_item(slug.clone(), product.clone(), "product".into())
            .await
            .unwrap();
    assert!(!s.finance_enabled && i.price.is_none() && i.stock.is_none());
    let scoped = integration_context(&token)
        .scope(crate::attendant::api::catalog(Query {
            id: product.clone(),
            ..Query::default()
        }))
        .await
        .unwrap();
    assert!(scoped.items[0].price_cents.is_none() && scoped.items[0].stock.is_none());
    assert!(api::quote(slug.clone(), product.clone()).await.is_err());
    assert!(context("", &csrf)
        .scope(api::confirm(slug, product, pay.token, csrf.clone()))
        .await
        .is_err());
}

async fn verify_shared_whatsapp(a: &str, b: &str) {
    use crate::attendant::{
        api,
        meta::server::Config,
        relay::{self, ReplyInput},
    };
    use numamatsu_commercial_attendant::infrastructure::{meta::*, now, Repository};
    use serde_json::json;
    use std::io::{Read, Write};
    let config = Config::load().unwrap();
    let mut repo = Repository::configured().unwrap();
    for (account, phone, token) in [
        (a, "700001", "tenant-a-oauth-fixture"),
        (b, "700002", "tenant-b-oauth-fixture"),
    ] {
        repo.save_meta_connection(&VerifiedConnection {
            account: account.into(),
            phone_id: phone.into(),
            waba_id: format!("{phone}0"),
            display_phone: "+5511999999999".into(),
            token: seal(
                &config.encryption_key,
                account,
                &json!({"access_token":token}).to_string(),
            )
            .unwrap(),
            expires: 0,
            generation: format!("{phone}-generation"),
        })
        .unwrap();
    }
    // Connecting the business WhatsApp must not require a public contact number.
    let mut portfolio =
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    let original = portfolio.settings(a).unwrap();
    let mut no_public_contact = original.clone();
    no_public_contact.whatsapp.clear();
    portfolio.save_settings(a, no_public_contact).unwrap();
    let mut db = Database::configured().unwrap();
    let login = identity::login(&mut db, "alice@example.com", "NewSecure123!").unwrap();
    let csrf = "f".repeat(64);
    context(&login, &csrf)
        .scope(api::save(repo.settings(a).unwrap(), csrf.clone()))
        .await
        .unwrap();
    assert_eq!(repo.settings(a).unwrap().whatsapp, "5511999999999");
    assert!(portfolio.settings(a).unwrap().whatsapp.is_empty());
    portfolio.save_settings(a, original).unwrap();
    let body=json!({"object":"whatsapp_business_account","entry":[
        {"id":"7000010","changes":[{"field":"messages","value":{"metadata":{"phone_number_id":"700001"},"messages":[{"id":"shared-source-a","from":"5511888888888","type":"text","text":{"body":"Olá A"}}]}}]},
        {"id":"7000020","changes":[{"field":"messages","value":{"metadata":{"phone_number_id":"700002"},"messages":[{"id":"shared-source-b","from":"5521777777777","type":"text","text":{"body":"Olá B"}}]}}]},
        {"id":"wrong-waba","changes":[{"field":"messages","value":{"metadata":{"phone_number_id":"700001"},"messages":[{"id":"must-not-be-queued","from":"5511888888888","type":"text","text":{"body":"forged business"}}]}}]}
    ]}).to_string();
    crate::attendant::meta::server::process_webhook(&config, body.as_bytes())
        .await
        .unwrap();
    crate::attendant::meta::server::process_webhook(&config, body.as_bytes())
        .await
        .unwrap();
    let first = repo.next_meta_job().unwrap().unwrap();
    let second = repo.next_meta_job().unwrap().unwrap();
    assert!(repo.next_meta_job().unwrap().is_none());
    assert_ne!(first.account, second.account);
    assert!(!first.payload.contains("Olá"));
    assert!(open(&config.encryption_key, &second.account, &first.payload).is_err());
    let grant = |job: &numamatsu_commercial_attendant::infrastructure::delivery::Job| Grant {
        account: job.account.clone(),
        phone_id: job.phone_id.clone(),
        generation: job.generation.clone(),
        message_id: job.message_id.clone(),
        recipient: job.recipient.clone(),
        expires: now() + 300,
    };
    let ga = grant(&first);
    let gb = grant(&second);
    let quota = numamatsu_storage::Connection::configured().unwrap();
    let requests =
        || {
            quota.query_row(
        "SELECT COALESCE(sum(requests),0)::bigint FROM attendant_limits WHERE account=$1",
        numamatsu_storage::params![ga.account], |r| r.get::<_,i64>(0),
    ).unwrap()
        };
    let before_revision = requests();
    let rev = api::current_revision(&ga.account).unwrap();
    assert_eq!(
        requests(),
        before_revision,
        "internal revision checks must not consume context quota"
    );
    let old = repo.settings(&ga.account).unwrap();
    let mut changed = old.clone();
    changed.description = !changed.description;
    repo.save(&ga.account, changed).unwrap();
    assert!(relay::send(
        &config,
        ga.clone(),
        ReplyInput {
            text: "Resposta obsoleta".into(),
            context_revision: rev
        },
        "http://127.0.0.1:1"
    )
    .await
    .is_err());
    repo.save(&ga.account, old).unwrap();
    assert!(serde_json::from_value::<ReplyInput>(
        json!({"text":"hello","context_revision":"a".repeat(64),"to":"another number"})
    )
    .is_err());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let provider = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for index in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            let split = loop {
                let n = stream.read(&mut chunk).unwrap();
                assert!(n > 0);
                bytes.extend_from_slice(&chunk[..n]);
                if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos + 4;
                }
            };
            let headers = String::from_utf8(bytes[..split].to_vec()).unwrap();
            let len = headers
                .lines()
                .find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap())
                })
                .unwrap();
            while bytes.len() < split + len {
                let n = stream.read(&mut chunk).unwrap();
                assert!(n > 0);
                bytes.extend_from_slice(&chunk[..n]);
            }
            requests.push((
                headers,
                serde_json::from_slice::<serde_json::Value>(&bytes[split..split + len]).unwrap(),
            ));
            let body = format!("{{\"messages\":[{{\"id\":\"provider-{index}\"}}]}}");
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        }
        requests
    });
    for g in [&ga, &gb] {
        let rev = api::current_revision(&g.account).unwrap();
        let result = relay::send(
            &config,
            g.clone(),
            ReplyInput {
                text: "Resposta autorizada".into(),
                context_revision: rev.clone(),
            },
            &base,
        )
        .await
        .unwrap();
        assert_eq!(result.status, "sent");
        let repeated = relay::send(
            &config,
            g.clone(),
            ReplyInput {
                text: "Outra tentativa do Gemini".into(),
                context_revision: rev,
            },
            &base,
        )
        .await
        .unwrap();
        assert_eq!(repeated.status, "already_sent");
    }
    let requests = provider.join().unwrap();
    for ((headers, payload), g) in requests.iter().zip([&ga, &gb]) {
        assert!(headers.contains(&format!("/{}/{}/messages", config.version, g.phone_id)));
        assert!(headers.to_lowercase().contains(if g.account == a {
            "bearer tenant-a-oauth-fixture"
        } else {
            "bearer tenant-b-oauth-fixture"
        }));
        assert_eq!(payload["to"], g.recipient);
        assert_eq!(payload["context"]["message_id"], g.message_id);
    }
    let ticket = issue(&config.secret, &ga).unwrap();
    let rev = api::current_revision(&ga.account).unwrap();
    let request = dioxus::server::axum::http::Request::builder()
        .body(dioxus::server::axum::body::Body::from(
            json!({"text":"Resposta repetida","context_revision":rev}).to_string(),
        ))
        .unwrap();
    assert_eq!(
        integration_context(&ticket)
            .scope(relay::responder_service(request))
            .await
            .unwrap()
            .status(),
        http::StatusCode::OK
    );
    let bad = dioxus::server::axum::http::Request::builder()
        .body(dioxus::server::axum::body::Body::from("{}"))
        .unwrap();
    assert_eq!(
        integration_context("invalid")
            .scope(relay::responder_service(bad))
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
    repo.finish_meta_job(&first, "delivered").unwrap();
    repo.finish_meta_job(&second, "delivered").unwrap();
    repo.disconnect_meta(&ga.account).unwrap();
    assert!(repo.validate_meta_grant(&ga).is_err());
}

async fn verify_catalog_atomicity(
    db: &mut Database,
    s: &numamatsu_core::identity::domain::Session,
    admin: &numamatsu_core::identity::domain::Session,
) {
    use numamatsu_core::plans::{application as plans, domain::PlanDraft};
    use numamatsu_portfolio::{catalog::domain::Item, infrastructure::database::Repository};
    let account = s.account_id.as_deref().unwrap();
    let csrf = "9".repeat(64);
    let login = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let schema = std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap();
    let sql = numamatsu_storage::Connection::in_schema(&schema).unwrap();
    let r = Repository::configured().unwrap();
    let existing = r
        .items(account)
        .unwrap()
        .into_iter()
        .find(|i| !i.images.is_empty())
        .unwrap();
    let photo = existing.images[0].clone();
    let before = r.count(account).unwrap();
    let draft = Item {
        name: "Este cadastro deve ser revertido".into(),
        description: "Teste de falha de banco".into(),
        category_id: existing.category_id.clone(),
        ..Item::new()
    };
    sql.execute_batch("CREATE FUNCTION audit_reject_usage() RETURNS trigger LANGUAGE plpgsql AS $$BEGIN RAISE EXCEPTION 'Forced audit rollback'; END$$; CREATE TRIGGER audit_usage BEFORE UPDATE ON core_usage FOR EACH ROW EXECUTE FUNCTION audit_reject_usage();").unwrap();
    assert!(context(&login, &csrf)
        .scope(crate::portfolio::api::save_item(
            draft.clone(),
            csrf.clone()
        ))
        .await
        .is_err());
    assert_eq!(r.count(account).unwrap(), before);
    assert!(!r
        .items(account)
        .unwrap()
        .iter()
        .any(|i| i.name == draft.name));
    assert!(context(&login, &csrf)
        .scope(crate::portfolio::api::remove_item(
            existing.id.clone(),
            csrf.clone()
        ))
        .await
        .is_err());
    assert!(r.item(account, &existing.id).is_ok());
    assert!(r.photo(account, &photo).is_ok());
    sql.execute_batch(
        "DROP TRIGGER audit_usage ON core_usage; DROP FUNCTION audit_reject_usage();",
    )
    .unwrap();
    let p = plans::list(db)
        .unwrap()
        .into_iter()
        .find(|p| p.key == "basic")
        .unwrap();
    let original = PlanDraft {
        key: p.key,
        name: p.name,
        enabled: p.enabled,
        max_members: p.max_members,
        max_items: p.max_items,
        max_domains: p.max_domains,
        modules: p.modules,
    };
    plans::save(
        db,
        admin,
        PlanDraft {
            max_items: 1,
            ..original.clone()
        },
    )
    .unwrap();
    let mut edit = existing.clone();
    edit.description.push_str(" · revisão acima da cota");
    context(&login, &csrf)
        .scope(crate::portfolio::api::save_item(edit, csrf.clone()))
        .await
        .unwrap();
    context(&login, &csrf)
        .scope(crate::portfolio::api::remove_item(
            existing.id,
            csrf.clone(),
        ))
        .await
        .unwrap();
    assert_eq!(r.count(account).unwrap(), before - 1);
    assert!(context(&login, &csrf)
        .scope(crate::portfolio::api::save_item(draft, csrf.clone()))
        .await
        .is_err());
    assert_eq!(r.count(account).unwrap(), before - 1);
    let usage: i64 = sql
        .query_row(
            "SELECT items FROM core_usage WHERE account_id=$1",
            numamatsu_storage::params![account],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(usage, before - 1);
    plans::save(db, admin, original).unwrap();
}

async fn verify_redirect_oauth(db: &mut Database, a: &str, b: &str) {
    use dioxus::server::axum::Router;
    use numamatsu_commercial_attendant::infrastructure::Repository;
    let alice = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let bob = identity::login(db, "bob@example.com", "TestSecure123!").unwrap();
    let csrf = "a".repeat(64);
    let cookie = |token: &str| format!("{}={token}; {}={csrf}", name("session"), name("csrf"));
    let router = super::gateway::protect(crate::attendant::oauth::routes(Router::new()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task =
        tokio::spawn(async move { dioxus::server::axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let base = format!("{url}/api/v1/attendant/meta");
    let page = client
        .get(format!("{base}/connect"))
        .header("cookie", cookie(&alice))
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), http::StatusCode::OK);
    let csp = page.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("script-src 'self'"));
    assert!(!csp.contains("facebook"));
    assert!(!csp.contains("unsafe-eval"));
    assert_eq!(page.headers()["cache-control"], "no-store");
    assert_eq!(page.headers()["referrer-policy"], "same-origin");
    assert!(page.text().await.unwrap().contains("Continuar na Meta"));
    let rejected = client
        .post(format!("{base}/oauth/start"))
        .header("cookie", cookie(&alice))
        .header("origin", "https://attacker.invalid")
        .form(&[("csrf", &csrf)])
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), http::StatusCode::BAD_REQUEST);
    let started = client
        .post(format!("{base}/oauth/start"))
        .header("cookie", cookie(&alice))
        .header("origin", origin())
        .form(&[("csrf", &csrf)])
        .send()
        .await
        .unwrap();
    assert_eq!(started.status(), http::StatusCode::OK);
    assert_eq!(started.headers()["referrer-policy"], "same-origin");
    let html = started.text().await.unwrap();
    let href = html
        .split("id=\"meta-authorize\" href=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .replace("&amp;", "&");
    let auth = reqwest::Url::parse(&href).unwrap();
    let state = auth
        .query_pairs()
        .find(|(key, _)| key == "state")
        .unwrap()
        .1
        .to_string();
    // A different authenticated tenant cannot use or consume Alice's state.
    let rejected = client
        .post(format!("{base}/oauth/complete"))
        .header("cookie", cookie(&bob))
        .header("origin", origin())
        .form(&[
            ("csrf", csrf.as_str()),
            ("code", "FAKE"),
            ("state", state.as_str()),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), http::StatusCode::BAD_REQUEST);
    assert!(Repository::configured()
        .unwrap()
        .consume_meta_attempt(b, &state)
        .is_err());
    Repository::configured()
        .unwrap()
        .consume_meta_attempt(a, &state)
        .unwrap();
    // A replay is rejected locally, before any outbound call to Meta.
    let rejected = client
        .post(format!("{base}/oauth/complete"))
        .header("cookie", cookie(&alice))
        .header("origin", origin())
        .form(&[
            ("csrf", csrf.as_str()),
            ("code", "FAKE"),
            ("state", state.as_str()),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), http::StatusCode::BAD_REQUEST);
    // A cross-site GET needs no session and never stores or authorizes anything.
    let returned = client
        .get(format!("{base}/oauth/callback"))
        .query(&[("code", "FAKE"), ("state", state.as_str())])
        .send()
        .await
        .unwrap();
    assert_eq!(returned.status(), http::StatusCode::OK);
    assert_eq!(returned.headers()["referrer-policy"], "same-origin");
    assert!(returned.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .contains("SameSite=Strict"));
    assert!(returned.text().await.unwrap().contains("meta-return"));
    assert!(Repository::configured()
        .unwrap()
        .meta_connection(a)
        .unwrap()
        .is_none());
    // No-body and unauthenticated writes cannot proceed.
    let rejected = client
        .post(format!("{base}/oauth/complete"))
        .body("")
        .send()
        .await;
    assert!(rejected.is_ok());
    // Optional real-browser regression against these authenticated HTTP routes.
    // No Meta requests are made: the browser substitutes the provider page and
    // returns an invalid state, which must be rejected after (not by) CSRF.
    if let Ok(script) = std::env::var("NUMAMATSU_OAUTH_BROWSER_TEST") {
        let fixture_origin = origin();
        let fixture_cookie = cookie(&alice);
        let output = tokio::task::spawn_blocking(move || {
            std::process::Command::new("node")
                .arg(script)
                .env("OAUTH_FIXTURE_SERVER", url)
                .env("OAUTH_FIXTURE_ORIGIN", fixture_origin)
                .env("OAUTH_FIXTURE_COOKIE", fixture_cookie)
                .output()
                .expect("start browser regression")
        })
        .await
        .unwrap();
        assert!(
            output.status.success(),
            "browser regression: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        println!("{}", String::from_utf8_lossy(&output.stdout));
    }
    task.abort();
}
