use crate::{identity::domain::User, runtime::database::error};
use numamatsu_storage::{Connection, OptionalExtension, Row};
pub fn row(r: &Row) -> numamatsu_storage::Result<User> {
    Ok(User {
        id: r.get(0)?,
        name: r.get(1)?,
        email: r.get(2)?,
        platform_admin: r.get(3)?,
        active: r.get(4)?,
        verified: r.get(5)?,
        must_change_password: r.get(6)?,
    })
}
pub fn by_id(db: &Connection, id: &str) -> Result<Option<User>, String> {
    db.query_row(
        "SELECT id,name,email,platform_admin,active,verified,must_change_password FROM core_users WHERE id=$1",
        numamatsu_storage::params![id],
        row,
    )
    .optional()
    .map_err(error)
}
