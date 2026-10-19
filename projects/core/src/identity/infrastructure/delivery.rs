use crate::runtime::database::{directory, error};
pub fn local_enabled() -> bool {
    std::env::var("NUMAMATSU_LOCAL_MAIL").as_deref() == Ok("1")
}
pub fn deliver(email: &str, purpose: &str, token: &str) -> Result<(), String> {
    if !local_enabled() {
        return Err("Entrega de e-mail não configurada. Configure o adaptador antes de habilitar cadastro e recuperação.".into());
    }
    let root = directory().join("mail");
    std::fs::create_dir_all(&root).map_err(error)?;
    let origin =
        std::env::var("NUMAMATSU_ORIGIN").unwrap_or_else(|_| "http://localhost:8080".into());
    let route = if purpose == "verify" {
        "confirmar"
    } else {
        "redefinir"
    };
    std::fs::write(root.join(format!("{}.txt",super::secrets::id())),format!("Para: {email}\nAbra: {origin}/{route}/{token}\nMensagem de teste local. Não publique esta pasta.\n")).map_err(error)
}
