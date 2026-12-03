//! Paired classroom file delivery and its durable local inbox.
mod cloud;
pub use cloud::{CloudDrive, DriveFile};
mod inbox;
mod pairing;
mod server;
pub use inbox::{Inbox, Manifest, Receipt, SavedFile};
pub use pairing::{Grant, Pairings};
pub use server::Classroom;

use anyhow::Result;
use qrcodegen::{QrCode, QrCodeEcc};

/// Module coordinates include the standard four-module quiet zone on all sides.
pub fn qr_path(value: &str) -> Result<(i32, String)> {
    use std::fmt::Write;
    let code = QrCode::encode_text(value, QrCodeEcc::Medium)?;
    let mut path = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                write!(path, "M{} {}h1v1h-1z", x + 4, y + 4)?;
            }
        }
    }
    Ok((code.size() + 8, path))
}
