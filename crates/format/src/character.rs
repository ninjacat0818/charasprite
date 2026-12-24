use serde::{Deserialize, Serialize};

use crate::{DataId, Direction, Map, PackageId, Version};

/// キャラクターのファイル。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterDef {
    pub format: u32,
    pub rig: DataId,
    /// 使ったパッケージと版。保存時に記録する。
    #[serde(default)]
    pub packages: Map<PackageId, Version>,
    /// `scope: Character` の色。
    #[serde(default)]
    pub colors: Map<String, DataId>,
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub component: DataId,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub colors: Map<String, DataId>,
    /// ビュー → 使う追加の絵。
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

/// 表示するときの指定。キャラクターには保存しない。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Display {
    pub view: DataId,
    pub pose: String,
    pub direction: Direction,
    #[serde(default)]
    pub time_ms: u64,
    /// 省略時は陰影も影も付けない。
    #[serde(default)]
    pub light: Option<Light>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    /// 光の来る方向。右、下、手前が正。手前は1以上。
    pub direction: (i32, i32, i32),
    /// 落ち影で暗くする段数。
    pub shadow_steps: u32,
}
