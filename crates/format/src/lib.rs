//! The charasprite file format. See `docs/format.md` for the specification.
//!
//! This crate contains only types that mirror the shape of the files. Validation, such as whether
//! references exist, is done by the `charasprite` crate.

mod art;
mod asset;
mod character;
mod file;
mod id;
pub mod limits;
mod map;
mod package;
mod references;
mod rig;
#[cfg(feature = "schema")]
mod schema;
mod view;

pub use art::*;
pub use asset::*;
pub use character::*;
pub use file::*;
pub use id::*;
pub use map::Map;
pub use package::*;
pub use references::References;
pub use rig::*;
pub use view::*;

use serde::{Serialize, de::DeserializeOwned};

/// The supported version of the data format.
pub const FORMAT: u32 = 1;

/// Types that can be read with this crate's format.
pub trait Readable: DeserializeOwned {}
impl<T: DeserializeOwned> Readable for T {}

/// A failure to read or write. When reading, it includes the line, the column and the wrong line.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct FormatError(String);

/// Reads YAML.
///
/// Anything that tools interpret differently is an error: merge keys (`<<`), and unquoted names
/// such as `1` or `null`.
pub fn from_str<T: Readable>(text: &str) -> Result<T, FormatError> {
    let options = serde_saphyr::options! {
        merge_keys: serde_saphyr::MergeKeyPolicy::Error,
        strict_booleans: true,
        no_schema: true,
        // Each component makes the character tree 4 levels deeper
        budget: serde_saphyr::budget! { max_depth: 256 },
    };
    serde_saphyr::from_str_with_options(text, options).map_err(|e| FormatError(e.to_string()))
}

/// Writes YAML.
pub fn to_string<T: Serialize>(value: &T) -> Result<String, FormatError> {
    serde_saphyr::to_string(value).map_err(|e| FormatError(e.to_string()))
}
