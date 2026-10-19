use numamatsu_contracts::modules::ModuleManifest;

pub fn manifest() -> ModuleManifest {
    ModuleManifest {
        key: "commercial-attendant".into(),
        name: "Atendente Comercial".into(),
        description:
            "Atendimento comercial para o seu negócio. Funcionalidades em desenvolvimento.".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        // The module can be configured now; business functionality will be added separately.
        available: true,
    }
}
