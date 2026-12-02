//! Paired classroom file delivery and its durable local inbox.
mod inbox;
mod pairing;
mod server;
pub use inbox::{Inbox, Manifest, Receipt, SavedFile};
pub use pairing::{Grant, Pairings};
pub use server::Classroom;
