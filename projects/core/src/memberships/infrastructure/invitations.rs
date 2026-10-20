use crate::{
    identity::domain::Session,
    memberships::domain::{Invitation, MemberRole, TeamOverview},
    runtime::{
        clock::now,
        database::{error, Database},
    },
};
use numamatsu_contracts::access::Permission;
use numamatsu_storage::{params, Connection, OptionalExtension};

pub(super) fn owner<'a>(db: &Database, s: &'a Session) -> Result<&'a str, String> {
    let id = crate::authorization::application::account(s, Permission::TeamManage)?;
    let valid:bool=db.connection.query_row("SELECT EXISTS(SELECT 1 FROM core_accounts a JOIN core_members m ON m.account_id=a.id WHERE a.id=$1 AND a.kind='organization' AND a.active=1 AND m.user_id=$2 AND m.role='owner')",params![id,s.user.id],|r|r.get(0)).map_err(error)?;
    if !valid {
        return Err("Somente o proprietário de uma empresa pode gerenciar a equipe.".into());
    }
    Ok(id)
}
fn permissions_valid(s: &Session, permissions: &[Permission]) -> Result<(), String> {
    if permissions
        .iter()
        .any(|p| *p == Permission::TeamManage || !s.permissions.contains(p))
    {
        return Err("Você não pode delegar estas permissões. A gestão da equipe é exclusiva do proprietário.".into());
    }
    Ok(())
}
fn capacity(db: &Connection, id: &str) -> Result<(), String> {
    let limit:u32=db.query_row("SELECT v.max_members FROM core_subscriptions s JOIN core_plan_versions v ON v.plan_key=s.plan_key AND v.version=(SELECT max(current.version) FROM core_plan_versions current WHERE current.plan_key=s.plan_key) WHERE s.account_id=$1",params![id],|r|r.get(0)).map_err(error)?;
    let count: u32 = db
        .query_row(
            "SELECT count(*) FROM core_members WHERE account_id=$1",
            params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if count >= limit {
        return Err(format!("Limite máximo de {limit} integrantes atingido, incluindo o proprietário. Altere o plano ou libere uma vaga."));
    }
    Ok(())
}
pub fn invite(
    db: &mut Database,
    s: &Session,
    user: &str,
    role: MemberRole,
    mut permissions: Vec<Permission>,
) -> Result<String, String> {
    permissions_valid(s, &permissions)?;
    let account = owner(db, s)?;
    if role == MemberRole::Owner {
        return Err("O convite não transfere a propriedade da empresa.".into());
    }
    let user = user.trim().replace('-', "").to_lowercase();
    if user.len() != 32 || !user.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Informe o ID do usuário, disponível no perfil dele.".into());
    }
    if user == s.user.id {
        return Err("Você já é o proprietário desta empresa.".into());
    }
    permissions.sort_by_key(|p| p.key());
    permissions.dedup();
    let tx = db.connection.transaction().map_err(error)?;
    tx.query_row(
        "SELECT id FROM core_accounts WHERE id=$1 FOR UPDATE",
        params![account],
        |r| r.get::<_, String>(0),
    )
    .map_err(error)?;
    capacity(&tx, account)?;
    let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM core_users u JOIN core_members m ON m.user_id=u.id AND m.role='owner' JOIN core_accounts a ON a.id=m.account_id WHERE u.id=$1 AND u.active=1 AND u.verified=1 AND u.platform_admin=0 AND a.kind='individual' AND a.active=1)",params![user],|r|r.get(0)).map_err(error)?;
    if !valid {
        return Err(
            "Usuário individual não disponível. Confira o ID e a confirmação do cadastro.".into(),
        );
    }
    let member: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_members WHERE user_id=$1 AND account_id=$2)",
            params![user, account],
            |r| r.get(0),
        )
        .map_err(error)?;
    if member {
        return Err("Este usuário já integra a empresa.".into());
    }
    tx.execute("UPDATE core_team_invitations SET status='expired' WHERE account_id=$1 AND status='pending' AND expires_at<=$2",params![account,now()]).map_err(error)?;
    let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM core_team_invitations WHERE account_id=$1 AND recipient_id=$2 AND status='pending')",params![account,user],|r|r.get(0)).map_err(error)?;
    if pending {
        return Err("Já existe um convite pendente para este usuário.".into());
    }
    let count: u32 = tx
        .query_row(
            "SELECT count(*) FROM core_team_invitations WHERE account_id=$1 AND status='pending'",
            params![account],
            |r| r.get(0),
        )
        .map_err(error)?;
    if count >= 100 {
        return Err("Cancele convites pendentes antes de enviar novos.".into());
    }
    let id = crate::identity::infrastructure::secrets::id();
    tx.execute("INSERT INTO core_team_invitations(id,account_id,inviter_id,recipient_id,role,permissions,created_at,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",params![id,account,s.user.id,user,role.key(),permissions.iter().map(|p|p.key()).collect::<Vec<_>>().join(","),now(),now()+7*86400]).map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(account), "team.invited", &id)?;
    tx.commit().map_err(error)?;
    Ok(id)
}
fn list(db: &Connection, id: &str, inbox: bool) -> Result<Vec<Invitation>, String> {
    let sql = if inbox {
        "i.recipient_id=$1"
    } else {
        "i.account_id=$1"
    };
    let sql=format!("SELECT i.id,i.account_id,a.name,s.name,i.recipient_id,u.name,i.role,i.permissions,i.expires_at FROM core_team_invitations i JOIN core_accounts a ON a.id=i.account_id JOIN core_users s ON s.id=i.inviter_id JOIN core_users u ON u.id=i.recipient_id WHERE {sql} AND i.status='pending' AND i.expires_at>$2 ORDER BY i.created_at DESC,i.id LIMIT 100");
    let rows = db
        .prepare(&sql)
        .map_err(error)?
        .query_map(params![id, now()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, i64>(8)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    rows.into_iter()
        .map(
            |(
                id,
                account_id,
                company,
                inviter,
                recipient_id,
                recipient,
                role,
                permissions,
                expires_at,
            )| {
                Ok(Invitation {
                    id,
                    account_id,
                    company,
                    inviter,
                    recipient_id,
                    recipient,
                    role: match role.as_str() {
                        "editor" => MemberRole::Editor,
                        "manager" => MemberRole::Manager,
                        _ => MemberRole::Viewer,
                    },
                    permissions: decode(&permissions)?,
                    expires_at,
                })
            },
        )
        .collect()
}
pub fn received(db: &Database, s: &Session) -> Result<Vec<Invitation>, String> {
    list(&db.connection, &s.user.id, true)
}
pub fn overview(db: &Database, s: &Session) -> Result<TeamOverview, String> {
    let id = owner(db, s)?;
    Ok(TeamOverview {
        members: super::list(&db.connection, id)?,
        invitations: list(&db.connection, id, false)?,
        max_members: crate::subscriptions::get(db, id)?.plan.max_members,
    })
}
pub fn respond(db: &mut Database, s: &Session, id: &str, accept: bool) -> Result<(), String> {
    let tx = db.connection.transaction().map_err(error)?;
    let account: Option<String> = tx
        .query_row(
            "SELECT account_id FROM core_team_invitations WHERE id=$1 AND recipient_id=$2",
            params![id, s.user.id],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let account = account.ok_or("Convite não disponível para este usuário.")?;
    let (kind, active): (String, bool) = tx
        .query_row(
            "SELECT kind,active FROM core_accounts WHERE id=$1 FOR UPDATE",
            params![account],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(error)?;
    let (status,expires,role,permissions,inviter):(String,i64,String,String,String)=tx.query_row("SELECT status,expires_at,role,permissions,inviter_id FROM core_team_invitations WHERE id=$1 AND recipient_id=$2 FOR UPDATE",params![id,s.user.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(error)?;
    if status != "pending" || expires <= now() {
        return Err("Este convite já foi respondido, cancelado ou expirou.".into());
    }
    if accept {
        if !active || kind != "organization" {
            return Err("A empresa não está disponível para receber integrantes.".into());
        }
        let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM core_members m JOIN core_users u ON u.id=m.user_id WHERE m.account_id=$1 AND m.user_id=$2 AND m.role='owner' AND u.active=1 AND u.verified=1)",params![account,inviter],|r|r.get(0)).map_err(error)?;
        if !valid {
            return Err("O responsável pelo convite não tem mais acesso à empresa.".into());
        }
        let recipient_valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM core_users u JOIN core_members m ON m.user_id=u.id AND m.role='owner' JOIN core_accounts a ON a.id=m.account_id WHERE u.id=$1 AND u.active=1 AND u.verified=1 AND u.platform_admin=0 AND a.kind='individual' AND a.active=1)",params![s.user.id],|r|r.get(0)).map_err(error)?;
        if !recipient_valid {
            return Err("Confirme e mantenha ativa sua conta individual antes de aceitar.".into());
        }
        capacity(&tx, &account)?;
        let allowed: Vec<Permission> = decode(&permissions)?;
        if allowed.contains(&Permission::TeamManage) {
            return Err("Permissões do convite inválidas.".into());
        }
        tx.execute(
            "INSERT INTO core_members(user_id,account_id,role) VALUES($1,$2,$3)",
            params![s.user.id, account, role],
        )
        .map_err(|_| "Este usuário já integra a empresa.".to_string())?;
        for p in Permission::ALL {
            tx.execute("INSERT INTO core_permissions(user_id,account_id,permission,allowed) VALUES($1,$2,$3,$4)",params![s.user.id,account,p.key(),allowed.contains(&p)]).map_err(error)?;
        }
    }
    tx.execute(
        "UPDATE core_team_invitations SET status=$1 WHERE id=$2",
        params![if accept { "accepted" } else { "declined" }, id],
    )
    .map_err(error)?;
    crate::audit::record(
        &tx,
        &s.user.id,
        Some(&account),
        if accept {
            "team.accepted"
        } else {
            "team.declined"
        },
        id,
    )?;
    tx.commit().map_err(error)
}
pub fn cancel(db: &mut Database, s: &Session, id: &str) -> Result<(), String> {
    let account = owner(db, s)?;
    let tx = db.connection.transaction().map_err(error)?;
    tx.query_row(
        "SELECT id FROM core_accounts WHERE id=$1 FOR UPDATE",
        params![account],
        |r| r.get::<_, String>(0),
    )
    .map_err(error)?;
    if tx.execute("UPDATE core_team_invitations SET status='cancelled' WHERE id=$1 AND account_id=$2 AND status='pending'",params![id,account]).map_err(error)?!=1 {return Err("Convite pendente não encontrado nesta empresa.".into());}
    crate::audit::record(&tx, &s.user.id, Some(account), "team.cancelled", id)?;
    tx.commit().map_err(error)
}

fn decode(value: &str) -> Result<Vec<Permission>, String> {
    value
        .split(',')
        .filter(|p| !p.is_empty())
        .map(|key| {
            Permission::ALL
                .into_iter()
                .find(|p| p.key() == key)
                .ok_or_else(|| "Permissões do convite inválidas.".to_owned())
        })
        .collect()
}
