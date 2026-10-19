use crate::{
    authorization::application::account,
    identity::domain::{email, Session},
    memberships::{
        domain::{Member, MemberRole},
        infrastructure,
    },
    runtime::database::{error, Database},
};
use numamatsu_contracts::access::Permission;
use rusqlite::{params, OptionalExtension};
pub fn list(db: &Database, s: &Session) -> Result<Vec<Member>, String> {
    let id = account(s, Permission::TeamManage)?;
    infrastructure::list(&db.connection, id)
}
pub fn add(db: &mut Database, s: &Session, address: &str, role: MemberRole) -> Result<(), String> {
    let id = account(s, Permission::TeamManage)?;
    if role == MemberRole::Owner {
        return Err("Não é possível criar outro proprietário por este fluxo.".into());
    }
    if Permission::ALL
        .into_iter()
        .any(|p| role.permits(p) && !s.permissions.contains(&p))
    {
        return Err("Você não pode delegar permissões que não possui.".into());
    }
    let address = email(address)?;
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    let user:Option<String>=tx.query_row("SELECT id FROM core_users WHERE email=?1 AND verified=1 AND active=1 AND platform_admin=0", rusqlite::params![address],|r|r.get(0)).optional().map_err(error)?;
    let user = user.ok_or("Usuário não disponível. Ele deve ter uma conta confirmada.")?;
    let count: u32 = tx
        .query_row(
            "SELECT count(*) FROM core_members WHERE account_id=?1",
            rusqlite::params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    let (key, version): (String, i64) = tx
        .query_row(
            "SELECT plan_key,plan_version FROM core_subscriptions WHERE account_id=?1",
            rusqlite::params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(error)?;
    let plan = crate::plans::infrastructure::get(&tx, &key, Some(version))?;
    if count >= plan.max_members {
        return Err("Limite de integrantes atingido. Escolha outro plano.".into());
    }
    tx.execute(
        "INSERT INTO core_members(user_id,account_id,role) VALUES(?1,?2,?3)",
        params![user, id, role.key()],
    )
    .map_err(|_| "Este usuário já integra a conta.".to_string())?;
    crate::audit::record(&tx, &s.user.id, Some(id), "member.added", &user)?;
    tx.commit().map_err(error)
}
fn protect(db: &rusqlite::Connection, id: &str, user: &str) -> Result<(), String> {
    let role: String = db
        .query_row(
            "SELECT role FROM core_members WHERE user_id=?1 AND account_id=?2",
            params![user, id],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?
        .ok_or("Integrante não encontrado nesta conta.")?;
    if role == "owner" {
        return Err("O proprietário precisa permanecer na conta.".into());
    }
    Ok(())
}
pub fn update(
    db: &mut Database,
    s: &Session,
    user: &str,
    role: MemberRole,
    permissions: Vec<Permission>,
) -> Result<(), String> {
    let id = account(s, Permission::TeamManage)?;
    if role == MemberRole::Owner || user == s.user.id {
        return Err("Não altere o proprietário nem suas próprias permissões neste fluxo.".into());
    }
    if permissions.iter().any(|p| !s.permissions.contains(p)) {
        return Err("Você não pode delegar permissões que não possui.".into());
    }
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    protect(&tx, id, user)?;
    tx.execute(
        "UPDATE core_members SET role=?1 WHERE account_id=?2 AND user_id=?3",
        params![role.key(), id, user],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_permissions WHERE user_id=?1 AND account_id=?2",
        params![user, id],
    )
    .map_err(error)?;
    for p in Permission::ALL {
        tx.execute(
            "INSERT INTO core_permissions VALUES(?1,?2,?3,?4)",
            params![user, id, p.key(), permissions.contains(&p)],
        )
        .map_err(error)?;
    }
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=?1",
        rusqlite::params![user],
    )
    .map_err(error)?;
    crate::audit::record(
        &tx,
        &s.user.id,
        Some(id),
        "member.permissions_changed",
        user,
    )?;
    tx.commit().map_err(error)
}
pub fn remove(db: &mut Database, s: &Session, user: &str) -> Result<(), String> {
    let id = account(s, Permission::TeamManage)?;
    if user == s.user.id {
        return Err("Não é possível remover seu próprio acesso.".into());
    }
    let tx = db
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(error)?;
    protect(&tx, id, user)?;
    tx.execute(
        "DELETE FROM core_members WHERE user_id=?1 AND account_id=?2",
        params![user, id],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=?1",
        rusqlite::params![user],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(id), "member.removed", user)?;
    tx.commit().map_err(error)
}

impl crate::memberships::ports::Repository for crate::runtime::database::Database {
    fn list(&self, s: &Session) -> Result<Vec<Member>, String> {
        list(self, s)
    }
    fn add(&mut self, s: &Session, address: &str, role: MemberRole) -> Result<(), String> {
        add(self, s, address, role)
    }
    fn update(
        &mut self,
        s: &Session,
        user: &str,
        role: MemberRole,
        permissions: Vec<Permission>,
    ) -> Result<(), String> {
        update(self, s, user, role, permissions)
    }
    fn remove(&mut self, s: &Session, user: &str) -> Result<(), String> {
        remove(self, s, user)
    }
}
