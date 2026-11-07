use serde::{Deserialize, Serialize};
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub id: String,
    pub cents: i64,
    pub discount_bps: i64,
    pub show_price: bool,
    pub share_price: bool,
}
impl Price {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.len() != 32
            || !self.id.bytes().all(|c| c.is_ascii_hexdigit())
            || !(0..=99_999_999_999).contains(&self.cents)
            || !(0..=9900).contains(&self.discount_bps)
        {
            return Err("Informe um preço válido e um desconto de até 99%.".into());
        }
        Ok(())
    }
    pub fn total(&self) -> i64 {
        self.cents - self.cents * self.discount_bps / 10000
    }
}
pub fn money(cents: i64) -> String {
    format!("R$ {},{:02}", cents / 100, cents % 100)
}
pub fn decimal(raw: &str) -> Result<i64, String> {
    let s = raw.trim().to_owned();
    let s = s.replace(',', ".");
    let mut p = s.split('.');
    let whole = p.next().unwrap_or("");
    let fraction = p.next().unwrap_or("");
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || p.next().is_some()
    {
        return Err("Use um valor com até duas casas decimais.".into());
    }
    whole
        .parse::<i64>()
        .ok()
        .and_then(|v| v.checked_mul(100))
        .and_then(|v| {
            format!("{fraction:0<2}")
                .parse::<i64>()
                .ok()
                .and_then(|c| v.checked_add(c))
        })
        .filter(|v| *v <= 99_999_999_999)
        .ok_or_else(|| "Valor inválido.".into())
}
pub fn buyer(name: &str, cpf: &str) -> Result<(String, String), String> {
    let name = name.trim();
    if name.len() < 3
        || name.chars().count() > 120
        || name
            .chars()
            .any(|c| !c.is_alphabetic() && !" '-".contains(c))
    {
        return Err("Informe seu nome completo.".into());
    }
    if cpf
        .bytes()
        .any(|c| !c.is_ascii_digit() && !b".- ".contains(&c))
    {
        return Err("CPF inválido.".into());
    }
    let digits: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    if digits.len() != 11 || digits.iter().all(|v| *v == digits[0]) {
        return Err("CPF inválido.".into());
    }
    for n in [9, 10] {
        let sum: u32 = digits[..n]
            .iter()
            .enumerate()
            .map(|(i, d)| *d * (n + 1 - i) as u32)
            .sum();
        let check = (sum * 10 % 11) % 10;
        if digits[n] != check {
            return Err("CPF inválido.".into());
        }
    }
    Ok((
        name.into(),
        digits
            .iter()
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect(),
    ))
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sale {
    pub id: String,
    pub item_id: String,
    pub name: String,
    pub kind: String,
    pub buyer: String,
    pub amount: i64,
    pub discount: i64,
    pub created: i64,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metric {
    pub id: String,
    pub name: String,
    pub count: i64,
    pub revenue: i64,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub production: bool,
    pub count: i64,
    pub revenue: i64,
    pub discounts: i64,
    pub previous_revenue: i64,
    pub ranking: Vec<Metric>,
    pub daily: Vec<Metric>,
    pub sales: Vec<Sale>,
    pub insights: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Payment {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub mode: crate::inter::PaymentMode,
    #[serde(default)]
    pub paid: bool,
    #[serde(default)]
    pub state: String,
    pub token: String,
    pub code: String,
    pub qr: String,
    pub amount: i64,
    pub name: String,
    pub expires: i64,
}
/// The real Inter adapter must create charges server-side and confirm them only by
/// verified provider reconciliation. The simulator never creates a payable Pix.
#[cfg(feature = "server")]
pub trait PaymentGateway {
    fn create(&self, token: &str, amount: i64, name: &str, expires: i64)
        -> Result<Payment, String>;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_cpf_and_money_without_floats() {
        assert!(buyer("Maria Silva", "529.982.247-25").is_ok());
        for cpf in ["11111111111", "52998224724", "52998224725x", ""] {
            assert!(buyer("Maria Silva", cpf).is_err())
        }
        assert_eq!(decimal("19,99").unwrap(), 1999);
        for v in ["-1", "1.001", "1e4", "999999999999999999999999"] {
            assert!(decimal(v).is_err())
        }
    }
    #[test]
    fn discounts_use_cents() {
        let p = Price {
            id: "a".repeat(32),
            cents: 1999,
            discount_bps: 1000,
            ..Price::default()
        };
        p.validate().unwrap();
        assert_eq!(p.total(), 1800);
        assert!(Price {
            discount_bps: 10001,
            ..p
        }
        .validate()
        .is_err())
    }
}
