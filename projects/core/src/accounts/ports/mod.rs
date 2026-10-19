use crate::{accounts::domain::Profile, identity::domain::Session};
pub trait Repository {
    fn get(&self, s: &Session) -> Result<Profile, String>;
    fn update(&mut self, s: &Session, profile: Profile) -> Result<(), String>;
}
