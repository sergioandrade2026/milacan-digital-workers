use numamatsu_contracts::modules::ModuleManifest;
pub fn manifest() -> ModuleManifest {
    ModuleManifest {
        key: "portfolio".into(),
        name: "Portfólio".into(),
        description: "Seu site de produtos e serviços, com a identidade do seu negócio.".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        available: true,
    }
}
