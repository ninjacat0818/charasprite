use std::fmt;

use serde::{
    Deserialize, Deserializer, Serialize,
    de::{
        MapAccess, SeqAccess, Visitor,
        value::{MapAccessDeserializer, SeqAccessDeserializer},
    },
};

use crate::{Area, AreaIndex, Credit, DataId, Direction, Map, Pictures, Point};

/// Pose → direction → value.
pub type ByPose<T> = Map<String, Map<Direction, T>>;

/// A shape of a kind, such as a body shape. It stands for a promise about the outline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Shape {
    #[cfg_attr(feature = "schema", schemars(regex(pattern = crate::schema::NAME)))]
    pub id: String,
    pub rig: DataId,
    /// The kind whose components can satisfy it.
    pub kind: String,
    /// View → reference outline, written with `#`.
    #[serde(default)]
    pub templates: Map<DataId, Pictures>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Component {
    #[cfg_attr(feature = "schema", schemars(regex(pattern = crate::schema::NAME)))]
    pub id: String,
    pub rig: DataId,
    pub kind: String,
    #[serde(default)]
    pub wear: Option<Wear>,
    #[serde(default)]
    pub areas: Map<AreaIndex, Area>,
    /// Shapes it satisfies, in order of preference.
    #[serde(default)]
    pub shapes: Vec<DataId>,
    #[serde(default)]
    pub views: Map<DataId, Art>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub credits: Vec<Credit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Wear {
    pub tier: String,
    pub regions: Vec<String>,
}

/// Art for one view, added to an existing component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ExtraArt {
    #[cfg_attr(feature = "schema", schemars(regex(pattern = crate::schema::NAME)))]
    pub id: String,
    pub component: DataId,
    pub view: DataId,
    pub art: Art,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub credits: Vec<Credit>,
}

/// Art for one view. Kinds without `fits` have a single one, and the others a list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Art {
    Common(ArtDef),
    /// Art for each shape of the kind given in `fits`.
    ByShape(Vec<ArtDef>),
}

impl Art {
    pub fn defs(&self) -> &[ArtDef] {
        match self {
            Art::Common(def) => std::slice::from_ref(def),
            Art::ByShape(defs) => defs,
        }
    }
}

impl<'de> Deserialize<'de> for Art {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Form;
        impl<'de> Visitor<'de> for Form {
            type Value = Art;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a map with `parts`, or a list of maps with `shapes` and `parts`")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Art, M::Error> {
                ArtDef::deserialize(MapAccessDeserializer::new(map)).map(Art::Common)
            }

            fn visit_seq<S: SeqAccess<'de>>(self, seq: S) -> Result<Art, S::Error> {
                Vec::deserialize(SeqAccessDeserializer::new(seq)).map(Art::ByShape)
            }
        }
        deserializer.deserialize_any(Form)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ArtDef {
    /// The shapes that use this art. Used only in lists.
    #[serde(default)]
    pub shapes: Vec<DataId>,
    pub parts: Vec<Part>,
    #[serde(default)]
    pub states: Map<String, StateArt>,
    #[serde(default)]
    pub covers: Vec<Cover>,
    /// Slot → offset of the child.
    #[serde(default)]
    pub offsets: Map<String, ByPose<Vec<Point>>>,
}

/// Art for a state, which replaces `parts` entirely.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StateArt {
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub layer: String,
    #[serde(default)]
    pub elevation: Option<i32>,
    pub art: Pictures,
}

/// The value for a frame of the pose, from a list with one for each frame or a single one for all.
pub fn at_frame<T>(values: &[T], index: u32) -> Option<&T> {
    match values {
        [value] => Some(value),
        values => values.get(index as usize),
    }
}

/// Changes the state of other components and erases part of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Cover {
    pub target: String,
    #[serde(default)]
    pub state: Option<String>,
    pub mask: Mask,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Mask {
    /// Erases only when the target has no art for `state`.
    Fallback(MaskShape),
    Always(MaskShape),
}

impl Mask {
    pub fn shape(&self) -> &MaskShape {
        match self {
            Mask::Fallback(shape) | Mask::Always(shape) => shape,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MaskShape {
    /// Erases the parts written with `#`.
    Grid(Pictures),
    Full,
}
