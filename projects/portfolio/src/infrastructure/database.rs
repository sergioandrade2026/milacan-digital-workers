use crate::catalog::domain::Photo;
use rusqlite::Connection;
use std::path::PathBuf;
pub struct Repository {
    pub(crate) connection: Connection,
    pub(crate) root: PathBuf,
}
pub fn root() -> PathBuf {
    std::env::var_os("NUMAMATSU_PORTFOLIO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data"))
}
pub(crate) fn error(e: impl std::fmt::Display) -> String {
    eprintln!("Portfolio storage: {e}");
    "Não foi possível salvar os dados do Portfólio.".into()
}
pub(crate) fn id() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
impl Repository {
    pub fn configured() -> Result<Self, String> {
        let root = root();
        std::fs::create_dir_all(&root).map_err(error)?;
        let connection = Connection::open(root.join("portfolio.sqlite3")).map_err(error)?;
        connection
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(error)?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
            .map_err(error)?;
        connection
            .execute_batch(include_str!("migrations/001.sql"))
            .map_err(error)?;
        Ok(Self { connection, root })
    }
    pub fn photo(&self, account: &str, id: &str) -> Result<Photo, String> {
        super::media::photo(self, account, id)
    }
}
