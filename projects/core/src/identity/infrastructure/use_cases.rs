use crate::runtime::clock::now;
use crate::{
    accounts::domain::{AccountKind, AccountSummary},
    identity::{
        domain::{self, Registration, Session},
        infrastructure::{
            repository,
            secrets::{self, ArgonSecrets},
        },
        ports::Secrets,
    },
    memberships::domain::MemberRole,
    runtime::database::{error, Database},
};
use numamatsu_storage::{params, OptionalExtension};
fn throttle(db: &mut Database, key: &str, limit: i64) -> Result<(), String> {
    let tx = db.connection.transaction().map_err(error)?;
    tx.execute("INSERT INTO core_attempts(key,count,window_start) VALUES($1,1,$2) ON CONFLICT(key) DO UPDATE SET count=CASE WHEN core_attempts.window_start<$2-900 THEN 1 ELSE core_attempts.count+1 END,window_start=CASE WHEN core_attempts.window_start<$2-900 THEN $2 ELSE core_attempts.window_start END",params![key,now()]).map_err(error)?;
    let count: i64 = tx
        .query_row(
            "SELECT count FROM core_attempts WHERE key=$1",
            numamatsu_storage::params![key],
            |r| r.get(0),
        )
        .map_err(error)?;
    tx.commit().map_err(error)?;
    if count > limit {
        Err("Muitas tentativas. Aguarde 15 minutos.".into())
    } else {
        Ok(())
    }
}
pub fn register(
    db: &mut Database,
    input: Registration,
) -> Result<Option<(String, String)>, String> {
    let input = input.validate()?;
    throttle(db, "signup:global", 30)?;
    throttle(db, &format!("signup:{}", input.email), 3)?;
    let hash = ArgonSecrets.hash(&input.password)?;
    let tx = db.connection.transaction().map_err(error)?;
    let allowed: bool = tx
        .query_row(
            "SELECT enabled FROM core_account_types WHERE kind=$1",
            numamatsu_storage::params![input.kind.key()],
            |r| r.get(0),
        )
        .map_err(error)?;
    if !allowed {
        return Err("Esse tipo de conta não está disponível.".into());
    }
    if tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_users WHERE email=$1)",
            numamatsu_storage::params![&input.email],
            |r| r.get::<_, bool>(0),
        )
        .map_err(error)?
    {
        return Err(
            "Não foi possível cadastrar com os dados informados. Entre ou recupere seu acesso."
                .into(),
        );
    }
    crate::accounts::infrastructure::unique_document(&tx, &input.profile.document, "")?;
    let user = secrets::id();
    let account = secrets::id();
    let token = ArgonSecrets.token();
    tx.execute(
        "INSERT INTO core_users(id,name,email,password_hash) VALUES($1,$2,$3,$4)",
        params![user, input.name, input.email, hash],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_accounts(id,name,kind,trade_name,document,phone,responsible,country,postal_code,street,number,complement,district,city,region) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)",
        params![account, input.account_name, input.kind.key(), input.profile.trade_name, input.profile.document, input.profile.phone, input.profile.responsible, input.profile.country, input.profile.postal_code, input.profile.street, input.profile.number, input.profile.complement, input.profile.district, input.profile.city, input.profile.region],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_members VALUES($1,$2,'owner')",
        params![user, account],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_usage(account_id) VALUES($1)",
        numamatsu_storage::params![&account],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_tokens VALUES($1,$2,'verify',$3)",
        params![secrets::digest(&token), user, now() + 86400],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &user, Some(&account), "account.created", &account)?;
    tx.commit().map_err(error)?;
    Ok(Some((input.email, token)))
}
pub fn provision_admin(
    db: &mut Database,
    email: &str,
    password: &str,
    reset: bool,
) -> Result<(), String> {
    let email = domain::email(email)?;
    domain::password(password)?;
    persist_admin(db, &email, password, reset)
}

/// Bootstrap only an installation with no administrator. Never resets an existing user.
pub fn bootstrap_initial_admin(db: &mut Database) -> Result<(), String> {
    let tx = db.connection.transaction().map_err(error)?;
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_users WHERE platform_admin=1)",
            numamatsu_storage::params![],
            |r| r.get(0),
        )
        .map_err(error)?;
    if exists {
        return tx.commit().map_err(error);
    }
    let origin =
        std::env::var("NUMAMATSU_ORIGIN").unwrap_or_else(|_| "http://localhost:8080".into());
    let local = ["http://localhost:", "http://127.0.0.1:"]
        .iter()
        .any(|prefix| {
            origin
                .strip_prefix(prefix)
                .is_some_and(|port| port.parse::<u16>().is_ok())
        });
    if !local {
        return Err("Instalação pública sem administrador. Provisione uma senha forte pelo comando admin antes de iniciar o site.".into());
    }
    let id = secrets::id();
    let hash = ArgonSecrets.hash("admin")?;
    let inserted = tx.execute(
        "INSERT INTO core_users(id,name,email,password_hash,platform_admin,verified,must_change_password) VALUES($1,'Administrador','admin@numamatsu.local',$2,1,1,1) ON CONFLICT(email) DO NOTHING",
        params![id, hash],
    ).map_err(error)?;
    if inserted != 1 {
        return Err(
            "O usuário inicial está ocupado. Provisione o administrador pelo comando admin.".into(),
        );
    }
    crate::audit::record(&tx, &id, None, "administrator.bootstrapped", &id)?;
    tx.commit().map_err(error)
}

/// Explicit development provisioning; never runs automatically on startup.
pub fn provision_local_admin(db: &mut Database) -> Result<(), String> {
    let origin = std::env::var("NUMAMATSU_ORIGIN").unwrap_or_default();
    let local = ["http://localhost:", "http://127.0.0.1:"]
        .iter()
        .any(|prefix| {
            origin
                .strip_prefix(prefix)
                .is_some_and(|port| port.parse::<u16>().is_ok())
        });
    if !cfg!(debug_assertions) || !local {
        return Err(
            "O administrador demonstrativo exige uma compilação de desenvolvimento e origem local."
                .into(),
        );
    }
    persist_admin(db, "admin@numamatsu.local", "admin", true)
}

fn persist_admin(
    db: &mut Database,
    email: &str,
    password: &str,
    reset: bool,
) -> Result<(), String> {
    let hash = ArgonSecrets.hash(password)?;
    let tx = db.connection.transaction().map_err(error)?;
    let existing: Option<(String, bool)> = tx
        .query_row(
            "SELECT id,platform_admin FROM core_users WHERE email=$1",
            numamatsu_storage::params![&email],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let id = if let Some((id, admin)) = existing {
        if !admin || !reset {
            return Err(
                "Usuário já existe. Use --reset apenas para um administrador existente.".into(),
            );
        }
        tx.execute(
            "UPDATE core_users SET password_hash=$1,active=1,verified=1,must_change_password=0 WHERE id=$2",
            params![hash, id],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM core_sessions WHERE user_id=$1",
            numamatsu_storage::params![&id],
        )
        .map_err(error)?;
        tx.execute(
            "DELETE FROM core_tokens WHERE user_id=$1",
            numamatsu_storage::params![&id],
        )
        .map_err(error)?;
        id
    } else {
        let id = secrets::id();
        tx.execute("INSERT INTO core_users(id,name,email,password_hash,platform_admin,verified) VALUES($1,'Administrador',$2,$3,1,1)",params![id,email,hash]).map_err(error)?;
        id
    };
    crate::audit::record(&tx, &id, None, "administrator.provisioned", &id)?;
    tx.commit().map_err(error)
}
pub fn login(db: &mut Database, email: &str, password: &str) -> Result<String, String> {
    let admin_alias = email.trim().eq_ignore_ascii_case("admin");
    let username = email.trim();
    let generated_username =
        username.len() == 32 && username.bytes().all(|c| c.is_ascii_hexdigit());
    let editor_email: Option<String> = if !admin_alias
        && !generated_username
        && !username.contains('@')
    {
        db.connection.query_row("SELECT u.email FROM core_users u JOIN core_template_editors e ON e.user_id=u.id WHERE e.username=$1", params![username.to_ascii_lowercase()], |r| r.get(0)).optional().map_err(error)?
    } else {
        None
    };
    let email = if let Some(email) = editor_email {
        email
    } else if generated_username {
        username.to_ascii_lowercase()
    } else {
        domain::email(if admin_alias {
            "admin@numamatsu.local"
        } else {
            email
        })
        .map_err(|_| "E-mail ou senha inválidos ou conta ainda não confirmada.".to_string())?
    };
    if password.len() > 1024 {
        return Err("E-mail ou senha inválidos ou conta ainda não confirmada.".into());
    }
    let record: Option<(String, String, bool, bool)> = db
        .connection
        .query_row(
            "SELECT id,password_hash,active,verified FROM core_users WHERE (($3=0 AND email=$1) OR ($3=1 AND id=$1)) AND ($2=0 OR platform_admin=1)",
            params![email, admin_alias, generated_username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(error)?;
    let hash = record
        .as_ref()
        .map(|r| r.1.as_str())
        .unwrap_or_else(|| secrets::dummy_hash());
    let valid = ArgonSecrets.verify(password, hash);
    let Some((id, verified_hash, active, verified)) = record else {
        return Err("E-mail ou senha inválidos ou conta ainda não confirmada.".into());
    };
    if !valid || !active || !verified {
        return Err("E-mail ou senha inválidos ou conta ainda não confirmada.".into());
    }
    create_session(db, &id, &verified_hash, &email, admin_alias)
}
fn create_session(
    db: &mut Database,
    id: &str,
    verified_hash: &str,
    email: &str,
    admin_alias: bool,
) -> Result<String, String> {
    let token = ArgonSecrets.token();
    let tx = db.connection.transaction().map_err(error)?;
    let valid: Option<String> = tx.query_row("SELECT id FROM core_users WHERE id=$1 AND password_hash=$2 AND active=1 AND verified=1 AND ($3=0 OR platform_admin=1) FOR UPDATE",params![id,verified_hash,admin_alias],|r|r.get(0)).optional().map_err(error)?;
    if valid.is_none() {
        return Err("E-mail ou senha inválidos ou conta ainda não confirmada.".into());
    }
    let account:Option<String>=tx.query_row("SELECT m.account_id FROM core_members m JOIN core_accounts a ON a.id=m.account_id WHERE m.user_id=$1 AND a.active=1 ORDER BY a.created_at,m.account_id LIMIT 1",params![id],|r|r.get(0)).optional().map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE expires_at<=$1",
        numamatsu_storage::params![now()],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_sessions VALUES($1,$2,$3,$4)",
        params![secrets::digest(&token), id, account, now() + 28800],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_attempts WHERE key=$1",
        numamatsu_storage::params![format!("login:{email}")],
    )
    .map_err(error)?;
    crate::audit::record(&tx, id, None, "session.created", id)?;
    tx.commit().map_err(error)?;
    Ok(token)
}
pub fn session(db: &Database, token: &str) -> Result<Session, String> {
    if token.len() != 64 {
        return Err("Entre para continuar.".into());
    }
    let entry: Option<(String, Option<String>)> = db
        .connection
        .query_row(
            "SELECT user_id,account_id FROM core_sessions WHERE token_hash=$1 AND expires_at>$2",
            params![secrets::digest(token), now()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(error)?;
    let (id, account_id) = entry.ok_or("Entre para continuar.")?;
    let user = repository::by_id(&db.connection, &id)?.ok_or("Entre para continuar.")?;
    if !user.active || !user.verified {
        return Err("Entre para continuar.".into());
    }
    let mut query=db.connection.prepare("SELECT a.id,a.name,a.kind,a.active FROM core_accounts a JOIN core_members m ON m.account_id=a.id WHERE m.user_id=$1 AND a.active=1 ORDER BY a.name").map_err(error)?;
    let accounts = query
        .query_map(numamatsu_storage::params![&id], |r| {
            let kind: String = r.get(2)?;
            Ok(AccountSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: if kind == "organization" {
                    AccountKind::Organization
                } else {
                    AccountKind::Individual
                },
                active: r.get(3)?,
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    let mut role = None;
    let mut permissions = Vec::new();
    if let Some(account) = &account_id {
        if !accounts.iter().any(|a| &a.id == account) {
            return Err("Esta conta não está disponível.".into());
        }
        let key: String = db
            .connection
            .query_row(
                "SELECT role FROM core_members WHERE user_id=$1 AND account_id=$2",
                params![id, account],
                |r| r.get(0),
            )
            .map_err(error)?;
        let resolved = match key.as_str() {
            "owner" => MemberRole::Owner,
            "manager" => MemberRole::Manager,
            "editor" => MemberRole::Editor,
            _ => MemberRole::Viewer,
        };
        let mut statement = db.connection.prepare("SELECT permission,allowed FROM core_permissions WHERE user_id=$1 AND account_id=$2").map_err(error)?;
        let overrides = statement
            .query_map(params![id, account], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
            })
            .map_err(error)?
            .collect::<Result<std::collections::HashMap<_, _>, _>>()
            .map_err(error)?;
        for permission in numamatsu_contracts::access::Permission::ALL {
            let override_ = overrides.get(permission.key()).copied();
            if override_.unwrap_or_else(|| resolved.permits(permission)) {
                permissions.push(permission);
            }
        }
        role = Some(resolved);
    }
    let template_editor: bool = db
        .connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_template_editors WHERE user_id=$1)",
            params![id],
            |r| r.get(0),
        )
        .map_err(error)?;
    Ok(Session {
        template_editor,
        user,
        accounts,
        account_id,
        role,
        permissions,
    })
}
pub fn logout(db: &mut Database, token: &str) -> Result<(), String> {
    db.connection
        .execute(
            "DELETE FROM core_sessions WHERE token_hash=$1",
            numamatsu_storage::params![secrets::digest(token)],
        )
        .map_err(error)?;
    Ok(())
}
pub fn switch_account(db: &mut Database, token: &str, account: &str) -> Result<(), String> {
    let s = session(db, token)?;
    if !s.accounts.iter().any(|a| a.id == account) {
        return Err("Conta não disponível.".into());
    }
    db.connection
        .execute(
            "UPDATE core_sessions SET account_id=$1 WHERE token_hash=$2",
            params![account, secrets::digest(token)],
        )
        .map_err(error)?;
    Ok(())
}
pub fn confirm(db: &mut Database, token: &str) -> Result<(), String> {
    consume(db, token, "verify", None)
}
pub fn complete_registration(
    db: &mut Database,
    email: &str,
    password: &str,
    token: &str,
) -> Result<(), String> {
    let hash: String = db
        .connection
        .query_row(
            "SELECT password_hash FROM core_users WHERE email=$1",
            numamatsu_storage::params![email],
            |r| r.get(0),
        )
        .map_err(error)?;
    if !ArgonSecrets.verify(password, &hash) {
        return Err("Não foi possível concluir o cadastro. Entre ou recupere o acesso.".into());
    }
    confirm(db, token)
}

pub fn update_identity(
    db: &mut Database,
    session: &Session,
    name: &str,
    email: &str,
    current_password: &str,
    new_password: &str,
    current_token: &str,
) -> Result<String, String> {
    let authenticated = self::session(db, current_token)?;
    if authenticated.user.id != session.user.id {
        return Err("Entre para continuar.".into());
    }
    if authenticated.user.must_change_password {
        domain::password(new_password)?;
    }
    let name = domain::person_name(name, 120, "Nome completo")?;
    let email = domain::email(email)?;
    throttle(db, &format!("credentials:{}", session.user.id), 5)?;
    let original_hash: String = db
        .connection
        .query_row(
            "SELECT password_hash FROM core_users WHERE id=$1",
            numamatsu_storage::params![&session.user.id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if current_password.len() > 1024 || !ArgonSecrets.verify(current_password, &original_hash) {
        return Err("Senha atual inválida.".into());
    }
    let hash = if new_password.is_empty() {
        original_hash.clone()
    } else {
        domain::password(new_password)?;
        ArgonSecrets.hash(new_password)?
    };
    let tx = db.connection.transaction().map_err(error)?;
    let taken: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM core_users WHERE email=$1 AND id<>$2)",
            params![email, session.user.id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if taken {
        return Err("E-mail indisponível.".into());
    }
    let changed = tx.execute(
        "UPDATE core_users SET name=$1,email=$2,password_hash=$3,must_change_password=0 WHERE id=$4 AND password_hash=$5 AND active=1 AND verified=1",
        params![name, email, hash, session.user.id, original_hash],
    )
    .map_err(error)?;
    if changed != 1 {
        return Err("Seu acesso foi alterado. Atualize a página e tente novamente.".into());
    }
    let token = ArgonSecrets.token();
    let (account, expires): (Option<String>, i64) = tx.query_row(
        "SELECT account_id,expires_at FROM core_sessions WHERE token_hash=$1 AND user_id=$2 AND expires_at>$3",
        params![secrets::digest(current_token), session.user.id, now()],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=$1",
        numamatsu_storage::params![&session.user.id],
    )
    .map_err(error)?;
    tx.execute(
        "INSERT INTO core_sessions VALUES($1,$2,$3,$4)",
        params![secrets::digest(&token), session.user.id, account, expires],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_tokens WHERE user_id=$1",
        numamatsu_storage::params![&session.user.id],
    )
    .map_err(error)?;
    crate::audit::record(
        &tx,
        &session.user.id,
        None,
        "identity.updated",
        &session.user.id,
    )?;
    tx.commit().map_err(error)?;
    Ok(token)
}
/// A stolen session alone must not change the receiving bank account.
pub fn reauthenticate(db: &mut Database, token: &str, password: &str) -> Result<Session, String> {
    let s = session(db, token)?;
    throttle(db, &format!("step-up:{}", s.user.id), 5)?;
    let hash: String = db
        .connection
        .query_row(
            "SELECT password_hash FROM core_users WHERE id=$1 AND active=1 AND verified=1",
            params![s.user.id],
            |r| r.get(0),
        )
        .map_err(error)?;
    if password.len() > 1024 || !ArgonSecrets.verify(password, &hash) {
        return Err("Confirme sua senha atual para alterar a configuração bancária.".into());
    }
    let fresh = session(db, token)?;
    if fresh.user.id != s.user.id {
        return Err("Entre novamente para continuar.".into());
    }
    Ok(fresh)
}
pub fn reset(db: &mut Database, token: &str, password: &str) -> Result<(), String> {
    domain::password(password)?;
    let hash = ArgonSecrets.hash(password)?;
    consume(db, token, "reset", Some(hash))
}
fn consume(
    db: &mut Database,
    token: &str,
    purpose: &str,
    hash: Option<String>,
) -> Result<(), String> {
    if token.len() != 64 {
        return Err("Link inválido ou expirado.".into());
    }
    let tx = db.connection.transaction().map_err(error)?;
    let id: Option<String> = tx
        .query_row(
            "DELETE FROM core_tokens WHERE token_hash=$1 AND purpose=$2 AND expires_at>$3 RETURNING user_id",
            params![secrets::digest(token), purpose, now()],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let id = id.ok_or("Link inválido ou expirado.")?;
    if let Some(hash) = hash {
        tx.execute(
            "UPDATE core_users SET password_hash=$1,must_change_password=0 WHERE id=$2",
            params![hash, id],
        )
        .map_err(error)?;
    } else {
        tx.execute(
            "UPDATE core_users SET verified=1 WHERE id=$1",
            numamatsu_storage::params![&id],
        )
        .map_err(error)?;
    }
    tx.execute(
        "DELETE FROM core_tokens WHERE token_hash=$1",
        numamatsu_storage::params![secrets::digest(token)],
    )
    .map_err(error)?;
    tx.execute(
        "DELETE FROM core_sessions WHERE user_id=$1",
        numamatsu_storage::params![&id],
    )
    .map_err(error)?;
    crate::audit::record(
        &tx,
        &id,
        None,
        if purpose == "verify" {
            "identity.verified"
        } else {
            "identity.password_reset"
        },
        &id,
    )?;
    tx.commit().map_err(error)
}
pub fn recovery(db: &mut Database, email: &str) -> Result<Option<(String, String)>, String> {
    let email = domain::email(email)?;
    throttle(db, "recovery:global", 30)?;
    throttle(db, &format!("recovery:{email}"), 3)?;
    let id: Option<String> = db
        .connection
        .query_row(
            "SELECT id FROM core_users WHERE email=$1 AND active=1 AND verified=1",
            numamatsu_storage::params![&email],
            |r| r.get(0),
        )
        .optional()
        .map_err(error)?;
    let Some(id) = id else {
        return Ok(None);
    };
    let token = ArgonSecrets.token();
    db.connection.execute("INSERT INTO core_tokens VALUES($1,$2,'reset',$3) ON CONFLICT(user_id,purpose) DO UPDATE SET token_hash=excluded.token_hash,expires_at=excluded.expires_at",params![secrets::digest(&token),id,now()+3600]).map_err(error)?;
    Ok(Some((email, token)))
}

impl crate::identity::ports::Repository for crate::runtime::database::Database {
    fn register(&mut self, input: Registration) -> Result<Option<(String, String)>, String> {
        register(self, input)
    }
    fn provision_admin(&mut self, email: &str, password: &str, reset: bool) -> Result<(), String> {
        provision_admin(self, email, password, reset)
    }
    fn login(&mut self, email: &str, password: &str) -> Result<String, String> {
        login(self, email, password)
    }
    fn session(&self, token: &str) -> Result<Session, String> {
        session(self, token)
    }
    fn logout(&mut self, token: &str) -> Result<(), String> {
        logout(self, token)
    }
    fn switch_account(&mut self, token: &str, account: &str) -> Result<(), String> {
        switch_account(self, token, account)
    }
    fn confirm(&mut self, token: &str) -> Result<(), String> {
        confirm(self, token)
    }
    fn reset(&mut self, token: &str, password: &str) -> Result<(), String> {
        reset(self, token, password)
    }
    fn recovery(&mut self, email: &str) -> Result<Option<(String, String)>, String> {
        recovery(self, email)
    }
}

/// Operator-only, create-only restricted identity. Password supplied outside source control.
pub fn provision_template_editor(
    db: &mut Database,
    username: &str,
    password: &str,
) -> Result<(), String> {
    if !(3..=32).contains(&username.len())
        || !username.starts_with(|c: char| c.is_ascii_lowercase())
        || !username
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        || password.is_empty()
        || password.len() > 128
    {
        return Err("Usuário ou senha inválidos.".into());
    }
    let email = format!("{username}@templates.milacan.local");
    let id = ArgonSecrets.token()[..32].to_owned();
    let hash = ArgonSecrets.hash(password)?;
    let tx = db.connection.transaction().map_err(error)?;
    tx.execute("INSERT INTO core_users(id,name,email,password_hash,platform_admin,verified) VALUES($1,'Equipe de templates',$2,$3,0,1)", params![id,email,hash]).map_err(error)?;
    tx.execute(
        "INSERT INTO core_template_editors(user_id,username) VALUES($1,$2)",
        params![id, username],
    )
    .map_err(error)?;
    crate::audit::record(&tx, &id, None, "template_editor.provisioned", &id)?;
    tx.commit().map_err(error)
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    #[test]
    fn password_verified_before_a_reset_cannot_create_a_session_after_it() {
        let mut db = Database::memory();
        provision_admin(&mut db, "audit@example.test", "OldPassword123!", false).unwrap();
        let (id, hash): (String, String) = db
            .connection
            .query_row(
                "SELECT id,password_hash FROM core_users WHERE email=$1",
                params!["audit@example.test"],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        provision_admin(&mut db, "audit@example.test", "NewPassword123!", true).unwrap();
        assert!(create_session(&mut db, &id, &hash, "audit@example.test", false).is_err());
        assert!(login(&mut db, "audit@example.test", "NewPassword123!").is_ok());
    }
}
