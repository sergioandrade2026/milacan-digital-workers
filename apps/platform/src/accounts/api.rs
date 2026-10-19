use dioxus::prelude::*;
use numamatsu_core::accounts::domain::Profile;
#[server]
pub async fn profile() -> Result<Profile, ServerFnError> {
    let (db, s) = crate::transport::security::read()?;
    numamatsu_core::accounts::application::get(&db, &s).map_err(ServerFnError::new)
}
#[server]
pub async fn save_profile(profile: Profile, csrf: String) -> Result<(), ServerFnError> {
    let (mut db, s) = crate::transport::security::write(&csrf)?;
    numamatsu_core::accounts::application::update(&mut db, &s, profile).map_err(ServerFnError::new)
}
