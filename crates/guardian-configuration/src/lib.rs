//! Public configuration stores shared by desktop and future CLI adapters.

mod file_operation_log;
mod plan_store;
mod repository_store;
mod storage;

pub use file_operation_log::FileOperationLog;
pub use plan_store::{CapturePlanStore, StoredCapturePlan};
pub use repository_store::{RepositoryRegistration, RepositoryStore};
pub use storage::ConfigurationStoreError;
