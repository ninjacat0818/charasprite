use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("`{0}` は `@namespace/package` の形ではありません")]
    PackageId(String),
    #[error("`{0}` は `@namespace/package/name` の形ではありません")]
    DataId(String),
    #[error("`{0}` は `メジャー.マイナー.パッチ` の形ではありません")]
    Version(String),
    #[error("`{0}` は `#RRGGBB` の形ではありません")]
    Color(String),
}

/// IDの1区切りとして使えるか。英小文字、数字、`-`、`_` だけを認める。
pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
}

macro_rules! string_conversions {
    ($type:ty) => {
        impl TryFrom<String> for $type {
            type Error = ParseError;
            fn try_from(text: String) -> Result<Self, ParseError> {
                text.parse()
            }
        }
        impl From<$type> for String {
            fn from(value: $type) -> String {
                value.to_string()
            }
        }
    };
}

/// `@namespace/package`
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageId {
    namespace: String,
    name: String,
}

impl PackageId {
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// このパッケージの中のデータを指すID。名前が使えない文字を含めば `None`。
    pub fn data(&self, name: &str) -> Option<DataId> {
        is_valid_name(name).then(|| DataId {
            package: self.clone(),
            name: name.to_owned(),
        })
    }
}

impl FromStr for PackageId {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        text.strip_prefix('@')
            .and_then(|rest| rest.split_once('/'))
            .filter(|(namespace, name)| is_valid_name(namespace) && is_valid_name(name))
            .map(|(namespace, name)| PackageId {
                namespace: namespace.to_owned(),
                name: name.to_owned(),
            })
            .ok_or_else(|| ParseError::PackageId(text.to_owned()))
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}/{}", self.namespace, self.name)
    }
}

string_conversions!(PackageId);

/// `@namespace/package/name`
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DataId {
    package: PackageId,
    name: String,
}

impl DataId {
    pub fn package(&self) -> &PackageId {
        &self.package
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl FromStr for DataId {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        text.rsplit_once('/')
            .and_then(|(package, name)| package.parse::<PackageId>().ok()?.data(name))
            .ok_or_else(|| ParseError::DataId(text.to_owned()))
    }
}

impl fmt::Display for DataId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.package, self.name)
    }
}

string_conversions!(DataId);

/// `メジャー.マイナー.パッチ`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// `required` を必要とする相手に、この版を使えるか。
    pub fn satisfies(self, required: Version) -> bool {
        self >= required
            && self.major == required.major
            && (self.major > 0 || self.minor == required.minor)
    }
}

impl FromStr for Version {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        let parse = || {
            let mut parts = text.split('.').map(|part| {
                let digits = part.bytes().all(|b| b.is_ascii_digit());
                (digits && (part == "0" || !part.starts_with('0')))
                    .then(|| part.parse().ok())
                    .flatten()
            });
            let version = Version {
                major: parts.next()??,
                minor: parts.next()??,
                patch: parts.next()??,
            };
            parts.next().is_none().then_some(version)
        };
        parse().ok_or_else(|| ParseError::Version(text.to_owned()))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

string_conversions!(Version);

/// `#RRGGBB`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(pub [u8; 3]);

impl Color {
    /// 明るさ。パレットが暗い順かを調べるのに使う。
    pub fn luminance(self) -> u32 {
        let [r, g, b] = self.0.map(u32::from);
        299 * r + 587 * g + 114 * b
    }
}

impl FromStr for Color {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        text.strip_prefix('#')
            .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .map(|value| Color([(value >> 16) as u8, (value >> 8) as u8, value as u8]))
            .ok_or_else(|| ParseError::Color(text.to_owned()))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02X}{g:02X}{b:02X}")
    }
}

string_conversions!(Color);
