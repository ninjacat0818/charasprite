use serde::{Deserialize, Serialize};

use crate::Map;

/// 骨組み。視点によらない意味を決める。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    pub id: String,
    pub poses: Map<String, RigPose>,
    pub default_pose: String,
    #[serde(default)]
    pub color_groups: Map<String, ColorGroup>,
    #[serde(default)]
    pub wear: WearRules,
    /// 木の根になる種類。体型を決める。
    pub root: String,
    /// 頭の型を決める種類。
    #[serde(default)]
    pub head: Option<String>,
    pub kinds: Map<String, Kind>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigPose {
    /// 対応していないときに代わりに使うポーズ。
    #[serde(default)]
    pub fallback: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorGroup {
    pub size: usize,
    pub scope: Scope,
}

/// 色を決める単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Character,
    Component,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WearRules {
    /// 段。先頭が最も内側。
    pub tiers: Vec<String>,
    /// 占有部位。
    pub regions: Vec<String>,
}

/// 部品の種類。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kind {
    pub by_pose: bool,
    pub by_body: bool,
    pub by_head: bool,
    /// 占有してよい部位。指定があれば段と占有部位を持つ。
    pub wearable: Option<Vec<String>>,
    /// 使ってよい段。省略時はすべて。
    pub tiers: Option<Vec<String>>,
    pub states: Vec<String>,
    pub slots: Map<String, Slot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub accepts: Vec<String>,
    pub count: Count,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Count {
    One,
    Optional,
    Many,
}
