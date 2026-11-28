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
            // Exercise the same API used by the domain screen, without a subscription.
            crate::portfolio::api::save_settings(
                numamatsu_portfolio::publication::domain::Settings {
                    slug: "sem-planos".into(),
                    logo: "Milacan".into(),
                    ..Default::default()
                },
                csrf.clone(),
            )
            .await
            .unwrap();
            let host = "sem-plano.loja.com".to_owned();
            assert!(
                crate::portfolio::domains::add(host.clone(), "invalid".into())
                    .await
                    .is_err()
            );
            crate::portfolio::domains::add(host.clone(), csrf.clone())
                .await
                .unwrap();
            crate::portfolio::domains::add("segundo.loja.com".into(), csrf.clone())
                .await
                .unwrap();
            let (domains, _, _, _) = crate::portfolio::domains::list().await.unwrap();
            assert_eq!(domains.len(), 2);
            let entry = domains.iter().find(|d| d.host == host).unwrap();
            let tls = context("", "");
            tls.parts_mut().uri = format!("/api/v1/domains/allow-tls?domain={host}")
                .parse()
                .unwrap();
            assert_eq!(
                tls.clone()
                    .scope(crate::portfolio::domains::allow_tls())
                    .await
                    .unwrap()
                    .status(),
                403
            );
            // Simulate successful DNS proof; this test must not depend on public DNS.
            let account = sessions[0].account_id.as_deref().unwrap();
            let repo =
                numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
            repo.verify_domain(account, &entry.host, &entry.token, true)
                .unwrap();
            assert_eq!(
                tls.scope(crate::portfolio::domains::allow_tls())
                    .await
                    .unwrap()
                    .status(),
                200
            );
            let site_context = context("", "");
            site_context
                .parts_mut()
                .headers
                .insert(http::header::HOST, host.parse().unwrap());
            let site = site_context
                .scope(crate::portfolio::domains::current_site())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(site.slug, "sem-planos");
            crate::portfolio::domains::remove(host, csrf.clone())
                .await
                .unwrap();
            crate::portfolio::domains::remove("segundo.loja.com".into(), csrf.clone())
                .await
                .unwrap();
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
    // A global template editor has full template control without an account or admin role.
    numamatsu_core::identity::infrastructure::use_cases::provision_template_editor(
        &mut db,
        "template_robot",
        "TemplateSecure123!",
    )
    .unwrap();
    let editor_login = identity::login(&mut db, "template_robot", "TemplateSecure123!").unwrap();
    context(&editor_login, &csrf)
        .scope(async {
            use numamatsu_portfolio::templates::domain::{Design, Page, PageInfo};
            let api = crate::template_studio::api::admin_templates()
                .await
                .unwrap();
            assert!(!api.is_empty());
            assert!(crate::template_studio::api::save_design(
                Design {
                    name: "Invalid CSRF".into(),
                    ..Default::default()
                },
                "invalid".into()
            )
            .await
            .is_err());
            let id = crate::template_studio::api::save_design(
                Design {
                    name: "Automation template".into(),
                    ..Default::default()
                },
                csrf.clone(),
            )
            .await
            .unwrap();
            let page = crate::template_studio::api::save_page(
                id.clone(),
                Page {
                    info: PageInfo {
                        name: "Home".into(),
                        file_name: "index.html".into(),
                        ..Default::default()
                    },
                    html: "<h1 id='hero'>Hello</h1>".into(),
                    ..Default::default()
                },
                csrf.clone(),
            )
            .await
            .unwrap();
            let mut design = crate::template_studio::api::admin_templates()
                .await
                .unwrap()
                .into_iter()
                .find(|d| d.design.id == id)
                .unwrap()
                .design;
            design.description = "Updated by editor".into();
            crate::template_studio::api::save_design(design, csrf.clone())
                .await
                .unwrap();
            let mut stored = crate::template_studio::api::admin_page(id.clone(), page.clone())
                .await
                .unwrap();
            stored.html = "<h1 id='hero'>Updated</h1>".into();
            crate::template_studio::api::save_page(id.clone(), stored, csrf.clone())
                .await
                .unwrap();
            crate::template_studio::api::set_available(id.clone(), true, csrf.clone())
                .await
                .unwrap();
            let (_, settings, categories, items) =
                crate::template_studio::api::preview_document(id.clone(), String::new())
                    .await
                    .unwrap();
            assert_eq!(settings.slug, "previa");
            assert!(categories.is_empty() && items.is_empty());
            assert!(crate::administration::api::users(String::new(), 0)
                .await
                .is_err());
            assert!(crate::administration::api::accounts(0).await.is_err());
            assert!(
                crate::modules::api::global_toggle("portfolio".into(), true, csrf.clone())
                    .await
                    .is_err()
            );
            assert!(
                crate::finance::admin::configuration(sessions[0].account_id.clone().unwrap())
                    .await
                    .is_err()
            );
            crate::template_studio::api::set_available(id.clone(), false, csrf.clone())
                .await
                .unwrap();
            crate::template_studio::api::delete_page(id.clone(), page, csrf.clone())
                .await
                .unwrap();
            crate::template_studio::api::delete_design(id, csrf.clone())
                .await
                .unwrap();
        })
        .await;
    identity::logout(&mut db, &editor_login).unwrap();
    let account = sessions[0].account_id.clone().unwrap();
    assert!(context(&tokens[0], &csrf)
        .scope(crate::finance::admin::bind_company(
            account.clone(),
            csrf.clone()
        ))
        .await
        .is_err());
    assert!(context(&setup_token, &setup_csrf)
        .scope(crate::finance::admin::bind_company(
            account.clone(),
            "invalid".into()
        ))
        .await
        .is_err());
    context(&setup_token, &setup_csrf)
        .scope(crate::finance::admin::bind_company(
            account.clone(),
            setup_csrf.clone(),
        ))
        .await
        .unwrap();
    assert!(context(&setup_token, &setup_csrf)
        .scope(crate::finance::admin::bind_company(
            sessions[1].account_id.clone().unwrap(),
            setup_csrf.clone()
        ))
        .await
        .is_err());
    assert!(context(&tokens[0], &csrf)
        .scope(crate::finance::admin::configuration(account.clone()))
        .await
        .is_err());
    assert!(context(&setup_token, &setup_csrf)
        .scope(crate::finance::admin::configuration(
            sessions[1].account_id.clone().unwrap()
        ))
        .await
        .is_err());
    let error = context(&setup_token, &setup_csrf)
        .scope(crate::finance::admin::save(
            account.clone(),
            numamatsu_finance::inter::Configuration::default(),
            setup_csrf.clone(),
            "StrongSecure123!".into(),
            String::new(),
        ))
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("autenticador"),
        "A forged Test configuration must still require production MFA"
    );
    assert!(
        !numamatsu_finance::inter::service::status(&account)
            .unwrap()
            .production_charges_enabled
    );
    verify_public_portfolio_pages(&mut db, &sessions, &admin).await;
    verify_attendant(&mut db, &sessions, &admin).await;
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
    let photo_context = |item: &str, image: &str| {
        let request = context("", "");
        request.parts_mut().uri =
            format!("/api/v1/portfolio/photo?slug=public-first&item={item}&image={image}")
                .parse()
                .unwrap();
        request
    };
    let response = photo_context(&ids[0], &images[0])
        .scope(api::photo_image())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/webp");
    assert_eq!(response.headers()["cache-control"], "no-store");
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert!(bytes.starts_with(b"RIFF"));
    for invalid_query in [
        "",
        "?slug=public-first&item=invalid&image=invalid",
        "?slug=public-first&slug=public-second&item=invalid&image=invalid",
    ] {
        let request = context("", "");
        request.parts_mut().uri = format!("/api/v1/portfolio/photo{invalid_query}")
            .parse()
            .unwrap();
        assert_eq!(
            request.scope(api::photo_image()).await.unwrap().status(),
            404
        );
    }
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
        assert_eq!(
            photo_context(item, image)
                .scope(api::photo_image())
                .await
                .unwrap()
                .status(),
            404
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
    let legacy_login = identity::login(db, "bob@example.com", "TestSecure123!").unwrap();
    let legacy_csrf = "8".repeat(64);
    assert!(context(&legacy_login, &legacy_csrf)
        .scope(api::overview())
        .await
        .is_err());
    assert!(context(&legacy_login, &legacy_csrf)
        .scope(api::rotate(legacy_csrf.clone()))
        .await
        .is_err());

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
    // The service key uses the same filtered projection, without Meta configuration or connection.
    let service_key = repo.rotate_service().unwrap();
    let response = integration_context(&service_key)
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
    assert!(projected
        .items
        .iter()
        .all(|i| i.price_cents.is_none() && i.stock.is_none()));
    repo.save(
        a,
        Settings {
            excluded_items: [projected.items[0].uuid.clone()].into_iter().collect(),
            ..settings.clone()
        },
    )
    .unwrap();
    let response = integration_context(&service_key)
        .scope(api::solicitar_contexto_service())
        .await
        .unwrap();
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 5 * 1024 * 1024)
        .await
        .unwrap();
    let filtered: Context = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(filtered.items.len(), 1);
    assert!(!filtered
        .items
        .iter()
        .any(|i| i.uuid == projected.items[0].uuid));
    repo.save(
        a,
        Settings {
            enabled: false,
            ..settings.clone()
        },
    )
    .unwrap();
    assert_eq!(
        integration_context(&service_key)
            .scope(api::solicitar_contexto_service())
            .await
            .unwrap()
            .status(),
        http::StatusCode::FORBIDDEN
    );
    repo.save(a, settings.clone()).unwrap();
    verify_context_http(&service_key, a).await;
    repo.revoke_service().unwrap();
    assert_eq!(
        integration_context(&service_key)
            .scope(api::solicitar_contexto_service())
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        integration_context("nmc_removed_meta_grant")
            .scope(api::solicitar_contexto_service())
            .await
            .unwrap()
            .status(),
        http::StatusCode::UNAUTHORIZED
    );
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
    assert!(
        integration_context(&other)
            .scope(api::catalog(Query::default()))
            .await
            .is_err(),
        "Only Milacan can obtain agent context"
    );
    let portfolio =
        numamatsu_portfolio::infrastructure::database::Repository::configured().unwrap();
    let foreign = numamatsu_commercial_attendant::domain::catalog(
        &settings,
        &portfolio.settings(b).unwrap(),
        &portfolio.items(b).unwrap(),
        &Query::default(),
    )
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
    for (uuid, expected, scoped) in [(&catalog.items[0].uuid, 1_usize, &key)] {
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
    use numamatsu_core::module_access::application as modules;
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
        infrastructure::Repository as AssistantRepo,
    };
    use numamatsu_core::module_access::application as modules;
    use numamatsu_finance::domain::Price;
    let a = sessions[0].account_id.as_deref().unwrap();
    let b = sessions[1].account_id.as_deref().unwrap();
    let login = identity::login(db, "alice@example.com", "NewSecure123!").unwrap();
    let other = identity::login(db, "bob@example.com", "TestSecure123!").unwrap();
    let csrf = "e".repeat(64);
    assert!(context("", &csrf)
        .scope(api::prices(Default::default()))
        .await
        .is_err());
    assert!(context(&login, &csrf)
        .scope(api::prices(Default::default()))
        .await
        .is_err());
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
        .scope(api::prices(Default::default()))
        .await
        .unwrap()
        .0
        .iter()
        .all(|p| p.item.id != product));
    assert!(
        api::quote(slug.clone(), product.clone()).await.is_err(),
        "No simulated checkout before real Inter credentials"
    );
    assert!(api::quote(other_slug, product.clone()).await.is_err());
    let rejected_token = "a".repeat(32);
    assert!(context("", &csrf)
        .scope(api::begin(
            slug.clone(),
            product.clone(),
            rejected_token.clone(),
            "Maria Silva".into(),
            "52998224725".into(),
            csrf.clone(),
            numamatsu_finance::inter::PaymentMode::Test
        ))
        .await
        .is_err());
    assert!(context("", &csrf)
        .scope(api::confirm(
            slug.clone(),
            product.clone(),
            rejected_token.clone(),
            csrf.clone()
        ))
        .await
        .is_err());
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
    let service = assistant.rotate_service().unwrap();
    for phone in ["700001", "700002", "999999"] {
        let request = integration_context(&service);
        request.parts_mut().headers.insert(
            "x-whatsapp-phone-number-id",
            http::HeaderValue::from_str(phone).unwrap(),
        );
        assert_eq!(
            request
                .scope(crate::attendant::api::solicitar_contexto_service())
                .await
                .unwrap()
                .status(),
            http::StatusCode::BAD_REQUEST
        );
    }
    let response = integration_context(&service)
        .scope(crate::attendant::api::solicitar_contexto_service())
        .await
        .unwrap();
    assert_eq!(response.status(), http::StatusCode::OK);
    let bytes = dioxus::server::axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let data: numamatsu_commercial_attendant::domain::Context =
        serde_json::from_slice(&bytes).unwrap();
    assert_eq!(data.company_id, a);
    assert!(data.items.iter().any(|i| i.uuid == product));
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
        .scope(api::confirm(slug, product, rejected_token, csrf.clone()))
        .await
        .is_err());
}

async fn verify_catalog_atomicity(
    db: &mut Database,
    s: &numamatsu_core::identity::domain::Session,
    _admin: &numamatsu_core::identity::domain::Session,
) {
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
    // Earlier fixtures seed directly through the module repository, outside the host.
    // Initialize usage once; host mutations must maintain it by delta, not recount it.
    numamatsu_core::module_registry::report_items(db, account, before).unwrap();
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
    context(&login, &csrf)
        .scope(crate::portfolio::api::save_item(draft, csrf.clone()))
        .await
        .unwrap();
    assert_eq!(r.count(account).unwrap(), before);
    let usage: i64 = sql
        .query_row(
            "SELECT items FROM core_usage WHERE account_id=$1",
            numamatsu_storage::params![account],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(usage, before);
}

async fn verify_context_http(key: &str, account: &str) {
    use dioxus::server::{DioxusRouterExt, FullstackState};
    let router = super::gateway::protect(
        dioxus::server::axum::Router::new()
            .register_server_functions()
            .with_state(FullstackState::headless()),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/api/v1/attendant/solicitar-contexto-service",
        listener.local_addr().unwrap()
    );
    let task =
        tokio::spawn(async move { dioxus::server::axum::serve(listener, router).await.unwrap() });
    let client = reqwest::Client::new();
    let removed = url.replace("/solicitar-contexto-service", "/meta/webhook");
    assert_eq!(
        client.get(removed).send().await.unwrap().status(),
        http::StatusCode::NOT_FOUND
    );
    let removed = url.replace("/solicitar-contexto-service", "/responder-service");
    assert_eq!(
        client.post(removed).send().await.unwrap().status(),
        http::StatusCode::NOT_FOUND
    );
    let rejected = client.post(&url).send().await.unwrap();
    assert_eq!(rejected.status(), http::StatusCode::UNAUTHORIZED);
    let response = client.post(&url).bearer_auth(key).send().await.unwrap();
    assert_eq!(response.status(), http::StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let data: numamatsu_commercial_attendant::domain::Context = response.json().await.unwrap();
    assert_eq!(data.company_id, account);
    assert_eq!(data.items.len(), 2);
    assert!(data
        .items
        .iter()
        .all(|i| i.price_cents.is_none() && i.stock.is_none()));
    // A small requested page must expose a cursor, not silently truncate.
    let first: numamatsu_commercial_attendant::domain::Context = client
        .post(&url)
        .query(&[("limit", "1")])
        .bearer_auth(key)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(first.items.len(), 1);
    let cursor = first.next_cursor.unwrap();
    let second: numamatsu_commercial_attendant::domain::Context = client
        .post(&url)
        .query(&[("limit", "1"), ("cursor", cursor.as_str())])
        .bearer_auth(key)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(second.items.len(), 1);
    assert_ne!(first.items[0].uuid, second.items[0].uuid);
    assert!(second.next_cursor.is_none());
    assert!(second.items[0].price_cents.is_none());
    let invalid = client
        .post(&url)
        .query(&[("cursor", "invalid")])
        .bearer_auth(key)
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), http::StatusCode::BAD_REQUEST);
    let invalid = client
        .post(&url)
        .query(&[("limit", "101")])
        .bearer_auth(key)
        .send()
        .await
        .unwrap();
    assert_eq!(invalid.status(), http::StatusCode::BAD_REQUEST);
    task.abort();
}
