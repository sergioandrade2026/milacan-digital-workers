#[cfg(feature = "server")]
pub mod compiler;
pub mod domain;
#[cfg(feature = "server")]
pub mod infrastructure;

#[cfg(all(test, feature = "server"))]
mod tests;

#[cfg(feature = "server")]
pub(crate) mod defaults;
