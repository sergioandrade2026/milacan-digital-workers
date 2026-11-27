//! Bound every database round trip, including pool validation and session setup.
//! PostgreSQL's statement_timeout cannot recover a lost connection to its proxy.
use super::{Error, Result};
use postgres::{types::ToSql, Row, Statement};
use postgres_native_tls::MakeTlsConnector;
use std::{cell::Cell, future::Future, sync::OnceLock, time::Duration};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(35);

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("database-io")
            .enable_all()
            .build()
            .expect("database I/O runtime")
    })
}

pub(crate) struct Client {
    inner: tokio_postgres::Client,
    driver: tokio::task::JoinHandle<()>,
    broken: Cell<bool>,
    timeout: Duration,
}

impl Client {
    fn connect(config: &tokio_postgres::Config, tls: MakeTlsConnector) -> Result<Self> {
        let (inner, connection) = runtime().block_on(async {
            tokio::time::timeout(CONNECT_TIMEOUT, config.connect(tls))
                .await
                .map_err(|_| Error::Timeout)?
                .map_err(Error::from)
        })?;
        let driver = runtime().spawn(async move {
            // The caller reports a sanitized error; never log credentials or SQL.
            let _ = connection.await;
        });
        Ok(Self {
            inner,
            driver,
            broken: Cell::new(false),
            timeout: REQUEST_TIMEOUT,
        })
    }

    fn run<T>(
        &self,
        future: impl Future<Output = std::result::Result<T, postgres::Error>>,
    ) -> Result<T> {
        if self.is_broken() {
            return Err(Error::Timeout);
        }
        match runtime().block_on(async { tokio::time::timeout(self.timeout, future).await }) {
            Ok(result) => result.map_err(Error::from),
            Err(_) => {
                // Do not return an interrupted transaction to the pool or retry a write.
                self.broken.set(true);
                self.driver.abort();
                Err(Error::Timeout)
            }
        }
    }

    pub(crate) fn batch_execute(&mut self, sql: &str) -> Result<()> {
        self.run(self.inner.batch_execute(sql))
    }

    pub(crate) fn prepare(&mut self, sql: &str) -> Result<Statement> {
        self.run(self.inner.prepare(sql))
    }

    pub(crate) fn execute(
        &mut self,
        statement: &Statement,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<u64> {
        self.run(self.inner.execute(statement, params))
    }

    pub(crate) fn query(
        &mut self,
        statement: &Statement,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>> {
        self.run(self.inner.query(statement, params))
    }

    fn is_broken(&self) -> bool {
        self.broken.get() || self.inner.is_closed()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Dropping a synchronous postgres::Client can also wait on an unresponsive peer.
        self.driver.abort();
    }
}

pub(crate) struct Manager {
    config: tokio_postgres::Config,
    tls: MakeTlsConnector,
}

impl Manager {
    pub(crate) fn new(config: tokio_postgres::Config, tls: MakeTlsConnector) -> Self {
        Self { config, tls }
    }
}

impl r2d2::ManageConnection for Manager {
    type Connection = Client;
    type Error = Error;

    fn connect(&self) -> Result<Client> {
        Client::connect(&self.config, self.tls.clone())
    }

    fn is_valid(&self, client: &mut Client) -> Result<()> {
        client.batch_execute("")
    }

    fn has_broken(&self, client: &mut Client) -> bool {
        client.is_broken()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_peer_is_discarded_and_does_not_block_drop_or_the_next_connection() {
        let url = std::env::var("DATABASE_TEST_URL").expect("isolated database required");
        let config: tokio_postgres::Config = url.parse().unwrap();
        let tls = MakeTlsConnector::new(native_tls::TlsConnector::new().unwrap());
        let mut client = Client::connect(&config, tls.clone()).unwrap();
        // Simulate a server/proxy that accepts a request but does not answer in time.
        client.timeout = Duration::from_millis(100);
        let start = std::time::Instant::now();
        assert!(matches!(
            client.batch_execute("SELECT pg_sleep(5)"),
            Err(Error::Timeout)
        ));
        assert!(client.is_broken());
        assert!(matches!(
            client.batch_execute("SELECT 1"),
            Err(Error::Timeout)
        ));
        drop(client);
        assert!(start.elapsed() < Duration::from_secs(2));
        let mut replacement = Client::connect(&config, tls).unwrap();
        replacement.batch_execute("SELECT 1").unwrap();
    }
}
