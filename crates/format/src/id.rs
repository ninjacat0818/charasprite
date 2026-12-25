use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("`{0}` is not in the form `@namespace/package`")]
    PackageId(String),
    #[error("`{0}` is not in the form `@namespace/package/name`")]
    DataId(String),
    #[error("`{0}` is not in the form `@namespace/package` or `@namespace/package/name`")]
    Usable(String),
    #[error("`{0}` is not in the form `major.minor.patch`")]
    Version(String),
    #[error("`{0}` is not in the form `#RRGGBB`")]
    Color(String),
    #[error("`{0}` is not names of lowercase letters, digits, `-` and `_` separated by `/`")]
    GridName(String),
}

/// Whether the text can be one segment of an ID: only lowercase ASCII letters, digits, `-` and `_`.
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
///
/// Files do not contain the series, so it is unknown right after reading. It is determined by the
/// `dependencies` of the package or project that contains it. A different series is a different package.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageId {
    namespace: String,
    name: String,
    series: Option<Series>,
}

impl PackageId {
    /// The series, or `None` if it is not determined yet.
    pub fn series(&self) -> Option<Series> {
        self.series
    }

    /// The ID with its series determined.
    pub fn at(&self, series: Series) -> PackageId {
        PackageId {
            series: Some(series),
            ..self.clone()
        }
    }

    /// The ID without a series, as it is written in files.
    pub fn without_series(&self) -> PackageId {
        PackageId {
            series: None,
            ..self.clone()
        }
    }

    /// Location inside `packages/`, such as `@charasprite/base/1`.
    pub fn folder(&self) -> String {
        match self.series {
            Some(series) => format!("{self}/{series}"),
            None => self.to_string(),
        }
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// ID of data in this package, or `None` if the name contains invalid characters.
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
                series: None,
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

    pub(crate) fn package_mut(&mut self) -> &mut PackageId {
        &mut self.package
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

/// A component, or a package that stands for all of its components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Usable {
    Package(PackageId),
    Component(DataId),
}

impl Usable {
    pub fn package(&self) -> &PackageId {
        match self {
            Usable::Package(id) => id,
            Usable::Component(id) => id.package(),
        }
    }

    pub fn contains(&self, component: &DataId) -> bool {
        match self {
            Usable::Package(id) => id == component.package(),
            Usable::Component(id) => id == component,
        }
    }
}

impl FromStr for Usable {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        let package = text.parse().map(Usable::Package);
        package
            .or_else(|_| text.parse().map(Usable::Component))
            .map_err(|_| ParseError::Usable(text.to_owned()))
    }
}

impl fmt::Display for Usable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Usable::Package(id) => id.fmt(f),
            Usable::Component(id) => id.fmt(f),
        }
    }
}

string_conversions!(Usable);

/// `major.minor.patch`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// Whether this version can be used where `required` is needed.
    pub fn satisfies(self, required: Version) -> bool {
        self >= required && self.series() == required.series()
    }

    pub fn series(self) -> Series {
        Series {
            major: self.major,
            minor: if self.major == 0 { self.minor } else { 0 },
        }
    }
}

/// A group of compatible versions: `1` for `1.4.2`, `0.3` for `0.3.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Series {
    major: u32,
    /// Used only when `major` is 0.
    minor: u32,
}

impl fmt::Display for Series {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.major {
            0 => write!(f, "0.{}", self.minor),
            major => write!(f, "{major}"),
        }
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
