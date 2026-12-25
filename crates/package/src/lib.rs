//! Archives of packages, and the hashes that identify them. See `docs/registry.md` for the
//! specification.
//!
//! This crate checks which files are in a package and that their text is well formed. Whether the
//! package is valid is checked by the `charasprite` crate.

mod archive;
mod files;
mod hash;

pub use archive::{ARCHIVE_BYTES, EXTENSION, UNPACKED_BYTES};
pub use files::PackageFiles;
pub use hash::{Checksum, ContentHash};

/// Why a package cannot be archived, or an archive cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("`{0}` is missing")]
    Missing(&'static str),
    #[error("{0}: not a file that a package can contain")]
    Unexpected(String),
    #[error("{path}: {message}")]
    File { path: String, message: String },
    #[error("format {0} is not supported")]
    Format(u32),
    #[error("too large: {0}")]
    TooLarge(String),
    #[error("not a valid archive: {0}")]
    Archive(String),
}
