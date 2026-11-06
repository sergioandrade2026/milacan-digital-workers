use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Domain {
    pub host: String,
    pub token: String,
    pub verified_at: i64,
    pub checked_at: i64,
}
pub fn normalize(input: &str) -> Result<String, String> {
    let host = input.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.len() > 253 || host.parse::<std::net::IpAddr>().is_ok() || !host.is_ascii() {
        return Err("Informe um domínio válido, como www.suaempresa.com.br.".into());
    }
    let labels: Vec<_> = host.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|l| {
            l.is_empty()
                || l.len() > 63
                || l.starts_with('-')
                || l.ends_with('-')
                || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        || !labels
            .last()
            .is_some_and(|l| l.len() >= 2 && l.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        return Err("Informe somente o domínio, sem https:// ou caminhos.".into());
    }
    if host == "numamatsu.site"
        || host.ends_with(".numamatsu.site")
        || [
            "localhost",
            "local",
            "internal",
            "test",
            "invalid",
            "example",
        ]
        .iter()
        .any(|suffix| host.ends_with(&format!(".{suffix}")))
    {
        return Err("Este domínio não está disponível para conexão.".into());
    }
    Ok(host)
}
#[cfg(feature = "server")]
pub mod repository;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_public_names_and_rejects_urls_and_internal_hosts() {
        assert_eq!(normalize(" WWW.Loja.COM.BR. ").unwrap(), "www.loja.com.br");
        for s in [
            "https://loja.com",
            "loja.com/path",
            "127.0.0.1",
            "foo.local",
            "n8n.numamatsu.site",
            "foo..com",
            "-foo.com",
            "foo.com:443",
            "loja.com@evil.com",
            "*.loja.com",
            "foo.com?x",
        ] {
            assert!(normalize(s).is_err(), "{s}");
        }
    }
}
