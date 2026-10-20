use crate::catalog::domain::valid_id;
use crate::infrastructure::database::{error, Repository};
use crate::publication::domain::Settings;
use numamatsu_storage::{params, OptionalExtension};
impl Repository {
    pub fn settings(&self, account: &str) -> Result<Settings, String> {
        valid_id(account)?;
        let data: Option<String> = self
            .connection
            .query_row(
                "SELECT data FROM settings WHERE account=$1",
                numamatsu_storage::params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        data.map(|s| serde_json::from_str(&s).map_err(error))
            .unwrap_or_else(|| Ok(Settings::default()))
    }
    pub fn save_settings(&mut self, account: &str, settings: Settings) -> Result<(), String> {
        valid_id(account)?;
        let s = settings.validate()?;
        let tx = self.connection.transaction().map_err(error)?;
        let taken: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM settings WHERE slug=$1 AND account<>$2)",
                params![s.slug, account],
                |r| r.get(0),
            )
            .map_err(error)?;
        if taken {
            return Err("Endereço já utilizado. Escolha outro.".into());
        }
        tx.execute("INSERT INTO settings VALUES($1,$2,$3) ON CONFLICT(account) DO UPDATE SET slug=excluded.slug,data=excluded.data",params![account,s.slug,serde_json::to_string(&s).map_err(error)?]).map_err(error)?;
        tx.commit().map_err(error)
    }
    /// Changes only appearance, preserving saved identity/contact/privacy under a row lock.
    pub fn apply_appearance(
        &mut self,
        account: &str,
        theme: &str,
        palette: &str,
    ) -> Result<(), String> {
        valid_id(account)?;
        Settings::validate_appearance(theme, palette)?;
        let tx = self.connection.transaction().map_err(error)?;
        let data: Option<String> = tx
            .query_row(
                "SELECT data FROM settings WHERE account=$1 FOR UPDATE",
                params![account],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?;
        let data =
            data.ok_or("Salve o nome e o endereço do Portfólio antes de aplicar um template.")?;
        let mut settings: Settings = serde_json::from_str(&data).map_err(error)?;
        settings.theme = theme.into();
        settings.palette = palette.into();
        let settings = settings.validate()?;
        tx.execute(
            "UPDATE settings SET data=$2 WHERE account=$1",
            params![account, serde_json::to_string(&settings).map_err(error)?],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM portfolio_template_selection WHERE account=$1",
            params![account],
        )
        .map_err(error)?;
        tx.commit().map_err(error)
    }
    pub fn account_by_slug(&self, slug: &str) -> Result<String, String> {
        self.connection
            .query_row(
                "SELECT account FROM settings WHERE slug=$1",
                numamatsu_storage::params![slug],
                |r| r.get(0),
            )
            .optional()
            .map_err(error)?
            .ok_or_else(|| "Portfólio indisponível.".into())
    }
}
