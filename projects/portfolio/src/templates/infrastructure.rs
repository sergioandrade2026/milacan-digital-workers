use super::domain::*;
use crate::catalog::domain::{text, valid_id};
use crate::infrastructure::database::{error, id, Repository};
use numamatsu_storage::{params, OptionalExtension};
use std::collections::BTreeMap;

fn decode<T: serde::de::DeserializeOwned>(value: &str) -> Result<T, String> {
    serde_json::from_str(value).map_err(error)
}
fn encode(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(error)
}
impl Repository {
    pub fn template(&self, key: &str) -> Result<Design, String> {
        valid_id(key)?;
        let data: String = self
            .connection
            .query_row(
                "SELECT data FROM portfolio_templates WHERE id=$1",
                params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        decode(&data)
    }
    pub fn template_pages(&self, key: &str) -> Result<Vec<Page>, String> {
        valid_id(key)?;
        let data = self
            .connection
            .prepare("SELECT data FROM portfolio_template_pages WHERE template=$1 ORDER BY slug,id")
            .map_err(error)?
            .query_map(params![key], |r| r.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        data.iter().map(|s| decode(s)).collect()
    }
    pub fn template_page_infos(&self, key: &str) -> Result<Vec<PageInfo>, String> {
        valid_id(key)?;
        let data=self.connection.prepare("SELECT info::text FROM portfolio_template_pages WHERE template=$1 ORDER BY slug,id").map_err(error)?.query_map(params![key],|r|r.get::<_,String>(0)).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)?;
        data.iter().map(|s| decode(s)).collect()
    }
    pub fn template_page(&self, key: &str, page: &str) -> Result<Page, String> {
        valid_id(key)?;
        valid_id(page)?;
        let data: String = self
            .connection
            .query_row(
                "SELECT data FROM portfolio_template_pages WHERE template=$1 AND id=$2",
                params![key, page],
                |r| r.get(0),
            )
            .map_err(error)?;
        decode(&data)
    }
    pub fn templates(&self, admin: bool) -> Result<Vec<DesignInfo>, String> {
        // One indexed query for the gallery; never fetch compiled page bodies here.
        let rows = self.connection.prepare("SELECT t.data, COALESCE((SELECT jsonb_agg(p.info ORDER BY p.slug,p.id) FROM portfolio_template_pages p WHERE p.template=t.id),'[]'::jsonb)::text, CASE WHEN $1=1 THEN (SELECT count(*) FROM portfolio_template_selection s WHERE s.template=t.id) ELSE 0 END FROM portfolio_templates t WHERE $1=1 OR t.data::jsonb->>'enabled'='true' ORDER BY t.created_at,t.id").map_err(error)?.query_map(params![admin], |r| Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,i64>(2)?))).map_err(error)?.collect::<Result<Vec<_>,_>>().map_err(error)?;
        rows.into_iter()
            .map(|(design, pages, uses)| {
                Ok(DesignInfo {
                    design: decode(&design)?,
                    pages: decode(&pages)?,
                    uses,
                })
            })
            .collect()
    }
    pub fn save_template(&mut self, design: Design) -> Result<String, String> {
        let mut design = design.validate()?;
        let new = design.id.is_empty();
        if new {
            design.id = id();
        } else {
            valid_id(&design.id)?;
        }
        let tx = self.connection.transaction().map_err(error)?;
        if !new {
            let current: String = tx
                .query_row(
                    "SELECT data FROM portfolio_templates WHERE id=$1 FOR UPDATE",
                    params![design.id],
                    |r| r.get(0),
                )
                .map_err(error)?;
            design.enabled = decode::<Design>(&current)?.enabled;
        } else {
            design.enabled = false;
        }
        if design.enabled {
            let home:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND slug='')",params![design.id],|r|r.get(0)).map_err(error)?;
            if !home {
                return Err(
                    "Adicione uma página inicial (slug vazio) antes de disponibilizar o template."
                        .into(),
                );
            }
        }
        tx.execute("INSERT INTO portfolio_templates(id,data) VALUES($1,$2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",params![design.id,encode(&design)?]).map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(design.id)
    }
    pub fn set_template_enabled(&mut self, key: &str, enabled: bool) -> Result<(), String> {
        valid_id(key)?;
        let tx = self.connection.transaction().map_err(error)?;
        let data: String = tx
            .query_row(
                "SELECT data FROM portfolio_templates WHERE id=$1 FOR UPDATE",
                params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        let mut design: Design = decode(&data)?;
        if enabled {
            let home:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND slug='')",params![key],|r|r.get(0)).map_err(error)?;
            if !home {
                return Err(
                    "Adicione uma página inicial antes de disponibilizar o template.".into(),
                );
            }
        }
        design.enabled = enabled;
        tx.execute(
            "UPDATE portfolio_templates SET data=$2 WHERE id=$1",
            params![key, encode(&design)?],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn remove_template(&mut self, key: &str) -> Result<(), String> {
        valid_id(key)?;
        if self
            .connection
            .execute("DELETE FROM portfolio_templates WHERE id=$1", params![key])
            .map_err(error)?
            == 0
        {
            return Err("Template não encontrado.".into());
        }
        Ok(())
    }
    pub fn save_template_page(&mut self, key: &str, mut page: Page) -> Result<String, String> {
        valid_id(key)?;
        let new = page.info.id.is_empty();
        if new {
            page.info.id = id();
        } else {
            valid_id(&page.info.id)?;
        }
        page.info.name = text(&page.info.name, 100, "Nome da página", true)?;
        page.info.slug = slug(&page.info.slug)?;
        page.info.file_name = text(&page.info.file_name, 150, "Arquivo", false)?;
        if page.info.file_name.contains(['/', '\\']) {
            return Err("Use apenas o nome do arquivo HTML, sem pastas.".into());
        }
        if page.info.item_detail && page.info.slug.is_empty() {
            return Err("A página de detalhes precisa de um slug próprio.".into());
        }
        let compiled = super::compiler::compile(&page.html)?;
        page.info.revision = numamatsu_storage::checksum(&page.html);
        page.nodes = compiled.nodes;
        page.info.ids = compiled.ids;
        page.info.warnings = compiled.warnings;
        let tx = self.connection.transaction().map_err(error)?;
        tx.query_row(
            "SELECT id FROM portfolio_templates WHERE id=$1 FOR UPDATE",
            params![key],
            |r| r.get::<_, String>(0),
        )
        .map_err(error)?;
        if !new {
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND id=$2)",params![key,page.info.id],|r|r.get(0)).map_err(error)?;
            if !exists {
                return Err("Página não encontrada neste template.".into());
            }
        }
        if page.info.item_detail {
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND info->>'item_detail'='true' AND id<>$2)",params![key,page.info.id],|r|r.get(0)).map_err(error)?;
            if exists {
                return Err("Este template já tem uma página de detalhes. Edite a existente ou altere seu tipo.".into());
            }
        }
        let taken:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND slug=$2 AND id<>$3)",params![key,page.info.slug,page.info.id],|r|r.get(0)).map_err(error)?;
        if taken {
            return Err("Este slug já está em uso neste template.".into());
        }
        if !page.info.file_name.is_empty() {
            let taken:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND info->>'file_name'=$2 AND id<>$3)",params![key,page.info.file_name,page.info.id],|r|r.get(0)).map_err(error)?;
            if taken {
                return Err("Este nome de arquivo já está em uso neste template. Renomeie o arquivo antes de enviar.".into());
            }
        }
        // A published template must retain its home page when a slug is edited.
        let data: String = tx
            .query_row(
                "SELECT data FROM portfolio_templates WHERE id=$1",
                params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        if decode::<Design>(&data)?.enabled && !page.info.slug.is_empty() {
            let home:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND slug='' AND id<>$2)",params![key,page.info.id],|r|r.get(0)).map_err(error)?;
            if !home {
                return Err("Mantenha uma página inicial ou indisponibilize o template antes de mudar seu slug.".into());
            }
        }
        tx.execute("INSERT INTO portfolio_template_pages(template,id,slug,data) VALUES($1,$2,$3,$4) ON CONFLICT(template,id) DO UPDATE SET slug=excluded.slug,data=excluded.data",params![key,page.info.id,page.info.slug,encode(&page)?]).map_err(error)?;
        tx.commit().map_err(error)?;
        Ok(page.info.id)
    }
    pub fn remove_template_page(&mut self, key: &str, page: &str) -> Result<(), String> {
        valid_id(key)?;
        valid_id(page)?;
        let tx = self.connection.transaction().map_err(error)?;
        let data: String = tx
            .query_row(
                "SELECT data FROM portfolio_templates WHERE id=$1 FOR UPDATE",
                params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        let home:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM portfolio_template_pages WHERE template=$1 AND id=$2 AND slug='')",params![key,page],|r|r.get(0)).map_err(error)?;
        if decode::<Design>(&data)?.enabled && home {
            return Err("Indisponibilize o template antes de excluir sua página inicial.".into());
        }
        tx.execute(
            "DELETE FROM portfolio_template_pages WHERE template=$1 AND id=$2",
            params![key, page],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn template_selection(&self, account: &str) -> Result<Selection, String> {
        valid_id(account)?;
        let key:Option<String>=self.connection.query_row("SELECT s.template FROM portfolio_template_selection s JOIN portfolio_templates t ON t.id=s.template WHERE s.account=$1 AND t.data::jsonb->>'enabled'='true'",params![account],|r|r.get(0)).optional().map_err(error)?;
        let values = if let Some(key) = &key {
            self.template_values(account, key)?
        } else {
            BTreeMap::new()
        };
        Ok(Selection {
            template: key,
            values,
        })
    }
    pub fn template_values(
        &self,
        account: &str,
        key: &str,
    ) -> Result<BTreeMap<String, String>, String> {
        valid_id(account)?;
        valid_id(key)?;
        let data: Option<String> = self
            .connection
            .query_row(
                "SELECT data FROM portfolio_template_values WHERE account=$1 AND template=$2",
                params![account, key],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        data.map(|s| decode(&s))
            .unwrap_or_else(|| Ok(BTreeMap::new()))
    }
    pub fn apply_template(
        &mut self,
        account: &str,
        key: &str,
        values: BTreeMap<String, String>,
    ) -> Result<(), String> {
        valid_id(account)?;
        valid_id(key)?;
        let tx = self.connection.transaction().map_err(error)?;
        let data: String = tx
            .query_row(
                "SELECT data FROM portfolio_templates WHERE id=$1 FOR UPDATE",
                params![key],
                |r| r.get(0),
            )
            .map_err(error)?;
        let design: Design = decode(&data)?;
        if !design.enabled {
            return Err("Este template está indisponível.".into());
        }
        let saved: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE account=$1)",
                params![account],
                |r| r.get(0),
            )
            .map_err(error)?;
        if !saved {
            return Err("Salve primeiro o nome e o endereço do seu Portfólio.".into());
        }
        let rows = tx
            .prepare("SELECT info::text FROM portfolio_template_pages WHERE template=$1")
            .map_err(error)?
            .query_map(params![key], |r| r.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let pages: Vec<PageInfo> = rows.iter().map(|s| decode(s)).collect::<Result<_, _>>()?;
        if !pages.iter().any(|p| p.slug.is_empty()) {
            return Err("O template não tem página inicial.".into());
        }
        let bound_ids: std::collections::BTreeSet<&str> = pages
            .iter()
            .flat_map(|p| p.ids.iter().map(String::as_str))
            .collect();
        let mut clean = BTreeMap::new();
        for field in &design.fields {
            if !matches!(field.source.as_str(), "custom" | "category_catalog") {
                continue;
            }
            let bound = bound_ids.contains(field.id.as_str());
            let value = text(
                values.get(&field.id).unwrap_or(&field.default_value),
                12000,
                &field.label,
                field.required && bound,
            )?;
            if field.source == "category_catalog" && bound {
                valid_id(&value)
                    .map_err(|_| format!("Selecione uma categoria em {}.", field.label))?;
                let exists: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM categories WHERE account=$1 AND id=$2)",
                        params![account, value],
                        |r| r.get(0),
                    )
                    .map_err(error)?;
                if !exists {
                    return Err(format!("Categoria indisponível em {}.", field.label));
                }
            }
            if field.source != "category_catalog"
                && matches!(field.kind.as_str(), "image" | "link")
                && !safe_url(&value)
            {
                return Err(format!(
                    "Use um endereço HTTPS ou caminho interno em {}.",
                    field.label
                ));
            }
            clean.insert(field.id.clone(), value);
        }
        tx.execute("INSERT INTO portfolio_template_values(account,template,data) VALUES($1,$2,$3) ON CONFLICT(account,template) DO UPDATE SET data=excluded.data",params![account,key,encode(&clean)?]).map_err(error)?;
        tx.execute("INSERT INTO portfolio_template_selection(account,template) VALUES($1,$2) ON CONFLICT(account) DO UPDATE SET template=excluded.template",params![account,key]).map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn template_document(
        &self,
        account: &str,
        key: &str,
        page_slug: &str,
        settings: &crate::publication::domain::Settings,
        admin: bool,
    ) -> Result<Option<Document>, String> {
        let design = self.template(key)?;
        if !admin && !design.enabled {
            return Ok(None);
        }
        let info = self.template_page_infos(key)?;
        let Some(info_page) = info.iter().find(|p| p.slug == page_slug) else {
            return Ok(None);
        };
        let mut page = self.template_page(key, &info_page.id)?;
        let values = self.template_values(account, key)?;
        populate(&mut page.nodes, &design, &values, settings, &info);
        Ok(Some(Document {
            title: format!("{} · {}", settings.logo, page.info.name),
            nodes: page.nodes.clone(),
            pages: info,
        }))
    }
}

impl Repository {
    pub fn template_item_document(
        &self,
        account: &str,
        settings: &crate::publication::domain::Settings,
    ) -> Result<Option<Document>, String> {
        let Some(template) = self.template_selection(account)?.template else {
            return Ok(None);
        };
        let Some(page) = self
            .template_page_infos(&template)?
            .into_iter()
            .find(|p| p.item_detail)
        else {
            return Ok(None);
        };
        self.template_document(account, &template, &page.slug, settings, false)
    }
}
