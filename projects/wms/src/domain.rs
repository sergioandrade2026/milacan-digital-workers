use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    #[serde(default)]
    pub show_stock: bool,
    #[serde(default)]
    pub share_stock: bool,
    pub catalog_active: bool,
    pub id: String,
    pub version: i64,
    pub name: String,
    pub unit: String,
    pub initial_quantity: String,
    pub threshold: String,
    pub order_quantity: String,
    pub supplier_url: String,
    /// Empty on edit preserves the saved headers. An explicit {} clears them.
    pub headers_json: String,
    pub body_json: String,
    pub automatic: bool,
    pub interval_minutes: u32,
}
impl Default for Draft {
    fn default() -> Self {
        Self { show_stock:false,share_stock:false,catalog_active:true, id: String::new(), version: 0, name: String::new(), unit: "un".into(), initial_quantity: "0".into(), threshold: "1".into(), order_quantity: "1".into(), supplier_url: String::new(), headers_json: "{}".into(), body_json: "{\n  \"item_id\": \"{{item_id}}\",\n  \"item\": \"{{name}}\",\n  \"quantidade\": \"{{order_quantity}}\",\n  \"unidade\": \"{{unit}}\"\n}".into(), automatic: false, interval_minutes: 1440 }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub catalog_active: bool,
    pub id: String,
    pub name: String,
    pub unit: String,
    pub quantity: i64,
    pub threshold: i64,
    pub order_quantity: i64,
    pub automatic: bool,
    pub interval_minutes: u32,
    pub version: i64,
    pub configured: bool,
    pub last_status: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    pub id: String,
    pub item_id: String,
    pub name: String,
    pub unit: String,
    pub quantity: i64,
    pub threshold: i64,
    pub unread: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub id: String,
    pub item_name: String,
    pub status: String,
    pub automatic: bool,
    pub created: i64,
    pub http_status: Option<i64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Movement {
    pub item_name: String,
    pub delta: i64,
    pub balance: i64,
    pub reason: String,
    pub created: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Overview {
    pub items: Vec<Item>,
    pub alerts: Vec<Alert>,
    pub attempts: Vec<Attempt>,
    pub movements: Vec<Movement>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Supplier {
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: serde_json::Value,
}
impl Draft {
    pub fn validate(mut self) -> Result<Self, String> {
        self.name = self.name.trim().into();
        self.unit = self.unit.trim().into();
        self.supplier_url = self.supplier_url.trim().into();
        if self.name.is_empty()
            || self.name.chars().count() > 200
            || self.unit.is_empty()
            || self.unit.chars().count() > 24
        {
            return Err("Informe o nome (até 200 caracteres) e a unidade (até 24).".into());
        }
        for value in [
            &self.initial_quantity,
            &self.threshold,
            &self.order_quantity,
        ] {
            quantity(value)?;
        }
        if quantity(&self.order_quantity)? == 0 {
            return Err("A quantidade de compra deve ser maior que zero.".into());
        }
        if !(1..=10080).contains(&self.interval_minutes) {
            return Err("Defina um intervalo entre 1 e 10080 minutos (7 dias).".into());
        }
        if !self.id.is_empty()
            && (self.id.len() != 32 || !self.id.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("Item inválido.".into());
        }
        if self.automatic && self.supplier_url.is_empty() {
            return Err(
                "Configure o POST do fornecedor antes de ativar o envio automático.".into(),
            );
        }
        if !self.supplier_url.is_empty() {
            validate_url(&self.supplier_url)?;
            if self.headers_json.len() > 16384 || self.body_json.len() > 65536 {
                return Err("A configuração do POST é muito grande.".into());
            }
            if !self.headers_json.trim().is_empty() {
                headers(&self.headers_json)?;
            }
            let body: serde_json::Value = serde_json::from_str(&self.body_json)
                .map_err(|_| "O corpo do POST deve ser um JSON válido.".to_owned())?;
            if !body.is_object() && !body.is_array() {
                return Err("Use um objeto ou lista JSON no corpo do POST.".into());
            }
        }
        Ok(self)
    }
}
pub fn headers(json: &str) -> Result<BTreeMap<String, String>, String> {
    let result: BTreeMap<String, String> = serde_json::from_str(json)
        .map_err(|_| "Os cabeçalhos devem ser um JSON com nomes e valores de texto.".to_owned())?;
    if result.len() > 32 {
        return Err("Use no máximo 32 cabeçalhos.".into());
    }
    for (name, value) in &result {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
            || value.len() > 8192
            || !value.bytes().all(|b| b == b'\t' || (b >= 32 && b != 127))
            || [
                "host",
                "content-length",
                "connection",
                "transfer-encoding",
                "proxy-authorization",
                "proxy-connection",
                "upgrade",
                "idempotency-key",
            ]
            .contains(&name.to_ascii_lowercase().as_str())
        {
            return Err("Cabeçalho não permitido ou inválido.".into());
        }
    }
    Ok(result)
}
pub fn validate_url(value: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(value)
        .map_err(|_| "Informe um endereço HTTPS válido do fornecedor.".to_owned())?;
    let host = url.host_str().unwrap_or("");
    if url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || host.is_empty()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || value.len() > 2048
        || host.eq_ignore_ascii_case("localhost")
        || host.ends_with(".localhost")
        || host.ends_with(".local")
    {
        return Err("Use um endereço público HTTPS do fornecedor, na porta 443, sem usuário ou senha na URL.".into());
    }
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
        if !public_ip(ip) {
            return Err("O endereço do fornecedor precisa ser público.".into());
        }
    }
    Ok(url)
}
pub fn public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_broadcast()
                || ip.is_documentation()
                || a == 0
                || a >= 240
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && (b == 18 || b == 19))
                || (a == 192 && b == 0 && c == 0))
        }
        std::net::IpAddr::V6(ip) => {
            let s = ip.segments();
            (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && (s[1] == 0xdb8 || s[1] < 0x200))
        }
    }
}
/// Fixed-point thousandths: no floating-point loss when registering supplies by kg/litre.
pub fn quantity(value: &str) -> Result<i64, String> {
    let value = value.trim().replace(',', ".");
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next().unwrap_or("");
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 3
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || parts.next().is_some()
    {
        return Err("Informe uma quantidade positiva ou zero, com até 3 casas decimais.".into());
    }
    let whole: i64 = whole
        .parse()
        .map_err(|_| "Quantidade muito grande.".to_owned())?;
    let fraction: i64 = format!("{fraction:0<3}")
        .parse()
        .map_err(|_| "Quantidade inválida.".to_owned())?;
    whole
        .checked_mul(1000)
        .and_then(|v| v.checked_add(fraction))
        .filter(|v| *v <= 1_000_000_000_000)
        .ok_or_else(|| "Quantidade muito grande.".into())
}
pub fn display_quantity(value: i64) -> String {
    let sign = if value < 0 { "-" } else { "" };
    let value = value.unsigned_abs();
    if value.is_multiple_of(1000) {
        format!("{sign}{}", value / 1000)
    } else {
        format!("{sign}{}.{:03}", value / 1000, value % 1000)
            .trim_end_matches('0')
            .into()
    }
}
pub fn payload(
    mut value: serde_json::Value,
    item: &Item,
    account: &str,
    request: &str,
) -> serde_json::Value {
    fn fill(v: &mut serde_json::Value, vars: &BTreeMap<&str, serde_json::Value>) {
        match v {
            serde_json::Value::String(s) => {
                for (key, value) in vars {
                    let tag = format!("{{{{{key}}}}}");
                    if *s == tag {
                        *v = value.clone();
                        return;
                    }
                }
                for (key, value) in vars {
                    let text = value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string());
                    *s = s.replace(&format!("{{{{{key}}}}}"), &text);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    fill(item, vars)
                }
            }
            serde_json::Value::Object(map) => {
                for value in map.values_mut() {
                    fill(value, vars)
                }
            }
            _ => {}
        }
    }
    let number = |v| {
        serde_json::from_str::<serde_json::Value>(&display_quantity(v))
            .unwrap_or(serde_json::Value::Null)
    };
    let vars = BTreeMap::from([
        ("item_id", item.id.clone().into()),
        ("name", item.name.clone().into()),
        ("unit", item.unit.clone().into()),
        ("account_id", account.into()),
        ("request_id", request.into()),
        ("quantity", number(item.quantity)),
        ("threshold", number(item.threshold)),
        ("order_quantity", number(item.order_quantity)),
    ]);
    fill(&mut value, &vars);
    value
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantities_are_exact_and_validate_limits() {
        assert_eq!(quantity("1,005").unwrap(), 1005);
        assert_eq!(display_quantity(1005), "1.005");
        for q in ["-1", "1.0001", "NaN", "1e3", "99999999999999"] {
            assert!(quantity(q).is_err());
        }
    }
    #[test]
    fn supplier_config_rejects_executable_or_internal_targets() {
        for u in [
            "http://supplier.example",
            "https://localhost",
            "https://127.0.0.1",
            "https://[::1]",
            "https://169.254.169.254",
            "https://user:pass@supplier.example",
        ] {
            assert!(validate_url(u).is_err(), "{u}");
        }
        assert!(headers(r#"{"Host":"local"}"#).is_err());
        assert!(headers(r#"{"X-Test":"a\r\nb"}"#).is_err());
        assert!(Draft {
            automatic: true,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
}
