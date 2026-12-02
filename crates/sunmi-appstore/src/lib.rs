//! Typed client for the Sunmi App Store OpenAPI.
//!
//! ```no_run
//! # async fn run() -> sunmi_openapi::Result<()> {
//! use sunmi_appstore::{AppStore, models::Pond};
//! use sunmi_openapi::{Client, Credentials};
//!
//! let store = AppStore::new(Client::new(Credentials::new("APP_ID", "APP_KEY"))?);
//! let audit = store.audit_result(&["com.example.app".into()], Pond::Public).await?;
//! # Ok(()) }
//! ```

mod api;
pub mod models;
pub mod paths;

pub use api::{is_system_error, AppPresence, AppStore};
pub use sunmi_openapi::{Client, Credentials, Error, Result, UploadProgress};
