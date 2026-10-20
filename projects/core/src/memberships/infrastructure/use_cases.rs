use crate::{
    identity::domain::Session,
    memberships::{
        domain::{Member, MemberRole},
        infrastructure,
    },
    runtime::database::{error, Database},
};
use numamatsu_contracts::access::Permission;
use numamatsu_storage::{params, OptionalExtension};
pub fn list(db: &Database, s: &Session) -> Result<Vec<Member>, String> {
    let id = super::invitations::owner(db, s)?;
    infrastructure::list(&db.connection, id)
}
pub fn add(db: &mut Database, s: &Session, address: &str, role: MemberRole) -> Result<(), String> {
    super::invitations::invite(
        db,
        s,
        address,
        role,
        Permission::ALL
            .into_iter()
            .filter(|p| role.permits(*p))
            .collect(),
    )
    .map(|_| ())
}

fn protect(db: &numamatsu_storage::Connection, id: &str, user: &str) -> Result<(), String> {
    let role: String = db
        .query_row(
            "SELECT role FROM core_members WHERE user_id=$1 AND account_id=$2",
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
    if permissions
        .iter()
        .any(|p| *p == Permission::TeamManage || !s.permissions.contains(p))
    {
        return Err("Você não pode delegar permissões que não possui.".into());
    }
    let id = super::invitations::owner(db, s)?;
    if role == MemberRole::Owner || user == s.user.id {
        return Err("Não altere o proprietário nem suas próprias permissões neste fluxo.".into());
    }
    let tx = db.connection.transaction().map_err(error)?;
    protect(&tx, id, user)?;
    tx.execute(
        "UPDATE core_members SET role=$1 WHERE account_id=$2 AND user_id=$3",
        params![role.key(), id, user],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_permissions WHERE user_id=$1 AND account_id=$2",
        params![user, id],
    )
    .map_err(error)?;
    for p in Permission::ALL {
        tx.execute(
            "INSERT INTO core_permissions VALUES($1,$2,$3,$4)",
            params![user, id, p.key(), permissions.contains(&p)],
        )
        .map_err(error)?;
    }
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=$1 AND account_id=$2",
        numamatsu_storage::params![user, id],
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
    let id = super::invitations::owner(db, s)?;
    if user == s.user.id {
        return Err("Não é possível remover seu próprio acesso.".into());
    }
    let tx = db.connection.transaction().map_err(error)?;
    protect(&tx, id, user)?;
    tx.execute(
        "DELETE FROM core_members WHERE user_id=$1 AND account_id=$2",
        params![user, id],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=$1 AND account_id=$2",
        numamatsu_storage::params![user, id],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(id), "member.removed", user)?;
    tx.commit().map_err(error)
}

impl crate::memberships::ports::Repository for crate::runtime::database::Database {
    fn invite(
        &mut self,
        s: &Session,
        user: &str,
        role: MemberRole,
        permissions: Vec<Permission>,
    ) -> Result<String, String> {
        super::invitations::invite(self, s, user, role, permissions)
    }
    fn received(&self, s: &Session) -> Result<Vec<crate::memberships::domain::Invitation>, String> {
        super::invitations::received(self, s)
    }
    fn overview(&self, s: &Session) -> Result<crate::memberships::domain::TeamOverview, String> {
        super::invitations::overview(self, s)
    }
    fn respond(&mut self, s: &Session, id: &str, accept: bool) -> Result<(), String> {
        super::invitations::respond(self, s, id, accept)
    }
    fn cancel(&mut self, s: &Session, id: &str) -> Result<(), String> {
        super::invitations::cancel(self, s, id)
    }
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
