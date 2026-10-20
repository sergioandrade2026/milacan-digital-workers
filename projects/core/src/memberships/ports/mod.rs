use crate::{
    identity::domain::Session,
    memberships::domain::{Member, MemberRole},
};
use numamatsu_contracts::access::Permission;
pub trait Repository {
    fn invite(
        &mut self,
        s: &Session,
        user: &str,
        role: MemberRole,
        permissions: Vec<Permission>,
    ) -> Result<String, String>;
    fn received(&self, s: &Session) -> Result<Vec<crate::memberships::domain::Invitation>, String>;
    fn overview(&self, s: &Session) -> Result<crate::memberships::domain::TeamOverview, String>;
    fn respond(&mut self, s: &Session, id: &str, accept: bool) -> Result<(), String>;
    fn cancel(&mut self, s: &Session, id: &str) -> Result<(), String>;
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
