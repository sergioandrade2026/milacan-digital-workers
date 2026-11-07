use super::{Configuration, Error};
use reqwest::{Client, Method, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub struct InterClient {
    http: Client,
    base: String,
    configuration: Configuration,
    token: Mutex<Option<(String, Instant)>>,
}
#[derive(Deserialize)]
struct Token {
    access_token: String,
    token_type: String,
    expires_in: u64,
    scope: Option<String>,
}
impl InterClient {
    pub fn new(configuration: Configuration) -> Result<Self, Error> {
        configuration.validate().map_err(|_| Error::Configuration)?;
        let pem = format!(
            "{}\n{}",
            configuration.certificate_pem, configuration.private_key_pem
        );
        let identity =
            reqwest::Identity::from_pem(pem.as_bytes()).map_err(|_| Error::Configuration)?;
        let http = Client::builder()
            .identity(identity)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|_| Error::Configuration)?;
        Ok(Self {
            http,
            base: configuration.environment.base().into(),
            configuration,
            token: Mutex::new(None),
        })
    }
    async fn token(&self) -> Result<String, Error> {
        let mut cache = self.token.lock().await;
        if let Some((token, until)) = cache.as_ref() {
            if *until > Instant::now() {
                return Ok(token.clone());
            }
        }
        let response = self
            .http
            .post(format!("{}/oauth/v2/token", self.base))
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", self.configuration.client_id.as_str()),
                ("client_secret", self.configuration.client_secret.as_str()),
                ("scope", "cob.read cob.write"),
            ])
            .send()
            .await
            .map_err(|_| Error::Unavailable)?;
        let bytes = body(response, 65536).await?;
        let token: Token = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?;
        if !token.token_type.eq_ignore_ascii_case("bearer")
            || token.access_token.is_empty()
            || token.access_token.len() > 16384
            || !token.access_token.bytes().all(|b| b.is_ascii_graphic())
            || !(1..=86400).contains(&token.expires_in)
        {
            return Err(Error::InvalidResponse);
        }
        if token.scope.as_ref().is_some_and(|scope| {
            !["cob.read", "cob.write"].iter().all(|required| {
                scope
                    .split_ascii_whitespace()
                    .any(|granted| granted == *required)
            })
        }) {
            return Err(Error::Unauthorized);
        }
        *cache = Some((
            token.access_token.clone(),
            Instant::now() + Duration::from_secs(token.expires_in.saturating_sub(60)),
        ));
        Ok(token.access_token)
    }
    #[cfg(test)]
    pub(crate) fn test_configuration(&self) -> Configuration {
        self.configuration.clone()
    }
    pub async fn check_connection(&self) -> Result<(), Error> {
        self.token().await.map(|_| ())
    }
    async fn request(
        &self,
        method: Method,
        txid: &str,
        payload: Option<&Value>,
    ) -> Result<Value, Error> {
        if !(26..=35).contains(&txid.len()) || !txid.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(Error::Configuration);
        }
        for attempt in 0..2 {
            let token = self.token().await?;
            let mut request = self
                .http
                .request(method.clone(), format!("{}/pix/v2/cob/{txid}", self.base))
                .bearer_auth(&token);
            if !self.configuration.bank_account.is_empty() {
                request = request.header("x-conta-corrente", &self.configuration.bank_account);
            }
            if let Some(payload) = payload {
                request = request.json(payload);
            }
            let response = request.send().await.map_err(|_| Error::Unavailable)?;
            if response.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
                let mut cache = self.token.lock().await;
                if cache.as_ref().is_some_and(|(current, _)| current == &token) {
                    *cache = None;
                }
                continue;
            }
            return serde_json::from_slice(&body(response, 1_048_576).await?)
                .map_err(|_| Error::InvalidResponse);
        }
        Err(Error::Unauthorized)
    }
    pub async fn create(&self, txid: &str, payload: &Value) -> Result<Value, Error> {
        self.request(Method::PUT, txid, Some(payload)).await
    }
    pub async fn get(&self, txid: &str) -> Result<Value, Error> {
        self.request(Method::GET, txid, None).await
    }
}
async fn body(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Error> {
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            401 | 403 => Error::Unauthorized,
            404 => Error::NotFound,
            409 => Error::Conflict,
            429 => Error::RateLimited,
            500..=599 => Error::Unavailable,
            _ => Error::Rejected,
        });
    }
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err(Error::InvalidResponse);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::Unavailable)? {
        if bytes.len() + chunk.len() > limit {
            return Err(Error::InvalidResponse);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Bound client/token reuse to the tenant and complete credential fingerprint.
pub fn cached(
    account: &str,
    configuration: Configuration,
) -> Result<std::sync::Arc<InterClient>, Error> {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex as SyncMutex, OnceLock},
    };
    type Cache = HashMap<String, (Arc<InterClient>, Instant)>;
    static CACHE: OnceLock<SyncMutex<Cache>> = OnceLock::new();
    let key = super::repository::hash(&format!(
        "{account}:{}",
        serde_json::to_string(&configuration).map_err(|_| Error::Configuration)?
    ));
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| Error::Unavailable)?;
    if let Some((client, touched)) = cache.get_mut(&key) {
        *touched = Instant::now();
        return Ok(client.clone());
    }
    let client = Arc::new(InterClient::new(configuration)?);
    if cache.len() >= 128 {
        if let Some(oldest) = cache
            .iter()
            .min_by_key(|(_, (_, time))| *time)
            .map(|(key, _)| key.clone())
        {
            cache.remove(&oldest);
        }
    }
    cache.insert(key, (client.clone(), Instant::now()));
    Ok(client)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rcgen::{BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair};
    use rustls::{
        pki_types::{CertificateDer, PrivatePkcs8KeyDer},
        RootCertStore, ServerConfig,
    };
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    pub(crate) async fn fixture(
        responses: Vec<(u16, impl Into<String>)>,
    ) -> (
        InterClient,
        Arc<Mutex<Vec<String>>>,
        tokio::task::JoinHandle<()>,
    ) {
        let responses: Vec<(u16, String)> = responses
            .into_iter()
            .map(|(status, body)| (status, body.into()))
            .collect();
        let ca_key = KeyPair::generate().unwrap();
        let mut ca_params = CertificateParams::new(vec![]).unwrap();
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca = ca_params.self_signed(&ca_key).unwrap();
        let server_key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec!["localhost".into()]).unwrap();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let server_cert = params.signed_by(&server_key, &ca, &ca_key).unwrap();
        let client_key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec![]).unwrap();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let client_cert = params.signed_by(&client_key, &ca, &ca_key).unwrap();
        let mut roots = RootCertStore::empty();
        roots.add(ca.der().clone()).unwrap();
        let verifier = rustls::server::WebPkiClientVerifier::builder(Arc::new(roots))
            .build()
            .unwrap();
        let config = ServerConfig::builder()
            .with_client_cert_verifier(verifier)
            .with_single_cert(
                vec![CertificateDer::from(server_cert.der().to_vec())],
                PrivatePkcs8KeyDer::from(server_key.serialize_der()).into(),
            )
            .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let records = Arc::new(Mutex::new(Vec::new()));
        let output = records.clone();
        let task = tokio::spawn(async move {
            let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
            for (status, body) in responses {
                let (socket, _) = listener.accept().await.unwrap();
                let mut tls = acceptor.accept(socket).await.unwrap();
                let mut data = Vec::new();
                let mut buffer = [0u8; 4096];
                loop {
                    let n = tls.read(&mut buffer).await.unwrap();
                    assert!(n > 0);
                    data.extend_from_slice(&buffer[..n]);
                    if let Some(end) = data.windows(4).position(|b| b == b"\r\n\r\n") {
                        let header = String::from_utf8_lossy(&data[..end]).to_lowercase();
                        let length = header
                            .lines()
                            .find_map(|l| {
                                l.strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if data.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                output.lock().await.push(String::from_utf8(data).unwrap());
                tls.write_all(format!("HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).as_bytes()).await.unwrap();
                let _ = tls.shutdown().await;
            }
        });
        let c = Configuration {
            client_id: "client-test".into(),
            client_secret: "secret-test".into(),
            certificate_pem: client_cert.pem(),
            private_key_pem: client_key.serialize_pem(),
            pix_key: "key-test".into(),
            bank_account: "123456".into(),
            ..Default::default()
        };
        let mut client = InterClient::new(c.clone()).unwrap();
        client.base = format!("https://localhost:{}", address.port());
        client.http = Client::builder()
            .identity(
                reqwest::Identity::from_pem(
                    format!("{}\n{}", c.certificate_pem, c.private_key_pem).as_bytes(),
                )
                .unwrap(),
            )
            .add_root_certificate(reqwest::Certificate::from_pem(ca.pem().as_bytes()).unwrap())
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        (client, records, task)
    }
    #[tokio::test]
    async fn mtls_oauth_singleflight_and_idempotent_put() {
        let (client, records, task) = fixture(vec![
            (
                200,
                r#"{"access_token":"TOKEN","token_type":"Bearer","expires_in":3600}"#,
            ),
            (200, r#"{"status":"ATIVA"}"#),
        ])
        .await;
        let (a, b) = tokio::join!(client.check_connection(), client.check_connection());
        a.unwrap();
        b.unwrap();
        client
            .create(
                "NM01234567890123456789012345678901",
                &serde_json::json!({"valor":{"original":"10.00"}}),
            )
            .await
            .unwrap();
        task.await.unwrap();
        let records = records.lock().await;
        assert_eq!(records.len(), 2);
        assert!(records[0].starts_with("POST /oauth/v2/token"));
        assert!(records[0].contains("scope=cob.read+cob.write"));
        assert!(records[1].starts_with("PUT /pix/v2/cob/NM01234567890123456789012345678901"));
        assert!(records[1]
            .to_lowercase()
            .contains("authorization: bearer token"));
        assert!(records[1].contains("x-conta-corrente: 123456"));
    }
    #[tokio::test]
    async fn unauthorized_refreshes_once_and_rate_limit_is_not_retried() {
        let (client, _, task) = fixture(vec![
            (
                200,
                r#"{"access_token":"OLD","token_type":"Bearer","expires_in":3600}"#,
            ),
            (401, "{}"),
            (
                200,
                r#"{"access_token":"NEW","token_type":"Bearer","expires_in":3600}"#,
            ),
            (429, "secret upstream detail"),
        ])
        .await;
        assert_eq!(
            client
                .get("NM01234567890123456789012345678901")
                .await
                .unwrap_err(),
            Error::RateLimited
        );
        task.await.unwrap();
    }
    #[tokio::test]
    async fn explicitly_missing_bank_permissions_are_rejected() {
        let(client,_,task)=fixture(vec![(200,r#"{"access_token":"TOKEN","token_type":"Bearer","expires_in":3600,"scope":"cob.read"}"#)]).await;
        assert_eq!(
            client.check_connection().await.unwrap_err(),
            Error::Unauthorized
        );
        task.await.unwrap();
    }
    #[tokio::test]
    async fn redirects_are_rejected_without_forwarding_credentials() {
        let (client, _, task) = fixture(vec![(302, "secret detail")]).await;
        assert_eq!(
            client.check_connection().await.unwrap_err(),
            Error::Rejected
        );
        task.await.unwrap();
    }
}
