use crate::identity::domain::Session;
use numamatsu_contracts::access::Permission;
pub fn templates(session: &Session) -> Result<(), String> {
    if (session.user.platform_admin || session.template_editor)
        && !session.user.must_change_password
    {
        Ok(())
    } else {
        Err("Acesso restrito ao editor de templates.".into())
    }
}

pub fn admin(session: &Session) -> Result<(), String> {
    if session.user.platform_admin && !session.user.must_change_password {
        Ok(())
    } else {
        Err("Acesso restrito à administração da plataforma.".into())
    }
}
pub fn account(session: &Session, permission: Permission) -> Result<&str, String> {
    if session.user.must_change_password || !session.permissions.contains(&permission) {
        return Err("Você não tem permissão para esta operação.".into());
    }
    session
        .account_id
        .as_deref()
        .ok_or_else(|| "Selecione uma conta.".into())
}
