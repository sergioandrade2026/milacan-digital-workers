use super::{compiler, domain::*};
use crate::infrastructure::database::error;
use numamatsu_storage::{params, Transaction};

/// Versioned, transactional seed: later edits and deletions belong to administrators.
pub(crate) fn seed(tx: &Transaction<'_>) -> Result<(), String> {
    let seeded: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM portfolio_template_defaults WHERE version=1)",
            params![],
            |r| r.get(0),
        )
        .map_err(error)?;
    if seeded {
        return Ok(());
    }
    let models = [
        (
            "a9fd108ca2714bd2b71ce845ee720001",
            "Executivo",
            "Azul profundo, destaques luminosos e uma apresentação marcante.",
            [
                include_str!("defaults/executive-index.html"),
                include_str!("defaults/executive-sobre.html"),
                include_str!("defaults/executive-contato.html"),
            ],
        ),
        (
            "a9fd108ca2714bd2b71ce845ee720002",
            "Minimalista",
            "Tons acolhedores, espaço e elegância para valorizar seu trabalho.",
            [
                include_str!("defaults/minimal-index.html"),
                include_str!("defaults/minimal-sobre.html"),
                include_str!("defaults/minimal-contato.html"),
            ],
        ),
    ];
    for (key, name, description, htmls) in models {
        let fields = [
            ("marca", "Marca", "title", "text", ""),
            ("titulo", "Nome da empresa", "title", "text", ""),
            (
                "chamada",
                "Mensagem de apresentação",
                "custom",
                "multiline",
                "Qualidade em cada detalhe. Conheça o que fazemos para você.",
            ),
            ("sobre", "Sobre a empresa", "about", "multiline", ""),
            (
                "contato",
                "Informações de contato",
                "contact",
                "multiline",
                "",
            ),
            ("whatsapp", "WhatsApp", "whatsapp", "link", ""),
            ("menu", "Menu de páginas", "navigation", "text", ""),
            ("catalogo", "Catálogo", "catalog", "text", ""),
            ("rodape", "Direitos autorais", "title", "text", ""),
        ]
        .into_iter()
        .map(|(id, label, source, kind, default_value)| Field {
            id: id.into(),
            label: label.into(),
            source: source.into(),
            kind: kind.into(),
            default_value: default_value.into(),
            required: false,
        })
        .collect();
        let design = Design {
            id: key.into(),
            name: name.into(),
            description: description.into(),
            enabled: true,
            fields,
        }
        .validate()?;
        tx.execute(
            "INSERT INTO portfolio_templates(id,data) VALUES($1,$2)",
            params![key, serde_json::to_string(&design).map_err(error)?],
        )
        .map_err(error)?;
        for (index, ((name, slug, file), html)) in [
            ("Início", "", "index.html"),
            ("Sobre", "sobre", "sobre.html"),
            ("Contato", "contato", "contato.html"),
        ]
        .into_iter()
        .zip(htmls)
        .enumerate()
        {
            let compiled = compiler::compile(html)?;
            let page = Page {
                info: PageInfo {
                    revision: numamatsu_storage::checksum(html),
                    id: format!("{}{:02}", &key[..30], index),
                    name: name.into(),
                    slug: slug.into(),
                    file_name: file.into(),
                    ids: compiled.ids,
                    warnings: compiled.warnings,
                },
                html: html.into(),
                nodes: compiled.nodes,
            };
            tx.execute(
                "INSERT INTO portfolio_template_pages(template,id,slug,data) VALUES($1,$2,$3,$4)",
                params![
                    key,
                    page.info.id,
                    slug,
                    serde_json::to_string(&page).map_err(error)?
                ],
            )
            .map_err(error)?;
        }
    }
    tx.execute(
        "INSERT INTO portfolio_template_defaults VALUES(1)",
        params![],
    )
    .map_err(error)?;
    Ok(())
}
