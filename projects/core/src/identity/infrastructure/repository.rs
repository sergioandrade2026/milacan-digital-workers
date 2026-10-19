use crate::{identity::domain::User, runtime::database::error};
use rusqlite::{Connection, OptionalExtension, Row};
pub fn row(r: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: r.get(0)?,
        name: r.get(1)?,
        email: r.get(2)?,
        platform_admin: r.get(3)?,
        active: r.get(4)?,
        verified: r.get(5)?,
    })
}
pub fn by_id(db: &Connection, id: &str) -> Result<Option<User>, String> {
    db.query_row(
        "SELECT id,name,email,platform_admin,active,verified FROM core_users WHERE id=?1",
        rusqlite::params![id],
        row,
    )
    .optional()
    .map_err(error)
}
