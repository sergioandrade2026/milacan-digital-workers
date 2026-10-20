use crate::{
    memberships::domain::{Member, MemberRole},
    runtime::database::error,
};
use numamatsu_storage::{Connection, OptionalExtension};
pub fn list(db: &Connection, account: &str) -> Result<Vec<Member>, String> {
    let mut stmt=db.prepare("SELECT u.id,u.name,u.email,m.role FROM core_members m JOIN core_users u ON u.id=m.user_id WHERE m.account_id=$1 ORDER BY u.name").map_err(error)?;
    let mut members = stmt
        .query_map(numamatsu_storage::params![account], |r| {
            let role: String = r.get(3)?;
            Ok(Member {
                user_id: r.get(0)?,
                name: r.get(1)?,
                email: r.get(2)?,
                role: match role.as_str() {
                    "owner" => MemberRole::Owner,
                    "manager" => MemberRole::Manager,
                    "editor" => MemberRole::Editor,
                    _ => MemberRole::Viewer,
                },
                permissions: Vec::new(),
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    for m in &mut members {
        for p in numamatsu_contracts::access::Permission::ALL {
            let allowed=db.query_row("SELECT allowed FROM core_permissions WHERE user_id=$1 AND account_id=$2 AND permission=$3",numamatsu_storage::params![m.user_id,account,p.key()],|r|r.get::<_,bool>(0)).optional().map_err(error)?;
            if allowed.unwrap_or_else(|| m.role.permits(p)) {
                m.permissions.push(p);
            }
        }
    }
    Ok(members)
}
pub mod use_cases;

pub mod invitations;
