use serde::{Deserialize, Serialize};

use crate::{Color, DataId, Direction, Map, PackageId, Usable, Version};

/// `charasprite.yaml`, at the top of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProjectDef {
    #[cfg_attr(feature = "schema", schemars(extend("const" = crate::FORMAT)))]
    pub format: u32,
    /// Packages that the characters can use and the minimum versions required.
    #[serde(default)]
    pub dependencies: Map<PackageId, Version>,
}

/// `*.chara.yaml`: what a character can wear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CharacterDef {
    #[cfg_attr(feature = "schema", schemars(extend("const" = crate::FORMAT)))]
    pub format: u32,
    /// The components that its looks can use. A package stands for all of its components.
    #[cfg_attr(feature = "schema", schemars(length(min = 1)))]
    pub components: Vec<Usable>,
    /// Shared color of the rig → color. The same in every look.
    #[serde(default)]
    pub colors: Map<String, Color>,
    /// Name of the look to show first.
    pub default: String,
}

/// `*.chara-look.yaml`: what a character wears. The rig is that of the component at `root`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Look {
    #[cfg_attr(feature = "schema", schemars(extend("const" = crate::FORMAT)))]
    pub format: u32,
    /// Name of the character, which is its file name without `.chara.yaml`.
    pub character: String,
    /// Shared color of the rig → color, except those that the character has.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub colors: Map<String, Color>,
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub component: DataId,
    /// Name of the area → color.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub colors: Map<String, Color>,
    /// View → extra art to use.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub arts: Map<DataId, DataId>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub slots: Map<String, Vec<Node>>,
}

impl Node {
    pub fn new(component: DataId) -> Self {
        Node {
            component,
            colors: Map::new(),
            arts: Map::new(),
            slots: Map::new(),
        }
    }
}

/// Display settings. Not saved in the look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub view: DataId,
    pub pose: String,
    pub direction: Direction,
    #[serde(default)]
    pub time_ms: u64,
    #[serde(default)]
    pub shadow: Shadow,
}

/// Which shadows are drawn on the character. The data for the other way is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Shadow {
    /// The `shade` and `cast` drawn in the art.
    #[default]
    Drawn,
    /// Shadows between components, calculated from their elevations.
    Computed {
        /// Where the light comes from. Right, down and toward the viewer are positive. The last is at least 1.
        light: (i32, i32, i32),
        depth: u32,
    },
    /// Neither these shadows nor the ground shadow.
    Off,
}
