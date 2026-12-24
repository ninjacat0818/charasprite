//! charaspriteのファイル形式。仕様は `docs/format.md` を参照。
//!
//! ここにあるのはファイルの形をそのまま表す型だけで、参照先の有無などの検証は
//! `charasprite` クレートが行う。

mod asset;
mod character;
mod id;
mod map;
mod package;
mod rig;
mod view;

pub use asset::*;
pub use character::*;
pub use id::*;
pub use map::Map;
pub use package::*;
pub use rig::*;
pub use view::*;

use ron::extensions::Extensions;
use serde::{Serialize, de::DeserializeOwned};

/// 対応しているデータ形式の版。
pub const FORMAT: u32 = 1;

/// このクレートの形式で読める型。
pub trait Readable: DeserializeOwned {}
impl<T: DeserializeOwned> Readable for T {}

fn options() -> ron::Options {
    // 省略できる項目を `Some(...)` なしで書けるようにする
    ron::Options::default().with_default_extension(Extensions::IMPLICIT_SOME)
}

/// RONを読む。エラーには行と列が入る。
pub fn from_str<T: Readable>(text: &str) -> Result<T, ron::error::SpannedError> {
    options().from_str(text)
}

/// RONとして書き出す。
pub fn to_string<T: Serialize>(value: &T) -> Result<String, ron::Error> {
    let config = ron::ser::PrettyConfig::new().indentor("  ").new_line("\n");
    options()
        .to_string_pretty(value, config)
        .map(|text| text + "\n")
}
