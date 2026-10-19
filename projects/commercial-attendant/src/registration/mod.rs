use numamatsu_contracts::modules::ModuleManifest;

pub fn manifest() -> ModuleManifest {
    ModuleManifest {
        key: "commercial-attendant".into(),
        name: "Atendente Comercial".into(),
        description: "Atendimento integrado ao WhatsApp e n8n, com acesso controlado ao catálogo."
            .into(),
        version: env!("CARGO_PKG_VERSION").into(),
        available: true,
    }
}
