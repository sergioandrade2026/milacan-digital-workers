use numamatsu_contracts::modules::ModuleManifest;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleAccess {
    pub manifest: ModuleManifest,
    pub globally_enabled: bool,
    pub entitled: bool,
    pub enabled: bool,
}
impl ModuleAccess {
    pub fn usable(&self) -> bool {
        self.manifest.available && self.globally_enabled && self.entitled && self.enabled
    }
}
