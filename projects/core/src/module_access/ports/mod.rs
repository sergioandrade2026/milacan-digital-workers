use crate::{identity::domain::Session, module_access::domain::ModuleAccess};
pub trait Repository {
    fn list(&self, s: &Session) -> Result<Vec<ModuleAccess>, String>;
    fn toggle(&mut self, s: &Session, key: &str, enabled: bool) -> Result<(), String>;
    fn global_toggle(&mut self, s: &Session, key: &str, enabled: bool) -> Result<(), String>;
    fn require(&self, s: &Session, key: &str) -> Result<String, String>;
}
