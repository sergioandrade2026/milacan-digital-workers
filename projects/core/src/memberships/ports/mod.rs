use crate::{
    identity::domain::Session,
    memberships::domain::{Member, MemberRole},
};
use numamatsu_contracts::access::Permission;
pub trait Repository {
    fn list(&self, s: &Session) -> Result<Vec<Member>, String>;
    fn add(&mut self, s: &Session, address: &str, role: MemberRole) -> Result<(), String>;
    fn update(
        &mut self,
        s: &Session,
        user: &str,
        role: MemberRole,
        permissions: Vec<Permission>,
    ) -> Result<(), String>;
    fn remove(&mut self, s: &Session, user: &str) -> Result<(), String>;
}
