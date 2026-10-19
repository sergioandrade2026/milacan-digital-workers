use crate::identity::domain::{Registration, Session};
pub trait Repository {
    fn register(&mut self, input: Registration) -> Result<Option<(String, String)>, String>;
    fn provision_admin(&mut self, email: &str, password: &str, reset: bool) -> Result<(), String>;
    fn login(&mut self, email: &str, password: &str) -> Result<String, String>;
    fn session(&self, token: &str) -> Result<Session, String>;
    fn logout(&mut self, token: &str) -> Result<(), String>;
    fn switch_account(&mut self, token: &str, account: &str) -> Result<(), String>;
    fn confirm(&mut self, token: &str) -> Result<(), String>;
    fn reset(&mut self, token: &str, password: &str) -> Result<(), String>;
    fn recovery(&mut self, email: &str) -> Result<Option<(String, String)>, String>;
}
