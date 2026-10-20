use crate::identity::domain::User;
use crate::{
    accounts::domain::{AccountKind, AccountSummary, AccountType},
    administration::domain::AccountOverview,
    authorization::application::admin,
    identity::{domain::Session, infrastructure::repository},
    runtime::database::{error, Database},
};
use numamatsu_storage::params;
pub fn client(
    db: &Database,
    s: &Session,
    id: &str,
) -> Result<(crate::accounts::domain::Profile, User), String> {
    admin(s)?;
    let user: String = db
        .connection
        .query_row(
            "SELECT user_id FROM core_members WHERE account_id=$1 AND role='owner'",
            numamatsu_storage::params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    Ok((
        crate::accounts::infrastructure::profile(&db.connection, id)?,
        repository::by_id(&db.connection, &user)?.ok_or("Cliente não encontrado.")?,
    ))
}
pub fn save_client(
    db: &mut Database,
    s: &Session,
    id: &str,
    mut profile: crate::accounts::domain::Profile,
    name: &str,
    email: &str,
) -> Result<(), String> {
    admin(s)?;
    let name = crate::identity::domain::person_name(name, 120, "Nome completo")?;
    let email = crate::identity::domain::email(email)?;
    let tx = db.connection.transaction().map_err(error)?;
    let (kind,user,old_email,is_admin):(String,String,String,bool)=tx.query_row("SELECT a.kind,u.id,u.email,u.platform_admin FROM core_accounts a JOIN core_members m ON m.account_id=a.id AND m.role='owner' JOIN core_users u ON u.id=m.user_id WHERE a.id=$1", numamatsu_storage::params![id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(error)?;
    if is_admin {
        return Err("Edite identidades administrativas pela gestão de acessos.".into());
    }
    if kind == "individual" {
        profile.name = name.clone();
        profile.responsible = name.clone();
    }
    let p = profile.validate(if kind == "organization" {
        AccountKind::Organization
    } else {
        AccountKind::Individual
    })?;
    let taken: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_users WHERE email=$1 AND id<>$2)",
            params![email, user],
            |r| r.get(0),
        )
        .map_err(error)?;
    if taken {
        return Err("E-mail indisponível.".into());
    }
    crate::accounts::infrastructure::unique_document(&tx, &p.document, id)?;
    tx.execute("UPDATE core_accounts SET name=$1,trade_name=$2,document=$3,phone=$4,responsible=$5,country=$6,postal_code=$7,street=$8,number=$9,complement=$10,district=$11,city=$12,region=$13 WHERE id=$14",params![p.name,p.trade_name,p.document,p.phone,p.responsible,p.country,p.postal_code,p.street,p.number,p.complement,p.district,p.city,p.region,id]).map_err(error)?;
    tx.execute(
        "UPDATE core_users SET name=$1,email=$2 WHERE id=$3",
        params![name, email, user],
    )
    .map_err(error)?;
    if email != old_email {
        tx.execute(
            "DELETE FROM core_sessions WHERE user_id=$1",
            numamatsu_storage::params![&user],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM core_tokens WHERE user_id=$1",
            numamatsu_storage::params![&user],
        )
        .map_err(error)?;
    }
    crate::audit::record(&tx, &s.user.id, Some(id), "client.updated", &user)?;
    tx.commit().map_err(error)
}
pub fn users(
    db: &Database,
    s: &Session,
    search: &str,
    page: u32,
) -> Result<Vec<crate::identity::domain::User>, String> {
    admin(s)?;
    let mut stmt=db.connection.prepare("SELECT id,name,email,platform_admin,active,verified,must_change_password FROM core_users WHERE strpos(lower(name),lower($1))>0 OR strpos(email,lower($1))>0 ORDER BY created_at DESC,id LIMIT 20 OFFSET $2").map_err(error)?;
    let result = stmt
        .query_map(
            params![
                search.chars().take(120).collect::<String>(),
                i64::from(page.min(100000)) * 20
            ],
            repository::row,
        )
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(result)
}
pub fn accounts(db: &Database, s: &Session, page: u32) -> Result<Vec<AccountOverview>, String> {
    admin(s)?;
    let mut stmt=db.connection.prepare("SELECT a.id,a.name,a.kind,a.active,u.email FROM core_accounts a JOIN core_members m ON m.account_id=a.id AND m.role='owner' JOIN core_users u ON u.id=m.user_id ORDER BY a.created_at DESC,a.id LIMIT 20 OFFSET $1").map_err(error)?;
    let rows = stmt
        .query_map(
            numamatsu_storage::params![i64::from(page.min(100000)) * 20],
            |r| {
                let kind: String = r.get(2)?;
                Ok((
                    AccountSummary {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        kind: if kind == "organization" {
                            AccountKind::Organization
                        } else {
                            AccountKind::Individual
                        },
                        active: r.get(3)?,
                    },
                    r.get::<_, String>(4)?,
                ))
            },
        )
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    rows.into_iter()
        .map(|(account, owner_email)| {
            let subscription = Some(crate::subscriptions::get(db, &account.id)?);
            let profile = crate::accounts::infrastructure::profile(&db.connection, &account.id)?;
            Ok(AccountOverview {
                account,
                owner_email,
                subscription,
                profile,
            })
        })
        .collect()
}
pub fn user_state(
    db: &mut Database,
    s: &Session,
    id: &str,
    active: bool,
    verified: bool,
) -> Result<(), String> {
    admin(s)?;
    let tx = db.connection.transaction().map_err(error)?;
    let user = repository::by_id(&tx, id)?.ok_or("Usuário não encontrado.")?;
    if !active || !verified {
        if user.platform_admin {
            let other:i64=tx.query_row("SELECT count(*) FROM core_users WHERE platform_admin=1 AND active=1 AND verified=1 AND id!=$1", numamatsu_storage::params![id],|r|r.get(0)).map_err(error)?;
            if other == 0 {
                return Err("Preserve ao menos um administrador ativo e confirmado.".into());
            }
        }
        let owned:i64=tx.query_row("SELECT count(*) FROM core_members m JOIN core_accounts a ON a.id=m.account_id WHERE user_id=$1 AND role='owner' AND a.active=1", numamatsu_storage::params![id],|r|r.get(0)).map_err(error)?;
        if owned > 0 {
            return Err(
                "Desative as contas deste proprietário antes de suspender o usuário.".into(),
            );
        }
    }
    tx.execute(
        "UPDATE core_users SET active=$1,verified=$2 WHERE id=$3",
        params![active, verified, id],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=$1",
        numamatsu_storage::params![id],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &s.user.id, None, "user.state_changed", id)?;
    tx.commit().map_err(error)
}
pub fn account_state(db: &mut Database, s: &Session, id: &str, active: bool) -> Result<(), String> {
    admin(s)?;
    let tx = db.connection.transaction().map_err(error)?;
    if active {
        let eligible:i64=tx.query_row("SELECT count(*) FROM core_members m JOIN core_users u ON u.id=m.user_id WHERE m.account_id=$1 AND m.role='owner' AND u.active=1 AND u.verified=1", numamatsu_storage::params![id],|r|r.get(0)).map_err(error)?;
        if eligible != 1 {
            return Err("Conta precisa de um proprietário ativo e confirmado.".into());
        }
    }
    if tx
        .execute(
            "UPDATE core_accounts SET active=$1 WHERE id=$2",
            params![active, id],
        )
        .map_err(error)?
        == 0
    {
        return Err("Conta não encontrada.".into());
    }
    tx.execute(
        "DELETE FROM core_sessions WHERE account_id=$1",
        numamatsu_storage::params![id],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &s.user.id, Some(id), "account.state_changed", id)?;
    tx.commit().map_err(error)
}
pub fn types(db: &Database) -> Result<Vec<AccountType>, String> {
    let mut stmt = db
        .connection
        .prepare("SELECT kind,label,enabled FROM core_account_types ORDER BY kind")
        .map_err(error)?;
    let result = stmt
        .query_map(numamatsu_storage::params![], |r| {
            let kind: String = r.get(0)?;
            Ok(AccountType {
                kind: if kind == "organization" {
                    AccountKind::Organization
                } else {
                    AccountKind::Individual
                },
                label: r.get(1)?,
                enabled: r.get(2)?,
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    Ok(result)
}
pub fn save_type(
    db: &mut Database,
    s: &Session,
    kind: AccountKind,
    label: &str,
    enabled: bool,
) -> Result<(), String> {
    admin(s)?;
    let label = crate::identity::domain::text(label, 60, "Nome do tipo")?;
    let tx = db.connection.transaction().map_err(error)?;
    if !enabled {
        let other: i64 = tx
            .query_row(
                "SELECT count(*) FROM core_account_types WHERE enabled=1 AND kind!=$1",
                numamatsu_storage::params![kind.key()],
                |r| r.get(0),
            )
            .map_err(error)?;
        if other == 0 {
            return Err("Mantenha ao menos um tipo de conta disponível.".into());
        }
    }
    tx.execute(
        "UPDATE core_account_types SET label=$1,enabled=$2 WHERE kind=$3",
        params![label, enabled, kind.key()],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &s.user.id, None, "account_type.updated", kind.key())?;
    tx.commit().map_err(error)
}

impl crate::administration::ports::Repository for crate::runtime::database::Database {
    fn users(&self, s: &Session, search: &str, page: u32) -> Result<Vec<User>, String> {
        users(self, s, search, page)
    }
    fn accounts(&self, s: &Session, page: u32) -> Result<Vec<AccountOverview>, String> {
        accounts(self, s, page)
    }
    fn user_state(
        &mut self,
        s: &Session,
        id: &str,
        active: bool,
        verified: bool,
    ) -> Result<(), String> {
        user_state(self, s, id, active, verified)
    }
    fn account_state(&mut self, s: &Session, id: &str, active: bool) -> Result<(), String> {
        account_state(self, s, id, active)
    }
    fn types(&self) -> Result<Vec<AccountType>, String> {
        types(self)
    }
    fn save_type(
        &mut self,
        s: &Session,
        kind: AccountKind,
        label: &str,
        enabled: bool,
    ) -> Result<(), String> {
        save_type(self, s, kind, label, enabled)
    }
}

pub fn save_account_settings(
    db: &mut Database,
    s: &Session,
    id: &str,
    plan: &str,
    active: bool,
) -> Result<(), String> {
    admin(s)?;
    let tx = db.connection.transaction().map_err(error)?;
    let previous: bool = tx
        .query_row(
            "SELECT active FROM core_accounts WHERE id=$1 FOR UPDATE",
            params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    let current: String = tx
        .query_row(
            "SELECT plan_key FROM core_subscriptions WHERE account_id=$1",
            params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if current != plan {
        crate::subscriptions::assign_in(&tx, s, id, plan, false)?;
    }
    if previous != active {
        if active {
            let eligible:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM core_members m JOIN core_users u ON u.id=m.user_id WHERE m.account_id=$1 AND m.role='owner' AND u.active=1 AND u.verified=1)",params![id],|r|r.get(0)).map_err(error)?;
            if !eligible {
                return Err("Conta precisa de um proprietário ativo e confirmado.".into());
            }
        }
        tx.execute(
            "UPDATE core_accounts SET active=$1 WHERE id=$2",
            params![active, id],
        )
        .map_err(error)?;
        tx.execute("DELETE FROM core_sessions WHERE account_id=$1", params![id])
            .map_err(error)?;
        crate::audit::record(&tx, &s.user.id, Some(id), "account.state_changed", id)?;
    }
    tx.commit().map_err(error)
}
