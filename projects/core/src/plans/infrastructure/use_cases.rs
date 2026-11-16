use crate::{
    identity::domain::Session,
    plans::domain::{Plan, PlanDraft},
    runtime::database::Database,
};
pub fn list(_db: &Database) -> Result<Vec<Plan>, String> {
    Ok(Vec::new())
}
pub fn save(_db: &mut Database, _s: &Session, _draft: PlanDraft) -> Result<(), String> {
    Err("Planos foram descontinuados. Use a administração de módulos.".into())
}
impl crate::plans::ports::Repository for Database {
    fn list(&self) -> Result<Vec<Plan>, String> {
        list(self)
    }
    fn save(&mut self, s: &Session, draft: PlanDraft) -> Result<(), String> {
        save(self, s, draft)
    }
}
