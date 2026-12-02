//! Request and response types of the Sunmi App Store OpenAPI.
//!
//! Field names follow the wire format (snake_case JSON) exactly.

mod app;
mod audit;
mod common;
mod dictionaries;
mod upload;
mod version;

pub use app::*;
pub use audit::*;
pub use common::*;
pub use dictionaries::*;
pub use upload::*;
pub use version::*;

/// Deserialize `null` as `T::default()`.
pub(crate) fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de> + Default,
{
    use serde::Deserialize;
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}
