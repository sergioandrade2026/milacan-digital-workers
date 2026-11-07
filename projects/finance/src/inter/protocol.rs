//! Validate the payment protocol independently of localized display formats.
use super::Error;
use std::collections::BTreeMap;
pub(super) fn cents(value: &str) -> Result<i64, Error> {
    let (whole, fraction) = value.split_once('.').ok_or(Error::InvalidResponse)?;
    if whole.is_empty()
        || whole.len() > 10
        || fraction.len() != 2
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(Error::InvalidResponse);
    }
    crate::domain::decimal(value).map_err(|_| Error::InvalidResponse)
}
fn fields(bytes: &[u8]) -> Result<BTreeMap<&str, &str>, Error> {
    let mut result = BTreeMap::new();
    let mut at = 0;
    while at < bytes.len() {
        let header = bytes.get(at..at + 4).ok_or(Error::InvalidResponse)?;
        if !header.iter().all(u8::is_ascii_digit) {
            return Err(Error::InvalidResponse);
        }
        let len = usize::from(header[2] - b'0') * 10 + usize::from(header[3] - b'0');
        let id = std::str::from_utf8(&header[..2]).map_err(|_| Error::InvalidResponse)?;
        let data = std::str::from_utf8(
            bytes
                .get(at + 4..at + 4 + len)
                .ok_or(Error::InvalidResponse)?,
        )
        .map_err(|_| Error::InvalidResponse)?;
        if result.insert(id, data).is_some() {
            return Err(Error::InvalidResponse);
        }
        at += 4 + len;
    }
    Ok(result)
}
fn crc(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for byte in bytes {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
/// A dynamic Pix BR Code must have a valid CRC, currency/country and a Pix location.
/// The bank remains authoritative for the location; the server never follows this URL.
pub(super) fn br_code(code: &str, amount: i64, txid: &str) -> Result<(), Error> {
    let bytes = code.as_bytes();
    if bytes.len() < 12 || bytes.len() > 2048 || bytes.iter().any(|b| b.is_ascii_control()) {
        return Err(Error::InvalidResponse);
    }
    let tail = &bytes[bytes.len() - 8..];
    if &tail[..4] != b"6304" {
        return Err(Error::InvalidResponse);
    }
    let expected = std::str::from_utf8(&tail[4..])
        .ok()
        .and_then(|v| u16::from_str_radix(v, 16).ok())
        .ok_or(Error::InvalidResponse)?;
    if crc(&bytes[..bytes.len() - 4]) != expected {
        return Err(Error::InvalidResponse);
    }
    let root = fields(bytes)?;
    if root.get("00") != Some(&"01")
        || root.get("01") != Some(&"12")
        || root.get("53") != Some(&"986")
        || root.get("58") != Some(&"BR")
        || root.get("59").is_none_or(|v| v.is_empty())
        || root.get("60").is_none_or(|v| v.is_empty())
    {
        return Err(Error::InvalidResponse);
    }
    if let Some(value) = root.get("54") {
        if cents(value)? != amount {
            return Err(Error::InvalidResponse);
        }
    }
    let mut pix = false;
    for (id, value) in &root {
        if ("26"..="51").contains(id) {
            let merchant = fields(value.as_bytes())?;
            if merchant
                .get("00")
                .is_some_and(|v| v.eq_ignore_ascii_case("br.gov.bcb.pix"))
            {
                if pix {
                    return Err(Error::InvalidResponse);
                }
                pix = true;
                let loc = merchant.get("25").ok_or(Error::InvalidResponse)?;
                let url = reqwest::Url::parse(&format!("https://{loc}"))
                    .map_err(|_| Error::InvalidResponse)?;
                if url.host_str().is_none()
                    || url
                        .host_str()
                        .is_some_and(|h| h == "localhost" || h.parse::<std::net::IpAddr>().is_ok())
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.fragment().is_some()
                    || loc.chars().any(char::is_whitespace)
                {
                    return Err(Error::InvalidResponse);
                }
            }
        }
    }
    if !pix {
        return Err(Error::InvalidResponse);
    }
    if let Some(additional) = root.get("62") {
        let additional = fields(additional.as_bytes())?;
        if additional
            .get("05")
            .is_some_and(|id| *id != "***" && *id != txid)
        {
            return Err(Error::InvalidResponse);
        }
    }
    Ok(())
}
#[cfg(test)]
pub(super) fn fixture_code(amount: i64) -> String {
    fn f(id: &str, value: &str) -> String {
        format!("{id}{:02}{value}", value.len())
    }
    let merchant = format!(
        "{}{}",
        f("00", "br.gov.bcb.pix"),
        f("25", "pix.example.com/qr/test")
    );
    let value = format!(
        "000201010212{}520400005303986{}5802BR{}{}62070503***6304",
        f("26", &merchant),
        f("54", &format!("{}.{:02}", amount / 100, amount % 100)),
        f("59", "TESTE"),
        f("60", "BRASILIA")
    );
    format!("{value}{:04X}", crc(value.as_bytes()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn br_code_rejects_corruption_wrong_amount_static_and_duplicate_fields() {
        let good = fixture_code(1000);
        assert!(br_code(&good, 1000, "txid").is_ok());
        assert!(br_code(&good, 1001, "txid").is_err());
        let mut corrupt = good.clone().into_bytes();
        corrupt[4] = b'9';
        assert!(br_code(std::str::from_utf8(&corrupt).unwrap(), 1000, "txid").is_err());
        for value in ["10,00", "10.0", "1e1", "+10.00", " 10.00", "10.000"] {
            assert!(cents(value).is_err());
        }
        assert_eq!(cents("10.00").unwrap(), 1000);
        assert!(fields(b"000201000201").is_err());
        assert!(fields(b"000501").is_err());
    }
}
