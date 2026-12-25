use serde::{Deserialize, Serialize};

use crate::{Color, Map};

/// A rig. Defines the meaning that does not depend on the viewpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Rig {
    #[cfg_attr(feature = "schema", schemars(regex(pattern = crate::schema::NAME)))]
    pub id: String,
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Map<crate::schema::Name, RigPose>")
    )]
    pub poses: Map<String, RigPose>,
    pub default_pose: String,
    /// Colors shared by the whole character, and the color used when the character does not choose one.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Map<crate::schema::Name, Color>"))]
    pub shared_colors: Map<String, Color>,
    #[serde(default)]
    pub wear: WearRules,
    /// The kind at the root of the tree.
    pub root: String,
    /// The kind that is drawn at the `neck` of the view.
    #[serde(default)]
    pub head: Option<String>,
    #[cfg_attr(feature = "schema", schemars(with = "Map<crate::schema::Name, Kind>"))]
    pub kinds: Map<String, Kind>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RigPose {
    /// The pose used instead when this one is not supported.
    #[serde(default)]
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct WearRules {
    /// Tiers, innermost first.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<crate::schema::Name>"))]
    pub tiers: Vec<String>,
    /// Regions that can be occupied.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<crate::schema::Name>"))]
    pub regions: Vec<String>,
}

/// A kind of component.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Kind {
    pub by_pose: bool,
    /// Has art for each shape of this kind. The nearest component of the kind above it in the tree decides.
    pub fits: Option<String>,
    /// Regions it may occupy. If present, the component has a tier and regions.
    pub wearable: Option<Vec<String>>,
    /// Tiers it may use. All of them when omitted.
    pub tiers: Option<Vec<String>>,
    #[cfg_attr(feature = "schema", schemars(with = "Vec<crate::schema::Name>"))]
    pub states: Vec<String>,
    #[cfg_attr(feature = "schema", schemars(with = "Map<crate::schema::Name, Slot>"))]
    pub slots: Map<String, Slot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub accepts: Vec<String>,
    pub count: Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Count {
    One,
    Optional,
    Many,
}
