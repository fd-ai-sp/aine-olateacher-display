// Imports
use gtk4::{gio, prelude::*};
use tracing::warn;

pub(crate) const BOARD_EXT: &str = "olabn";
pub(crate) const LEGACY_BOARD_EXT: &str = "rnote";

pub(crate) fn is_board_extension(extension: &str) -> bool {
    extension.eq_ignore_ascii_case(BOARD_EXT) || extension.eq_ignore_ascii_case(LEGACY_BOARD_EXT)
}

/// Convert a board title into a single file name for local or cloud saving.
pub(crate) fn board_file_name(title: &str) -> Option<String> {
    let title = title.trim();
    let stem = title
        .rsplit_once('.')
        .filter(|(_, suffix)| is_board_extension(suffix))
        .map_or(title, |(stem, _)| stem.trim_end());
    if stem.is_empty()
        || stem.ends_with('.')
        || stem
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
    {
        return None;
    }
    Some(format!("{stem}.{BOARD_EXT}"))
}

/// File types supported by Rnote.
#[derive(Debug, PartialEq, PartialOrd)]
pub(crate) enum FileType {
    Folder,
    RnoteFile,
    VectorImageFile,
    BitmapImageFile,
    XoppFile,
    PdfFile,
    PlaintextFile,
    Unsupported,
}

impl FileType {
    pub(crate) fn lookup_file_type(file: &gio::File) -> Self {
        if let Ok(info) = file.query_info(
            "standard::*",
            gio::FileQueryInfoFlags::NONE,
            None::<&gio::Cancellable>,
        ) {
            match info.file_type() {
                gio::FileType::Regular => {
                    if let Some(content_type) = info.content_type() {
                        match content_type.as_str() {
                            "application/rnote" => {
                                return Self::RnoteFile;
                            }
                            "image/svg+xml" => {
                                return Self::VectorImageFile;
                            }
                            "image/png" | "image/jpeg" => {
                                return Self::BitmapImageFile;
                            }
                            "application/x-xopp" => {
                                return Self::XoppFile;
                            }
                            "application/pdf" => {
                                return Self::PdfFile;
                            }
                            "text/plain" => {
                                return Self::PlaintextFile;
                            }
                            _ => {}
                        }
                    }
                }
                gio::FileType::Directory => {
                    return Self::Folder;
                }
                file_type => {
                    warn!("Looking up file type failed, unsupported file type `{file_type:?}`");
                    return Self::Unsupported;
                }
            }
        } else {
            warn!("Looking up file type failed, failed to query FileInfo from file `{file:?}`.");
        }

        // match on file extensions as fallback
        if let Some(path) = file.path() {
            if let Some(extension_str) = path.extension() {
                match &*extension_str.to_string_lossy() {
                    extension if is_board_extension(extension) => {
                        return Self::RnoteFile;
                    }
                    "svg" => {
                        return Self::VectorImageFile;
                    }
                    "jpg" | "jpeg" | "png" => {
                        return Self::BitmapImageFile;
                    }
                    "xopp" => {
                        return Self::XoppFile;
                    }
                    "pdf" => {
                        return Self::PdfFile;
                    }
                    "txt" => {
                        return Self::PlaintextFile;
                    }
                    _ => {}
                }
            }
        } else {
            warn!("Looking up file type failed, no path for file `{file:?}`.");
        };

        Self::Unsupported
    }
}
