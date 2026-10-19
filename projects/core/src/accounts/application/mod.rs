use crate::accounts::ports::Repository;
use crate::{accounts::domain::Profile, identity::domain::Session};
pub fn get(repository: &impl Repository, s: &Session) -> Result<Profile, String> {
    repository.get(s)
}
pub fn update(
    repository: &mut impl Repository,
    s: &Session,
    profile: Profile,
) -> Result<(), String> {
    repository.update(s, profile)
}
