use numamatsu_contracts::modules::ModuleManifest;
pub fn manifest() -> ModuleManifest {
    ModuleManifest {
        key: "wms".into(),
        name: "WMS".into(),
        description: "Gestão de armazéns, inventário e movimentações de produtos.".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        available: false,
    }
}
