use crate::plans::ports::Repository;
use crate::{
    identity::domain::Session,
    plans::domain::{Plan, PlanDraft},
};
pub fn list(repository: &impl Repository) -> Result<Vec<Plan>, String> {
    repository.list()
}
pub fn save(repository: &mut impl Repository, s: &Session, draft: PlanDraft) -> Result<(), String> {
    crate::authorization::application::admin(s)?;
    repository.save(s, draft)
}
