//! Widget domain rules and the storage contract they need.
//!
//! This crate has no web framework, database driver, or async runtime. Callers
//! pass identity, time, and storage as arguments, so every rule here can be
//! tested without I/O.

mod ambient;
mod error;
mod idempotency;
mod identity;
mod memory;
mod page;
mod service;
mod store;
mod widget;

pub use ambient::Ambient;
pub use error::{FieldViolation, ValidationError, ViolationCode, WidgetError};
pub use idempotency::{Fingerprint, IdempotencyKey, InvalidIdempotencyKey, Scope};
pub use identity::{Principal, Role, TenantId};
pub use memory::MemoryStore;
pub use page::{Cursor, Page, PageSize};
pub use service::WidgetService;
pub use store::{CreateOutcome, NewWidget, Reply, StoreError, WidgetStore};
pub use widget::{CreateWidget, Widget, WidgetId, WidgetName};
