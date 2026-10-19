//! Shared, server-only PostgreSQL infrastructure. No SQLite fallback.
use postgres::{types::ToSql, Client};
use postgres_native_tls::MakeTlsConnector;
use r2d2_postgres::PostgresConnectionManager;
use std::{cell::RefCell, ops::Deref, sync::OnceLock, time::Duration};

pub type Result<T> = std::result::Result<T, Error>;
pub fn checksum(sql: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(sql.replace("\r\n", "\n").as_bytes()))
}
#[derive(Debug)]
pub enum Error {
    Database(postgres::Error),
    Configuration(String),
    NoRows,
    Conversion,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(e) => {
                if let Some(db) = e.as_db_error() {
                    // Do not log SQL details: they can contain email addresses or tokens.
                    write!(f, "PostgreSQL {}: {}", db.code().code(), db.message())
                } else {
                    write!(f, "PostgreSQL: {e}")?;
                    let mut source = std::error::Error::source(e);
                    while let Some(cause) = source {
                        write!(f, ": {cause}")?;
                        source = cause.source();
                    }
                    Ok(())
                }
            }
            Self::Configuration(e) => f.write_str(e),
            Self::NoRows => f.write_str("Record not found"),
            Self::Conversion => f.write_str("Unexpected database value"),
        }
    }
}
impl std::error::Error for Error {}
impl From<postgres::Error> for Error {
    fn from(e: postgres::Error) -> Self {
        Self::Database(e)
    }
}

/// Owned values keep parameter lifetimes independent from UI/domain objects.
pub enum Value {
    Text(String),
    Integer(i64),
    Null,
}
pub trait Parameter {
    fn parameter(&self) -> Value;
}
impl<T: Parameter + ?Sized> Parameter for &T {
    fn parameter(&self) -> Value {
        (*self).parameter()
    }
}
impl Parameter for str {
    fn parameter(&self) -> Value {
        Value::Text(self.into())
    }
}
impl Parameter for String {
    fn parameter(&self) -> Value {
        Value::Text(self.clone())
    }
}
impl Parameter for bool {
    fn parameter(&self) -> Value {
        Value::Integer(i64::from(*self))
    }
}
macro_rules! integer { ($($t:ty),*) => { $(impl Parameter for $t { fn parameter(&self) -> Value { Value::Integer(i64::from(*self)) } })* }; }
integer!(i64, i32, u32, u16, u8);
impl<T: Parameter> Parameter for Option<T> {
    fn parameter(&self) -> Value {
        self.as_ref().map_or(Value::Null, Parameter::parameter)
    }
}
#[macro_export]
macro_rules! params {
    ($($value:expr),* $(,)?) => { vec![$($crate::Parameter::parameter(&$value)),*] };
}

pub struct Row(postgres::Row);
pub trait Column: Sized {
    fn column(row: &postgres::Row, index: usize) -> Result<Self>;
}
pub trait Index {
    fn index(self) -> usize;
}
impl Index for usize {
    fn index(self) -> usize {
        self
    }
}
impl Index for i32 {
    fn index(self) -> usize {
        self as usize
    }
}
impl Row {
    pub fn get<I: Index, T: Column>(&self, index: I) -> Result<T> {
        T::column(&self.0, index.index())
    }
}
impl Column for String {
    fn column(row: &postgres::Row, i: usize) -> Result<Self> {
        Ok(row.try_get(i)?)
    }
}
impl Column for i64 {
    fn column(row: &postgres::Row, i: usize) -> Result<Self> {
        if let Ok(v) = row.try_get::<_, i64>(i) {
            return Ok(v);
        }
        if let Ok(v) = row.try_get::<_, i32>(i) {
            return Ok(i64::from(v));
        }
        Err(Error::Conversion)
    }
}
impl Column for u32 {
    fn column(r: &postgres::Row, i: usize) -> Result<Self> {
        i64::column(r, i)?.try_into().map_err(|_| Error::Conversion)
    }
}
impl Column for bool {
    fn column(row: &postgres::Row, i: usize) -> Result<Self> {
        if let Ok(v) = row.try_get::<_, bool>(i) {
            return Ok(v);
        }
        match i64::column(row, i)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Conversion),
        }
    }
}
impl<T: Column> Column for Option<T> {
    fn column(row: &postgres::Row, i: usize) -> Result<Self> {
        use postgres::types::{FromSql, Type};
        struct Null;
        impl<'a> FromSql<'a> for Null {
            fn from_sql(
                _: &Type,
                _: &'a [u8],
            ) -> std::result::Result<Self, Box<dyn std::error::Error + Sync + Send>> {
                Ok(Null)
            }
            fn accepts(_: &Type) -> bool {
                true
            }
        }
        if row.try_get::<_, Option<Null>>(i)?.is_none() {
            Ok(None)
        } else {
            T::column(row, i).map(Some)
        }
    }
}
pub trait OptionalExtension<T> {
    fn optional(self) -> Result<Option<T>>;
}
impl<T> OptionalExtension<T> for Result<T> {
    fn optional(self) -> Result<Option<T>> {
        match self {
            Ok(v) => Ok(Some(v)),
            Err(Error::NoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

type Manager = PostgresConnectionManager<MakeTlsConnector>;
#[derive(Debug)]
struct ConnectionErrors;
impl r2d2::HandleError<postgres::Error> for ConnectionErrors {
    fn handle_error(&self, error: postgres::Error) {
        eprintln!("PostgreSQL connection: {}", Error::Database(error));
    }
}
type Pooled = r2d2::PooledConnection<Manager>;
static POOL: OnceLock<r2d2::Pool<Manager>> = OnceLock::new();
pub struct Connection {
    client: RefCell<Option<Pooled>>,
    lock_scope: String,
}
fn blocking<T: Send>(operation: impl FnOnce() -> T + Send) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(operation)
        }
        Ok(_) => {
            // Dioxus SSR uses a current-thread runtime. A scoped worker allows
            // the synchronous PostgreSQL driver to run its own runtime there.
            std::thread::scope(|scope| match scope.spawn(operation).join() {
                Ok(value) => value,
                Err(panic) => std::panic::resume_unwind(panic),
            })
        }
        Err(_) => operation(),
    }
}
fn pool() -> Result<&'static r2d2::Pool<Manager>> {
    if let Some(pool) = POOL.get() {
        return Ok(pool);
    }
    let url = std::env::var("DATABASE_TEST_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .map_err(|_| Error::Configuration("DATABASE_URL is required".into()))?;
    let mut config: postgres::Config = url
        .parse()
        .map_err(|_| Error::Configuration("Invalid DATABASE_URL".into()))?;
    config.connect_timeout(Duration::from_secs(15));
    // Native TLS validates the certificate and hostname. Never disable verification.
    let supabase_ca =
        native_tls::Certificate::from_pem(include_bytes!("../certs/supabase-prod-ca-2021.crt"))
            .map_err(|_| Error::Configuration("Invalid bundled Supabase CA".into()))?;
    let tls = native_tls::TlsConnector::builder()
        .add_root_certificate(supabase_ca)
        .build()
        .map_err(|_| Error::Configuration("Cannot initialize TLS".into()))?;
    let manager = PostgresConnectionManager::new(config, MakeTlsConnector::new(tls));
    let size = if std::env::var("DATABASE_TEST_URL").is_ok() {
        64
    } else {
        6
    };
    let new_pool = r2d2::Pool::builder()
        .error_handler(Box::new(ConnectionErrors))
        .max_size(size)
        .min_idle(Some(0))
        .connection_timeout(Duration::from_secs(20))
        .build(manager)
        .map_err(|_| {
            Error::Configuration("Cannot connect to PostgreSQL; check DATABASE_URL and TLS".into())
        })?;
    let _ = POOL.set(new_pool);
    Ok(POOL.get().expect("pool initialized"))
}
fn valid_schema(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}
impl Connection {
    pub fn configured() -> Result<Self> {
        let schema =
            std::env::var("NUMAMATSU_DATABASE_SCHEMA").unwrap_or_else(|_| "numamatsu".into());
        Self::in_schema(&schema)
    }
    pub fn configured_for(scope: &str) -> Result<Self> {
        let mut connection = Self::configured()?;
        connection.lock_scope = scope.into();
        Ok(connection)
    }
    pub fn in_schema(schema: &str) -> Result<Self> {
        if !valid_schema(schema) {
            return Err(Error::Configuration("Invalid database schema".into()));
        }
        let mut client = blocking(|| {
            pool()?
                .get()
                .map_err(|_| Error::Configuration("PostgreSQL pool exhausted".into()))
        })?;
        blocking(|| {
            client.batch_execute(&format!("CREATE SCHEMA IF NOT EXISTS {schema}; SET search_path TO {schema}; SET statement_timeout TO '30s'; SET lock_timeout TO '15s';"))
        })?;
        Ok(Self {
            client: RefCell::new(Some(client)),
            lock_scope: "core".into(),
        })
    }
    pub fn execute_batch(&self, sql: &str) -> Result<()> {
        let mut guard = self.client.borrow_mut();
        let client: &mut Client = guard.as_mut().ok_or(Error::NoRows)?;
        Ok(blocking(|| client.batch_execute(sql))?)
    }
    pub fn execute(&self, sql: &str, values: Vec<Value>) -> Result<usize> {
        self.with_params(sql, values, |client, statement, params| {
            client.execute(statement, params).map(|n| n as usize)
        })
    }
    fn with_params<T: Send>(
        &self,
        sql: &str,
        values: Vec<Value>,
        f: impl FnOnce(
                &mut Client,
                &postgres::Statement,
                &[&(dyn ToSql + Sync)],
            ) -> std::result::Result<T, postgres::Error>
            + Send,
    ) -> Result<T> {
        let mut guard = self.client.borrow_mut();
        let client: &mut Client = guard.as_mut().ok_or(Error::NoRows)?;
        let statement = blocking(|| client.prepare(sql))?;
        if values.len() != statement.params().len() {
            return Err(Error::Configuration("SQL parameter count mismatch".into()));
        }
        let boxed: Vec<Box<dyn ToSql + Sync>> = values
            .into_iter()
            .zip(statement.params())
            .map(|(value, ty)| -> Box<dyn ToSql + Sync> {
                match value {
                    Value::Text(v) => Box::new(v),
                    Value::Integer(v) if *ty == postgres::types::Type::INT4 => Box::new(v as i32),
                    Value::Integer(v) => Box::new(v),
                    Value::Null if *ty == postgres::types::Type::INT8 => Box::new(None::<i64>),
                    Value::Null => Box::new(None::<String>),
                }
            })
            .collect();
        let refs: Vec<&(dyn ToSql + Sync)> = boxed.iter().map(|v| v.as_ref()).collect();
        Ok(blocking(|| f(client, &statement, &refs))?)
    }
    pub fn query_row<T>(
        &self,
        sql: &str,
        values: Vec<Value>,
        f: impl FnOnce(&Row) -> Result<T>,
    ) -> Result<T> {
        let rows = self.with_params(sql, values, |client, statement, params| {
            client.query(statement, params)
        })?;
        let row = rows.into_iter().next().ok_or(Error::NoRows)?;
        f(&Row(row))
    }
    pub fn prepare(&self, sql: &str) -> Result<Statement<'_>> {
        Ok(Statement {
            connection: self,
            sql: sql.into(),
        })
    }
    pub fn transaction(&mut self) -> Result<Transaction<'_>> {
        self.execute_batch("BEGIN")?;
        if let Err(error) = self.query_row(
            "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || $1, 0))::text",
            params![self.lock_scope],
            |r| r.get::<_, String>(0),
        ) {
            let _ = self.execute_batch("ROLLBACK");
            return Err(error);
        }
        Ok(Transaction {
            connection: self,
            committed: false,
        })
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        let client = self.client.get_mut().take();
        blocking(|| drop(client));
    }
}
pub struct Statement<'a> {
    connection: &'a Connection,
    sql: String,
}
impl Statement<'_> {
    pub fn query_map<T>(
        &mut self,
        values: Vec<Value>,
        mut f: impl FnMut(&Row) -> Result<T>,
    ) -> Result<std::vec::IntoIter<Result<T>>> {
        let rows =
            self.connection
                .with_params(&self.sql, values, |client, statement, params| {
                    client.query(statement, params)
                })?;
        Ok(rows
            .into_iter()
            .map(|r| f(&Row(r)))
            .collect::<Vec<_>>()
            .into_iter())
    }
}
pub struct Transaction<'a> {
    connection: &'a Connection,
    committed: bool,
}
impl Deref for Transaction<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.connection
    }
}
impl Transaction<'_> {
    pub fn commit(mut self) -> Result<()> {
        self.connection.execute_batch("COMMIT")?;
        self.committed = true;
        Ok(())
    }
}
impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.connection.execute_batch("ROLLBACK");
        }
    }
}

/// Isolated PostgreSQL schemas for integration tests. Never defaults to production.
pub fn test_connection(label: &str) -> Result<Connection> {
    if std::env::var("DATABASE_TEST_URL").is_err() {
        return Err(Error::Configuration(
            "Tests require DATABASE_TEST_URL".into(),
        ));
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let schema = format!(
        "test_{}_{}_{}_{}",
        label,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    Connection::in_schema(&schema)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn current_thread_ssr_can_query_transact_and_return_connections() {
        let mut connection = test_connection("ssr").unwrap();
        let tx = connection.transaction().unwrap();
        tx.execute_batch("CREATE TABLE ssr_probe(value BIGINT NOT NULL)")
            .unwrap();
        tx.execute("INSERT INTO ssr_probe VALUES($1)", params![42i64])
            .unwrap();
        tx.commit().unwrap();
        let value: i64 = connection
            .query_row("SELECT value FROM ssr_probe", params![], |r| r.get(0))
            .unwrap();
        assert_eq!(value, 42);
        drop(connection);
    }
}
