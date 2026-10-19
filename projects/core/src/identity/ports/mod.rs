pub trait Secrets {
    fn hash(&self, password: &str) -> Result<String, String>;
    fn verify(&self, password: &str, hash: &str) -> bool;
    fn token(&self) -> String;
}
mod repository;
pub use repository::Repository;
