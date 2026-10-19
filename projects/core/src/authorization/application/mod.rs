use crate::identity::domain::Session;
use numamatsu_contracts::access::Permission;
pub fn admin(session: &Session) -> Result<(), String> {
    if session.user.platform_admin {
        Ok(())
    } else {
        Err("Acesso restrito à administração da plataforma.".into())
    }
}
pub fn account(session: &Session, permission: Permission) -> Result<&str, String> {
    if !session.permissions.contains(&permission) {
        return Err("Você não tem permissão para esta operação.".into());
    }
    session
        .account_id
        .as_deref()
        .ok_or_else(|| "Selecione uma conta.".into())
}
