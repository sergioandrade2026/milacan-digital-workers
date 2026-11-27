//! Shared, server-only PostgreSQL infrastructure. No SQLite fallback.
mod client;
use client::{Client, Manager};
use postgres::types::ToSql;
use postgres_native_tls::MakeTlsConnector;
use std::{
    cell::{Cell, RefCell},
    ops::Deref,
    sync::OnceLock,
    time::Duration,
};

pub type Result<T> = std::result::Result<T, Error>;
pub fn checksum(sql: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(sql.replace("\r\n", "\n").as_bytes()))
}
#[derive(Debug)]
pub enum Error {
    Database(postgres::Error),
    Configuration(String),
    Busy,
    Timeout,
    NoRows,
    Conversion,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(e) => {
                if let Some(db) = e.as_db_error() {
                    // Do not log SQL details: they can contain email addresses or tokens.
                    write!(f, "PostgreSQL error {}", db.code().code())
                } else {
                    f.write_str("PostgreSQL connection or protocol failure")
                }
            }
            Self::Configuration(e) => f.write_str(e),
            Self::Timeout => f.write_str(
                "PostgreSQL response deadline exceeded; operation outcome may be unknown",
            ),
            Self::Busy => f.write_str("Catálogo ocupado. Aguarde antes de tentar novamente."),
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

#[derive(Debug)]
struct ConnectionErrors;
impl r2d2::HandleError<Error> for ConnectionErrors {
    fn handle_error(&self, error: Error) {
        eprintln!("PostgreSQL connection: {error}");
    }
}
type Pooled = r2d2::PooledConnection<Manager>;
static POOL: OnceLock<r2d2::Pool<Manager>> = OnceLock::new();
pub struct Connection {
    client: RefCell<Option<Pooled>>,
    lock_scope: String,
    schema: String,
    in_transaction: Cell<bool>,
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
/// A remote PostgreSQL server must never silently fall back to cleartext transport.
fn enforce_tls(config: &mut tokio_postgres::Config) {
    use postgres::config::{Host, SslMode};
    let local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(host) => {
                host.eq_ignore_ascii_case("localhost")
                    || host
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            }
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    if !local {
        config.ssl_mode(SslMode::Require);
    }
}
fn pool() -> Result<&'static r2d2::Pool<Manager>> {
    if let Some(pool) = POOL.get() {
        return Ok(pool);
    }
    let url = std::env::var("DATABASE_TEST_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .map_err(|_| Error::Configuration("DATABASE_URL is required".into()))?;
    let mut config: tokio_postgres::Config = url
        .parse()
        .map_err(|_| Error::Configuration("Invalid DATABASE_URL".into()))?;
    enforce_tls(&mut config);
    config.connect_timeout(Duration::from_secs(15));
    // Native TLS validates the certificate and hostname. Never disable verification.
    let supabase_ca =
        native_tls::Certificate::from_pem(include_bytes!("../certs/supabase-prod-ca-2021.crt"))
            .map_err(|_| Error::Configuration("Invalid bundled Supabase CA".into()))?;
    let tls = native_tls::TlsConnector::builder()
        .add_root_certificate(supabase_ca)
        .build()
        .map_err(|_| Error::Configuration("Cannot initialize TLS".into()))?;
    let manager = Manager::new(config, MakeTlsConnector::new(tls));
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
        // Schema creation belongs to first initialization, not every photo/query.
        // Never hold this bookkeeping lock while waiting for database I/O.
        static INITIALIZED: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            OnceLock::new();
        let initialized = INITIALIZED.get_or_init(Default::default);
        let known = initialized
            .lock()
            .map_err(|_| Error::Configuration("Schema initialization lock poisoned".into()))?
            .contains(schema);
        if !known {
            blocking(|| {
                let mut client = pool()?
                    .get()
                    .map_err(|_| Error::Configuration("PostgreSQL pool exhausted".into()))?;
                client.batch_execute(&format!("CREATE SCHEMA IF NOT EXISTS {schema};"))?;
                Ok::<_, Error>(())
            })?;
            initialized
                .lock()
                .map_err(|_| Error::Configuration("Schema initialization lock poisoned".into()))?
                .insert(schema.into());
        }
        Ok(Self {
            client: RefCell::new(None),
            lock_scope: "core".into(),
            schema: schema.into(),
            in_transaction: Cell::new(false),
        })
    }
    /// Idle repositories do not reserve a pool slot. Only a transaction keeps its
    /// checkout between statements; every new checkout restores the schema.
    fn with_client<T: Send>(&self, f: impl FnOnce(&mut Client) -> Result<T> + Send) -> Result<T> {
        let existing = self.client.borrow_mut().take();
        let keep = self.in_transaction.get();
        let schema = self.schema.clone();
        let (result, retained) = blocking(move || {
            let fresh = existing.is_none();
            let mut client = match existing {
                Some(c) => c,
                None => match pool().and_then(|p| {
                    p.get()
                        .map_err(|_| Error::Configuration("PostgreSQL pool exhausted".into()))
                }) {
                    Ok(c) => c,
                    Err(e) => return (Err(e), None),
                },
            };
            let result = (|| {
                if fresh {
                    client.batch_execute(&format!("SET search_path TO {schema}; SET statement_timeout TO '30s'; SET lock_timeout TO '15s';"))?;
                }
                f(&mut client)
            })();
            if keep {
                (result, Some(client))
            } else {
                drop(client);
                (result, None)
            }
        });
        *self.client.borrow_mut() = retained;
        result
    }
    pub fn execute_batch(&self, sql: &str) -> Result<()> {
        self.with_client(|client| {
            client.batch_execute(sql)?;
            Ok(())
        })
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
        f: impl FnOnce(&mut Client, &postgres::Statement, &[&(dyn ToSql + Sync)]) -> Result<T> + Send,
    ) -> Result<T> {
        self.with_client(|client| {
            let statement = client.prepare(sql)?;
            if values.len() != statement.params().len() {
                return Err(Error::Configuration("SQL parameter count mismatch".into()));
            }
            let boxed: Vec<Box<dyn ToSql + Sync>> = values
                .into_iter()
                .zip(statement.params())
                .map(|(value, ty)| -> Result<Box<dyn ToSql + Sync>> {
                    Ok(match value {
                        Value::Text(v) => Box::new(v),
                        Value::Integer(v) if *ty == postgres::types::Type::INT4 => {
                            Box::new(i32::try_from(v).map_err(|_| Error::Conversion)?)
                        }
                        Value::Integer(v) => Box::new(v),
                        Value::Null if *ty == postgres::types::Type::INT8 => Box::new(None::<i64>),
                        Value::Null => Box::new(None::<String>),
                    })
                })
                .collect::<Result<_>>()?;
            let refs: Vec<&(dyn ToSql + Sync)> = boxed.iter().map(|v| v.as_ref()).collect();
            f(client, &statement, &refs)
        })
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
    /// Join another module's serialization domain without starting a second transaction.
    pub fn lock_scope(&self, scope: &str) -> Result<()> {
        if !self.in_transaction.get() {
            return Err(Error::Configuration("Transaction required".into()));
        }
        self.query_row(
            "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || $1,0))::text",
            params![scope],
            |r| r.get::<_, String>(0),
        )
        .map(|_| ())
    }
    /// A bounded admission path for catalog writes. Unlike transaction(), this
    /// does not queue behind the global core/module advisory lock.
    pub fn try_transaction_scope(&mut self, scope: &str) -> Result<Transaction<'_>> {
        if self.in_transaction.replace(true) {
            return Err(Error::Configuration("Nested transaction".into()));
        }
        let checkout = blocking(|| {
            pool()?
                .get_timeout(Duration::from_millis(100))
                .map_err(|_| Error::Busy)
        });
        let client = match checkout {
            Ok(client) => client,
            Err(error) => {
                self.in_transaction.set(false);
                return Err(error);
            }
        };
        *self.client.borrow_mut() = Some(client);
        let admitted = (|| {
            self.execute_batch(&format!("SET search_path TO {}; BEGIN; SET LOCAL lock_timeout = '1s'; SET LOCAL statement_timeout = '5s'; SET LOCAL idle_in_transaction_session_timeout = '10s';", self.schema))?;
            self.query_row(
                "SELECT pg_try_advisory_xact_lock(hashtextextended(current_schema() || $1,0))",
                params![scope],
                |r| r.get::<_, bool>(0),
            )
        })();
        match admitted {
            Ok(true) => Ok(Transaction {
                connection: self,
                committed: false,
            }),
            other => {
                let _ = self.execute_batch("ROLLBACK");
                self.release_transaction();
                match other {
                    Err(error) => Err(error),
                    _ => Err(Error::Busy),
                }
            }
        }
    }
    fn release_transaction(&self) {
        self.in_transaction.set(false);
        let client = self.client.borrow_mut().take();
        blocking(|| drop(client));
    }
    pub fn transaction(&mut self) -> Result<Transaction<'_>> {
        if self.in_transaction.replace(true) {
            return Err(Error::Configuration("Nested transaction".into()));
        }
        if let Err(e) = self.execute_batch("BEGIN") {
            self.release_transaction();
            return Err(e);
        };
        if let Err(error) = self.query_row(
            "SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || $1, 0))::text",
            params![self.lock_scope],
            |r| r.get::<_, String>(0),
        ) {
            let _ = self.execute_batch("ROLLBACK");
            self.release_transaction();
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
        self.connection.release_transaction();
        Ok(())
    }
}
impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.connection.execute_batch("ROLLBACK");
            self.connection.release_transaction();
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
    #[test]
    fn catalog_admission_rejects_same_scope_without_waiting_and_releases_on_rollback() {
        let mut first = test_connection("catalog_admission").unwrap();
        let mut second = Connection::in_schema(&first.schema).unwrap();
        let mut independent = Connection::in_schema(&first.schema).unwrap();
        // Separate lock contention from a pool that is still opening connections.
        let warm: Vec<_> = (0..4).map(|_| pool().unwrap().get().unwrap()).collect();
        drop(warm);
        let held = first.try_transaction_scope("portfolio:a").unwrap();
        let start = std::time::Instant::now();
        assert!(second.try_transaction_scope("portfolio:a").is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        independent
            .try_transaction_scope("portfolio:b")
            .unwrap()
            .commit()
            .unwrap();
        drop(held);
        second
            .try_transaction_scope("portfolio:a")
            .unwrap()
            .commit()
            .unwrap();
        // Failed admission must not leave a transaction or connection checked out.
        second
            .try_transaction_scope("portfolio:a")
            .unwrap()
            .commit()
            .unwrap();
    }

    #[test]
    fn remote_database_always_requires_verified_tls() {
        use postgres::config::SslMode;
        let mut remote: tokio_postgres::Config = "postgresql://user@example.com/db?sslmode=disable"
            .parse()
            .unwrap();
        super::enforce_tls(&mut remote);
        assert_eq!(remote.get_ssl_mode(), SslMode::Require);
        let mut local: tokio_postgres::Config = "postgresql://user@127.0.0.1/db?sslmode=disable"
            .parse()
            .unwrap();
        super::enforce_tls(&mut local);
        assert_eq!(local.get_ssl_mode(), SslMode::Disable);
    }

    #[test]
    fn idle_repositories_do_not_exhaust_pool_and_reused_connections_keep_schema_isolation() {
        let a = test_connection("lease_a").unwrap();
        let b = test_connection("lease_b").unwrap();
        a.execute_batch("CREATE TABLE probe(value BIGINT); INSERT INTO probe VALUES(11)")
            .unwrap();
        b.execute_batch("CREATE TABLE probe(value BIGINT); INSERT INTO probe VALUES(22)")
            .unwrap();
        let schema: String = a
            .query_row("SELECT current_schema()::text", params![], |r| r.get(0))
            .unwrap();
        let repos: Vec<_> = (0..70)
            .map(|_| Connection::in_schema(&schema).unwrap())
            .collect();
        for repo in repos {
            assert_eq!(
                repo.query_row("SELECT value FROM probe", params![], |r| r.get::<_, i64>(0))
                    .unwrap(),
                11
            );
            assert_eq!(
                b.query_row("SELECT value FROM probe", params![], |r| r.get::<_, i64>(0))
                    .unwrap(),
                22
            )
        }
    }
    #[test]
    fn overflow_is_rejected_and_rollback_does_not_poison_the_next_checkout() {
        let mut db = test_connection("rollback_lease").unwrap();
        db.execute_batch("CREATE TABLE probe(value BIGINT NOT NULL)")
            .unwrap();
        assert!(db
            .query_row("SELECT $1::integer", params![i64::MAX], |r| r
                .get::<_, i64>(0))
            .is_err());
        {
            let tx = db.transaction().unwrap();
            tx.execute("INSERT INTO probe VALUES($1)", params![1i64])
                .unwrap();
        }
        assert_eq!(
            db.query_row("SELECT count(*) FROM probe", params![], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        let tx = db.transaction().unwrap();
        tx.execute("INSERT INTO probe VALUES($1)", params![2i64])
            .unwrap();
        tx.commit().unwrap();
        assert_eq!(
            db.query_row("SELECT value FROM probe", params![], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }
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
