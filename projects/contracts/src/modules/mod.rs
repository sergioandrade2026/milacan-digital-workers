use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleManifest {
    pub key: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub available: bool,
}
