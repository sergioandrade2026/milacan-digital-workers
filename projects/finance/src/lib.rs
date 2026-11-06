pub mod domain;
#[cfg(feature = "server")]
pub mod infrastructure;
pub mod inter;
pub mod registration {
    pub fn manifest() -> numamatsu_contracts::modules::ModuleManifest {
        numamatsu_contracts::modules::ModuleManifest {
            key: "finance".into(),
            name: "Financeiro".into(),
            description: "Preços, descontos, vendas e indicadores do seu negócio.".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            available: true,
        }
    }
}
