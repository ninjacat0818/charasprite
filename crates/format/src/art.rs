//! Art written as grids of characters.

use std::{fmt, str::FromStr};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, Visitor, value::MapAccessDeserializer},
};

use crate::{ByPose, Color, ParseError, Point, at_frame, is_valid_name};

/// Pose → direction → picture.
pub type Pictures = ByPose<Picture>;

/// The number of an area: `1` to `9`, then `a` to `z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AreaIndex(u8);

impl AreaIndex {
    pub fn new(cell: u8) -> Option<Self> {
        matches!(cell, b'1'..=b'9' | b'a'..=b'z').then_some(AreaIndex(cell))
    }
}

impl fmt::Display for AreaIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", char::from(self.0))
    }
}

/// Digits are written without quotes.
impl Serialize for AreaIndex {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.is_ascii_digit() {
            serializer.serialize_u8(self.0 - b'0')
        } else {
            serializer.collect_str(self)
        }
    }
}

impl<'de> Deserialize<'de> for AreaIndex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Index;
        impl Visitor<'_> for Index {
            type Value = AreaIndex;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an area index from 1 to 9 or a to z")
            }

            fn visit_u64<E: Error>(self, value: u64) -> Result<AreaIndex, E> {
                self.visit_str(&value.to_string())
            }

            fn visit_i64<E: Error>(self, value: i64) -> Result<AreaIndex, E> {
                self.visit_str(&value.to_string())
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<AreaIndex, E> {
                match value.as_bytes() {
                    [cell] => AreaIndex::new(*cell),
                    _ => None,
                }
                .ok_or_else(|| E::custom(format!("`{value}` is not {}", &self as &dyn Expected)))
            }
        }
        use serde::de::Expected;
        deserializer.deserialize_any(Index)
    }
}

/// What an index in the art means. Has either `color` or `shared`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(
    feature = "schema",
    schemars(extend("oneOf" = [{"required": ["color"]}, {"required": ["shared"]}]))
)]
pub struct Area {
    #[cfg_attr(feature = "schema", schemars(with = "crate::schema::Name"))]
    pub name: String,
    /// The color, unless the character changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// Name of a shared color of the rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GridError {
    #[error("the grid is empty")]
    Empty,
    #[error("row {row} of the grid has {found} cells, but row 1 has {expected}")]
    Width {
        row: usize,
        found: usize,
        expected: usize,
    },
    #[error("`{cell}` in row {row} of the grid is not `.`, `#`, 1 to 9 or a to z")]
    Cell { cell: char, row: usize },
}

/// Contents of a file of a drawing: a rectangle of characters, one per pixel and one line per row.
/// `.` is empty.
///
/// The characters that can be used depend on the file, and are checked by the `charasprite` crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    width: usize,
    cells: Vec<u8>,
}

impl Grid {
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.cells.len() / self.width)
    }

    /// The cells that are not empty, with their positions.
    pub fn cells(&self) -> impl Iterator<Item = (Point, u8)> + '_ {
        let cells = self.cells.iter().enumerate();
        cells.filter(|(_, cell)| **cell != b'.').map(|(i, cell)| {
            let (x, y) = (i % self.width, i / self.width);
            ((x as i32, y as i32), *cell)
        })
    }

    /// The cell at the position, or `None` if it is empty or outside.
    pub fn get(&self, (x, y): Point) -> Option<u8> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        if x >= self.width {
            return None;
        }
        let cell = *self.cells.get(y * self.width + x)?;
        (cell != b'.').then_some(cell)
    }
}

impl FromStr for Grid {
    type Err = GridError;

    fn from_str(text: &str) -> Result<Self, GridError> {
        let mut width = 0;
        let mut cells = Vec::with_capacity(text.len());
        for (i, line) in text.trim_end_matches(['\r', '\n']).split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let row = i + 1;
            let valid = |c: &char| matches!(c, '.' | '#' | '1'..='9' | 'a'..='z');
            if let Some(cell) = line.chars().find(|c| !valid(c)) {
                return Err(GridError::Cell { cell, row });
            }
            if row == 1 {
                width = line.len();
            }
            if width == 0 {
                return Err(GridError::Empty);
            }
            if line.len() != width {
                return Err(GridError::Width {
                    row,
                    found: line.len(),
                    expected: width,
                });
            }
            cells.extend_from_slice(line.as_bytes());
        }
        Ok(Grid { width, cells })
    }
}

impl fmt::Display for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for row in self.cells.chunks(self.width) {
            writeln!(f, "{}", String::from_utf8_lossy(row))?;
        }
        Ok(())
    }
}

/// Path of a folder of drawings, from the folder next to the file with the art.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct GridName(String);

impl FromStr for GridName {
    type Err = ParseError;
    fn from_str(text: &str) -> Result<Self, ParseError> {
        if text.split('/').all(is_valid_name) {
            Ok(GridName(text.to_owned()))
        } else {
            Err(ParseError::GridName(text.to_owned()))
        }
    }
}

impl TryFrom<String> for GridName {
    type Error = ParseError;
    fn try_from(text: String) -> Result<Self, ParseError> {
        text.parse()
    }
}

impl From<GridName> for String {
    fn from(name: GridName) -> String {
        name.0
    }
}

impl fmt::Display for GridName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Picture {
    /// Draws nothing. In a mask, erases nothing.
    Hidden,
    /// Written without the name of the form.
    Frames(Frames),
}

/// Drawings in one folder and where to place them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Frames {
    pub name: GridName,
    /// Number of the drawing for each frame of the pose, or a single one used for all of them.
    /// When omitted, they are used in order, and a drawing alone in its folder is used for all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<u32>>,
    /// Canvas position of the top-left corner for each frame of the pose, or a single one.
    #[serde(default = "origin")]
    pub at: Vec<Point>,
}

fn origin() -> Vec<Point> {
    vec![(0, 0)]
}

impl Frames {
    /// The number and the position of the drawing to show at a frame of the pose.
    /// `drawings` is how many there are in the folder.
    pub fn at_frame(&self, index: u32, drawings: usize) -> Option<(usize, Point)> {
        let number = match &self.order {
            Some(order) => *at_frame(order, index)?,
            None if drawings == 1 => 0,
            None => index,
        };
        Some((number as usize, *at_frame(&self.at, index)?))
    }

    /// The numbers of the drawings that are used. May contain the same number more than once.
    pub fn numbers(&self, drawings: usize) -> Vec<usize> {
        match &self.order {
            Some(order) => order.iter().map(|number| *number as usize).collect(),
            None => (0..drawings).collect(),
        }
    }
}

impl Picture {
    pub fn frames(&self) -> Option<&Frames> {
        match self {
            Picture::Hidden => None,
            Picture::Frames(frames) => Some(frames),
        }
    }
}

impl Serialize for Picture {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Picture::Hidden => serializer.serialize_str("Hidden"),
            Picture::Frames(frames) => frames.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Picture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Form;
        impl<'de> Visitor<'de> for Form {
            type Value = Picture;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("`Hidden`, or a map with `name`, `order` and `at`")
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Picture, E> {
                match value {
                    "Hidden" => Ok(Picture::Hidden),
                    _ => Err(E::unknown_variant(value, &["Hidden"])),
                }
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Picture, M::Error> {
                Frames::deserialize(MapAccessDeserializer::new(map)).map(Picture::Frames)
            }
        }
        deserializer.deserialize_any(Form)
    }
}
