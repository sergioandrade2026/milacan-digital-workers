//! Retired API compatibility. No subscription is read or assigned.
use crate::{identity::domain::Session, plans::domain::Subscription, runtime::database::Database};
pub fn get(_db: &Database, _account: &str) -> Result<Subscription, String> {
    Err("Planos e assinaturas foram descontinuados.".into())
}
pub fn select(_db: &mut Database, _s: &Session, _key: &str) -> Result<(), String> {
    Err("Planos foram descontinuados.".into())
}
pub fn admin_assign(_db: &mut Database, _s: &Session, _id: &str, _key: &str) -> Result<(), String> {
    Err("Use a administração de módulos.".into())
}
