//! Validation, editing and rendering of sprites that express characters as combinations of components.
//!
//! - [`Project`] — reads `charasprite.yaml`, the characters and their looks
//! - [`Library`] — reads and validates `packages/`
//! - [`Character`] — a character wearing a look, which can be changed while keeping the rules of the rig
//! - [`Character::render`] — makes the image of one frame
//! - [`compat`] — checks compatibility with a published version
//!
//! See `docs/format.md` for the specification.

mod character;
pub mod compat;
mod credits;
mod drawing;
mod library;
pub mod limits;
mod path;
mod project;
mod render;
mod resolve;
mod validate;

pub use character::{Character, CharacterProblem, Dependencies, EditError};
pub use charasprite_format as format;
pub use credits::CreditEntry;
pub use drawing::{Drawing, Drawings};
pub use image;
pub use library::{Library, LoadError, PackageData, Problem};
pub use path::NodePath;
pub use project::{FileProblem, Project, ProjectError, SaveError};
pub use render::{Bounds, RenderError, Rendered, shaded};
pub use resolve::{PoseFallback, Reason, Undrawable, ViewReport};
