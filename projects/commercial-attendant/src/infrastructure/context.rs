//! Standard gzip transport: serialize directly into the compressor, without a second raw JSON buffer.
use crate::domain::Context;
use flate2::{write::GzEncoder, Compression};
pub fn accepts_gzip(header: &str) -> bool {
    header.split(',').any(|encoding| {
        let mut parts = encoding.trim().split(';');
        if !parts
            .next()
            .is_some_and(|name| name.trim().eq_ignore_ascii_case("gzip"))
        {
            return false;
        }
        parts.all(|part| match part.trim().split_once('=') {
            Some((name, value)) if name.trim().eq_ignore_ascii_case("q") => value
                .trim()
                .parse::<f32>()
                .is_ok_and(|q| q > 0.0 && q <= 1.0),
            _ => true,
        })
    })
}
pub fn encode(context: &Context, gzip: bool) -> Result<Vec<u8>, String> {
    if gzip {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(&mut encoder, context)
            .map_err(|_| "Falha ao preparar catálogo.".to_string())?;
        encoder
            .finish()
            .map_err(|_| "Falha ao compactar catálogo.".into())
    } else {
        serde_json::to_vec(context).map_err(|_| "Falha ao preparar catálogo.".into())
    }
}
/// Hash the authorized projection without duplicating its JSON in memory.
pub fn revision(context: &Context) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    struct Writer(Sha256);
    impl std::io::Write for Writer {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.update(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut writer = Writer(Sha256::new());
    serde_json::to_writer(
        &mut writer,
        &(
            &context.company_id,
            context.version,
            &context.business,
            &context.instructions,
            &context.categories,
            &context.items,
        ),
    )
    .map_err(|_| "Falha ao preparar catálogo.".to_owned())?;
    Ok(format!("{:x}", writer.0.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{build_context, Settings};
    use numamatsu_portfolio::{catalog::domain::Item, publication::domain::Settings as Portfolio};
    #[test]
    fn complete_context_roundtrips_gzip_without_blocked_fields_or_pagination() {
        let source: Vec<_> = (0..45)
            .map(|n| Item {
                id: format!("{n:032x}"),
                sku: format!("ITEM-{n}"),
                name: "Produto do catálogo".into(),
                description: "Descrição de demonstração".repeat(10),
                price: Some(987654),
                stock: Some(1234.into()),
                ..Item::new()
            })
            .collect();
        let settings = Settings::default();
        let context = build_context(&settings, &Portfolio::default(), &source, &[]);
        assert_eq!(context.items.len(), 45);
        let raw = encode(&context, false).unwrap();
        let compressed = encode(&context, true).unwrap();
        assert!(compressed.len() < raw.len());
        let mut decoder = flate2::read::GzDecoder::new(compressed.as_slice());
        let mut decoded = Vec::new();
        std::io::Read::read_to_end(&mut decoder, &mut decoded).unwrap();
        assert_eq!(decoded, raw);
        assert_eq!(
            serde_json::from_slice::<Context>(&decoded).unwrap(),
            context
        );
        let json = String::from_utf8(decoded).unwrap();
        assert!(!json.contains("price_cents"));
        assert!(!json.contains("stock"));
        assert!(accepts_gzip("br, gzip;q=0.8"));
        assert!(!accepts_gzip("gzip;q=0"));
        assert!(!accepts_gzip("br"));
        assert!(!accepts_gzip("gzip;q=invalid"));
    }
}
