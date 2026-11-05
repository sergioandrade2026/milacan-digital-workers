use numamatsu_contracts::modules::ModuleManifest;
pub fn manifest() -> ModuleManifest {
    ModuleManifest {
        key: "wms".into(),
        name: "Gestão de estoques".into(),
        description: "Controle de estoque, alertas de reposição e pedidos ao fornecedor.".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        available: true,
    }
}
