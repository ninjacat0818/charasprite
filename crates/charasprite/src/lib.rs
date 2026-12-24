//! 部品を組み合わせてキャラクターを表現するスプライトの検証、操作、描画。
//!
//! - [`Library`] — `packages/` を読み込み、検証する
//! - [`Character`] — 骨組みのルールを守りながら着せ替える
//! - [`Character::render`] — 1コマの画像を作る
//! - [`compat`] — 公開済みの版と互換かを調べる
//!
//! 仕様は `docs/format.md` を参照。

mod character;
pub mod compat;
mod credits;
mod images;
mod library;
mod path;
mod render;
mod resolve;
mod validate;

pub use character::{Character, CharacterProblem, EditError};
pub use charasprite_format as format;
pub use credits::CreditEntry;
pub use image;
pub use images::{ImageError, limits};
pub use library::{Library, LoadError, PackageData, Problem};
pub use path::NodePath;
pub use render::{Area, RenderError, Rendered};
pub use resolve::{PoseFallback, Reason, Undrawable, ViewReport};
