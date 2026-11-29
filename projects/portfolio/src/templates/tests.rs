use super::domain::*;
use crate::{infrastructure::database::Repository, publication::domain::Settings};
use std::collections::BTreeMap;
fn repo() -> Repository {
    let connection = numamatsu_storage::test_connection("template_studio").unwrap();
    connection
        .execute_batch(concat!(
            "BEGIN;",
            include_str!("../infrastructure/migrations/postgres/001.sql"),
            include_str!("../infrastructure/migrations/postgres/002.sql"),
            include_str!("../infrastructure/migrations/postgres/003.sql"),
            include_str!("../infrastructure/migrations/postgres/004.sql"),
            include_str!("../infrastructure/migrations/postgres/005.sql"),
            include_str!("../infrastructure/migrations/postgres/006.sql"),
            "COMMIT;"
        ))
        .unwrap();
    Repository {
        connection,
        root: std::env::temp_dir(),
    }
}
fn field(id: &str, source: &str, required: bool) -> Field {
    Field {
        id: id.into(),
        label: id.into(),
        kind: "text".into(),
        source: source.into(),
        required,
        ..Default::default()
    }
}
fn page(name: &str, slug: &str, file: &str, html: &str) -> Page {
    Page {
        info: PageInfo {
            name: name.into(),
            slug: slug.into(),
            file_name: file.into(),
            ..Default::default()
        },
        html: html.into(),
        nodes: vec![Node::Text("forged compiled content".into())],
    }
}
#[test]
fn html_compilation_rejects_duplicate_ids_and_removes_executable_content() {
    let html = r#"<!doctype html><html><head><style>.title{color:red}</style></head><body class="bg-slate-950"><h1 id="titulo" class="text-3xl md:text-6xl">Texto &amp; café</h1><img id="foto" src="javascript:alert(1)" onerror="alert(2)"><a href="sobre.html">Sobre</a><script>alert(3)</script><iframe src="https://example.com"></iframe></body></html>"#;
    let compiled = super::compiler::compile(html).unwrap();
    assert_eq!(compiled.ids, vec!["foto", "titulo"]);
    let nodes = serde_json::to_string(&compiled.nodes).unwrap();
    assert!(nodes.contains("bg-slate-950"));
    assert!(nodes.contains("md:text-6xl"));
    assert!(nodes.contains("Texto & café"));
    assert!(!nodes.contains("alert("));
    assert!(!nodes.contains("iframe"));
    assert!(!compiled.warnings.is_empty());
    assert!(super::compiler::compile("<h1 id='x'>A</h1><p id='x'>B</p>").is_err());
    assert!(super::compiler::compile(&"a".repeat(1024 * 1024 + 1)).is_err());
    assert!(
        super::compiler::compile(&("<div>".repeat(200) + "x" + &"</div>".repeat(200))).is_err()
    );
    let badcss=super::compiler::compile("<style>@import 'https://example.com';</style><p style='background:url(javascript:alert(1))'>x</p>").unwrap();
    assert!(!serde_json::to_string(&badcss.nodes)
        .unwrap()
        .contains("javascript"));
    for escaped in [
        r"<style>@\69mport 'https://evil.example';</style><p>x</p>",
        r"<p style='background:u\72l(https://evil.example)'>x</p>",
    ] {
        let result = super::compiler::compile(escaped).unwrap();
        assert!(!serde_json::to_string(&result.nodes)
            .unwrap()
            .contains("evil.example"));
    }
}
#[test]
fn templates_isolate_values_bind_ids_rewrite_links_and_fall_back_when_unavailable() {
    let mut repo = repo();
    let account = "a".repeat(32);
    let other = "b".repeat(32);
    for (owner, slug, name) in [
        (&account, "empresa-a", "Empresa A"),
        (&other, "empresa-b", "Empresa B"),
    ] {
        repo.save_settings(
            owner,
            Settings {
                slug: slug.into(),
                logo: name.into(),
                about: "História da empresa".into(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    let id = repo
        .save_template(Design {
            name: "Editorial".into(),
            fields: vec![
                field("titulo", "title", false),
                field("hero", "custom", true),
                field("id-ausente", "custom", true),
                field("catalogo", "catalog", false),
            ],
            ..Default::default()
        })
        .unwrap();
    let mut design = repo.template(&id).unwrap();
    design.enabled = true;
    assert!(repo.set_template_enabled(&id, true).is_err());
    let root=repo.save_template_page(&id,page("Início","","index.html","<h1 id='titulo'>Padrão</h1><p id='hero'>Hero</p><a href='about.html#equipe'>Sobre</a><div id='catalogo'></div>")).unwrap();
    let about = repo
        .save_template_page(
            &id,
            page(
                "História",
                "historia",
                "about.html",
                "<h1 id='titulo'>Padrão</h1><p id='hero'>Hero</p>",
            ),
        )
        .unwrap();
    assert!(repo
        .save_template_page(
            &id,
            page("Duplicada", "historia", "new.html", "<p>Outra</p>")
        )
        .is_err());
    repo.set_template_enabled(&id, design.enabled).unwrap();
    let mut stale = repo.template(&id).unwrap();
    stale.enabled = false;
    stale.description = "Edição de conteúdo".into();
    repo.save_template(stale).unwrap();
    assert!(repo.template(&id).unwrap().enabled);
    repo.set_template_enabled(&id, false).unwrap();
    repo.set_template_enabled(&id, true).unwrap();
    assert_eq!(repo.template(&id).unwrap().fields.len(), 4);
    assert!(repo.apply_template(&account, &id, BTreeMap::new()).is_err());
    repo.apply_template(
        &account,
        &id,
        BTreeMap::from([
            ("hero".into(), "<script>cliente A</script>".into()),
            ("titulo".into(), "Título forjado".into()),
            ("inventado".into(), "Segredo".into()),
        ]),
    )
    .unwrap();
    repo.apply_template(
        &other,
        &id,
        BTreeMap::from([("hero".into(), "Cliente B".into())]),
    )
    .unwrap();
    let settings = repo.settings(&account).unwrap();
    let document = repo
        .template_document(&account, &id, "", &settings, false)
        .unwrap()
        .unwrap();
    let nodes = serde_json::to_string(&document.nodes).unwrap();
    assert!(nodes.contains("Empresa A"));
    assert!(!nodes.contains("Empresa B"));
    assert!(!nodes.contains("Cliente B"));
    assert!(!nodes.contains("forged compiled content"));
    assert!(!nodes.contains("Título forjado"));
    assert!(nodes.contains("/p/empresa-a/historia#equipe"));
    assert!(nodes.contains("Catalog"));
    assert_eq!(
        repo.template_values(&account, &id)
            .unwrap()
            .get("hero")
            .unwrap(),
        "<script>cliente A</script>"
    );
    assert!(!repo
        .template_values(&account, &id)
        .unwrap()
        .contains_key("inventado"));
    assert_eq!(repo.templates(true).unwrap()[0].uses, 2);
    assert_eq!(repo.templates(false).unwrap()[0].uses, 0);
    assert!(repo.remove_template_page(&id, &root).is_err());
    let mut root_page = repo
        .template_pages(&id)
        .unwrap()
        .into_iter()
        .find(|p| p.info.id == root)
        .unwrap();
    root_page.info.slug = "outra".into();
    assert!(repo.save_template_page(&id, root_page).is_err());
    assert!(repo
        .template_document(&account, &id, "inexistente", &settings, false)
        .unwrap()
        .is_none());
    design.enabled = false;
    repo.set_template_enabled(&id, design.enabled).unwrap();
    assert!(repo.templates(false).unwrap().is_empty());
    assert!(repo
        .template_selection(&account)
        .unwrap()
        .template
        .is_none());
    assert!(repo.apply_template(&account, &id, BTreeMap::new()).is_err());
    assert!(repo
        .template_document(&account, &id, "", &settings, false)
        .unwrap()
        .is_none());
    assert!(repo
        .template_document(&account, &id, "", &settings, true)
        .unwrap()
        .is_some());
    design.enabled = true;
    repo.set_template_enabled(&id, design.enabled).unwrap();
    assert_eq!(
        repo.template_selection(&account).unwrap().template,
        Some(id.clone())
    );
    repo.apply_appearance(&account, "minimal", "ocean").unwrap();
    assert!(repo
        .template_selection(&account)
        .unwrap()
        .template
        .is_none());
    assert!(repo
        .template_values(&account, &id)
        .unwrap()
        .contains_key("hero"));
    repo.remove_template_page(&id, &about).unwrap();
    repo.remove_template(&id).unwrap();
    assert!(repo.templates(true).unwrap().is_empty());
    assert!(repo.template_selection(&other).unwrap().template.is_none());
    assert!(repo.template_values(&other, &id).unwrap().is_empty());
}
#[test]
fn image_and_link_fields_reject_executable_values_and_missing_ids_are_harmless() {
    let mut design = Design {
        name: "Links".into(),
        fields: vec![Field {
            id: "foto".into(),
            label: "Imagem".into(),
            kind: "image".into(),
            source: "custom".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(design.clone().validate().is_ok());
    design.fields[0].default_value = "javascript:alert(1)".into();
    assert!(design.clone().validate().is_err());
    for value in [
        "javascript:alert(1)",
        "//example.com",
        "https://example.com\nX",
        r"/\evil",
    ] {
        assert!(!safe_url(value));
    }
    let mut nodes = super::compiler::compile("<p id='nao-existe'>Preservado</p>")
        .unwrap()
        .nodes;
    let before = nodes.clone();
    populate(
        &mut nodes,
        &design,
        &BTreeMap::new(),
        &Settings::default(),
        &[],
    );
    assert_eq!(nodes, before);
    assert!(slug("../x").is_err());
    assert!(slug("produtos").is_err());
    assert_eq!(slug("/sobre/").unwrap(), "sobre");
}

#[test]
fn whatsapp_binding_uses_the_company_contact_link_and_empty_fields_clear_placeholders() {
    let mut nodes = super::compiler::compile(
        "<a id='whatsapp' href='#'>Contato</a><p id='vazio'>Texto de exemplo</p>",
    )
    .unwrap()
    .nodes;
    let design = Design {
        name: "Contato".into(),
        fields: vec![
            Field {
                id: "whatsapp".into(),
                label: "WhatsApp".into(),
                source: "whatsapp".into(),
                kind: "link".into(),
                ..Default::default()
            },
            field("vazio", "custom", false),
        ],
        ..Default::default()
    };
    let settings = Settings {
        slug: "empresa".into(),
        whatsapp: "5511999999999".into(),
        ..Default::default()
    };
    populate(&mut nodes, &design, &BTreeMap::new(), &settings, &[]);
    let json = serde_json::to_string(&nodes).unwrap();
    assert!(json.contains("https://wa.me/5511999999999?text="));
    assert!(!json.contains("Texto de exemplo"));
}

#[test]
fn default_models_are_complete_and_do_not_overwrite_admin_changes_or_deletions() {
    let mut repo = repo();
    {
        let tx = repo.connection.transaction().unwrap();
        super::defaults::seed(&tx).unwrap();
        tx.commit().unwrap();
    }
    let models = repo.templates(true).unwrap();
    assert_eq!(models.len(), 2);
    for model in &models {
        assert!(model.design.enabled);
        assert_eq!(
            model
                .pages
                .iter()
                .map(|p| p.slug.as_str())
                .collect::<Vec<_>>(),
            vec!["", "contato", "detalhes", "sobre"]
        );
        assert!(!model.design.fields.is_empty());
        for page in repo.template_pages(&model.design.id).unwrap() {
            assert!(!page.nodes.is_empty());
            assert!(!page.info.ids.is_empty());
            assert!(page.info.warnings.is_empty(), "{:?}", page.info.warnings);
        }
    }
    let mut changed = models[0].design.clone();
    changed.name = "Nome editado".into();
    repo.save_template(changed).unwrap();
    repo.remove_template(&models[1].design.id).unwrap();
    let tx = repo.connection.transaction().unwrap();
    super::defaults::seed(&tx).unwrap();
    tx.commit().unwrap();
    let models = repo.templates(true).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].design.name, "Nome editado");
}

#[test]
fn item_detail_model_is_unique_scoped_and_added_to_existing_defaults_once() {
    let mut repo = repo();
    {
        let tx = repo.connection.transaction().unwrap();
        super::defaults::seed(&tx).unwrap();
        tx.commit().unwrap();
    }
    let models = repo.templates(true).unwrap();
    assert!(models
        .iter()
        .all(|m| m.pages.iter().filter(|p| p.item_detail).count() == 1));
    let model = &models[0];
    let account = "1".repeat(32);
    let other = "2".repeat(32);
    let settings = Settings {
        slug: "empresa-detalhes".into(),
        logo: "Empresa A".into(),
        ..Default::default()
    };
    repo.save_settings(&account, settings.clone()).unwrap();
    repo.apply_template(&account, &model.design.id, BTreeMap::new())
        .unwrap();
    let document = repo
        .template_item_document(&account, &settings)
        .unwrap()
        .unwrap();
    assert!(serde_json::to_string(&document.nodes)
        .unwrap()
        .contains("ItemDetails"));
    assert!(repo
        .template_item_document(&other, &settings)
        .unwrap()
        .is_none());
    let mut duplicate = page(
        "Duplicada",
        "outro-item",
        "outro-item.html",
        "<div id='dados-item'></div>",
    );
    duplicate.info.item_detail = true;
    assert!(repo
        .save_template_page(&model.design.id, duplicate)
        .unwrap_err()
        .contains("já tem uma página de detalhes"));
    repo.set_template_enabled(&model.design.id, false).unwrap();
    assert!(repo
        .template_item_document(&account, &settings)
        .unwrap()
        .is_none());
    // Simulate an existing installation from before detail-page support.
    let old = &models[1];
    repo.connection.execute("DELETE FROM portfolio_template_pages WHERE template=$1 AND info->>'item_detail'='true'",numamatsu_storage::params![old.design.id]).unwrap();
    let mut edited = repo.template(&old.design.id).unwrap();
    edited.name = "Modelo alterado pelo administrador".into();
    repo.save_template(edited).unwrap();
    repo.connection
        .execute(
            "DELETE FROM portfolio_template_defaults WHERE version=2",
            numamatsu_storage::params![],
        )
        .unwrap();
    {
        let tx = repo.connection.transaction().unwrap();
        super::defaults::seed(&tx).unwrap();
        tx.commit().unwrap();
    }
    assert_eq!(
        repo.template(&old.design.id).unwrap().name,
        "Modelo alterado pelo administrador"
    );
    assert_eq!(
        repo.template_page_infos(&old.design.id)
            .unwrap()
            .iter()
            .filter(|p| p.item_detail)
            .count(),
        1
    );
}

#[test]
fn category_binding_preserves_container_and_uses_selection_or_default_without_a_general_fallback() {
    let mut category = field("lista-mesas", "category_catalog", true);
    category.default_value = "c".repeat(32);
    let design = Design {
        name: "Categorias".into(),
        fields: vec![category],
        ..Default::default()
    }
    .validate()
    .unwrap();
    let mut nodes = super::compiler::compile(
        "<section id='lista-mesas' class='grid grid-cols-4'><p>Static example</p></section>",
    )
    .unwrap()
    .nodes;
    populate(
        &mut nodes,
        &design,
        &BTreeMap::new(),
        &Settings::default(),
        &[],
    );
    let serialized = serde_json::to_string(&nodes).unwrap();
    assert!(serialized.contains("CategoryCatalog"));
    assert!(serialized.contains(&"c".repeat(32)));
    assert!(serialized.contains("grid-cols-4"));
    assert!(!serialized.contains("Static example"));
    let mut nodes = super::compiler::compile("<div id='lista-mesas'></div>")
        .unwrap()
        .nodes;
    populate(
        &mut nodes,
        &design,
        &BTreeMap::from([("lista-mesas".into(), "d".repeat(32))]),
        &Settings::default(),
        &[],
    );
    assert!(serde_json::to_string(&nodes)
        .unwrap()
        .contains(&"d".repeat(32)));
    let mut nodes = super::compiler::compile("<div id='lista-mesas'></div>")
        .unwrap()
        .nodes;
    populate(
        &mut nodes,
        &design,
        &BTreeMap::from([("lista-mesas".into(), "Old text field".into())]),
        &Settings::default(),
        &[],
    );
    assert!(serde_json::to_string(&nodes)
        .unwrap()
        .contains(&"c".repeat(32)));
    assert_eq!(
        serde_json::from_str::<Node>("\"Catalog\"").unwrap(),
        Node::Catalog
    );
}

#[test]
fn applying_a_category_list_requires_an_existing_category_of_the_account() {
    use crate::catalog::domain::Category;
    let mut repo = repo();
    let account = "a".repeat(32);
    let other = "b".repeat(32);
    repo.save_settings(
        &account,
        Settings {
            slug: "category-page".into(),
            logo: "Company".into(),
            ..Default::default()
        },
    )
    .unwrap();
    repo.save_category(
        &account,
        Category {
            name: "Mesas".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let own = repo.categories(&account).unwrap()[0].id.clone();
    repo.save_category(
        &other,
        Category {
            name: "Foreign".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let foreign = repo.categories(&other).unwrap()[0].id.clone();
    let id = repo
        .save_template(Design {
            name: "Category lists".into(),
            fields: vec![field("list", "category_catalog", true)],
            ..Default::default()
        })
        .unwrap();
    repo.save_template_page(&id, page("Home", "", "index.html", "<div id='list'></div>"))
        .unwrap();
    repo.set_template_enabled(&id, true).unwrap();
    assert!(repo.apply_template(&account, &id, BTreeMap::new()).is_err());
    assert!(repo
        .apply_template(&account, &id, BTreeMap::from([("list".into(), foreign)]))
        .is_err());
    repo.apply_template(
        &account,
        &id,
        BTreeMap::from([("list".into(), own.clone())]),
    )
    .unwrap();
    let document = repo
        .template_document(&account, &id, "", &repo.settings(&account).unwrap(), false)
        .unwrap()
        .unwrap();
    assert!(serde_json::to_string(&document.nodes)
        .unwrap()
        .contains(&own));
}
