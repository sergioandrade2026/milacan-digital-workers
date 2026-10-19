use crate::{
    identity::domain::Session,
    plans::domain::{Plan, PlanDraft},
};
pub trait Repository {
    fn list(&self) -> Result<Vec<Plan>, String>;
    fn save(&mut self, s: &Session, draft: PlanDraft) -> Result<(), String>;
}
