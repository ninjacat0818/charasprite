use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{DataId, Map};

/// キャンバス上の位置やずれ。右と下が正。
pub type Point = (i32, i32);

/// ビュー。1つの視点での見え方を決める。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub id: String,
    pub rig: DataId,
    pub style: Style,
    pub canvas: (u32, u32),
    /// 足元。省略すると、接地影を出さない。
    #[serde(default)]
    pub ground: Option<Point>,
    #[serde(default)]
    pub neck: Option<Point>,
    /// 描かない種類。その子も描かない。
    #[serde(default)]
    pub omits: Vec<String>,
    /// どのポーズも `default_pose` で描く。
    #[serde(default)]
    pub default_pose_only: bool,
    /// 名前 → 切り抜く範囲。
    #[serde(default)]
    pub crops: Map<String, Crop>,
    /// 種類 → スロット → 子の付け根の位置。
    #[serde(default)]
    pub anchors: Map<String, Map<String, Point>>,
    pub directions: Map<Direction, DirectionDef>,
    pub poses: Map<String, ViewPose>,
}

impl View {
    /// ポーズごとの上書きを含めた、向きの定義。
    pub fn direction(&self, pose: &str, direction: Direction) -> Option<&DirectionDef> {
        self.poses
            .get(pose)
            .and_then(|pose| pose.directions.get(&direction))
            .or_else(|| self.directions.get(&direction))
    }

    pub fn ground(&self, pose: &str) -> Option<Point> {
        self.poses
            .get(pose)
            .and_then(|pose| pose.ground)
            .or(self.ground)
    }
}

/// サムネイルなどのために切り抜く範囲。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    #[serde(default)]
    pub origin: Origin,
    /// `origin` から見た左上。
    pub at: Point,
    pub size: (u32, u32),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    /// キャンバスの左上。
    #[default]
    Canvas,
    /// `neck` に、身体が書いた頭のずれを足した位置。
    Neck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    QuarterView,
    Isometric,
    TopDown,
    SideView,
    /// 顔絵や立ち絵。
    Portrait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Direction {
    Down,
    DownLeft,
    Left,
    UpLeft,
    Up,
    UpRight,
    Right,
    DownRight,
}

impl Direction {
    pub const ALL: [Direction; 8] = [
        Direction::Down,
        Direction::DownLeft,
        Direction::Left,
        Direction::UpLeft,
        Direction::Up,
        Direction::UpRight,
        Direction::Right,
        Direction::DownRight,
    ];
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DirectionDef {
    /// 先頭が最も奥。
    Layers(Vec<Layer>),
    /// 他の向きを左右反転する。
    Mirror(Direction),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    /// 手前への高さ(ピクセル)。
    pub elevation: i32,
    #[serde(default)]
    pub order: Order,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    #[default]
    Normal,
    Reversed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ViewPose {
    pub frames: u32,
    pub frame_ms: Option<u32>,
    pub playback: Playback,
    pub ground: Option<Point>,
    pub directions: Map<Direction, DirectionDef>,
}

impl Default for ViewPose {
    fn default() -> Self {
        ViewPose {
            frames: 1,
            frame_ms: None,
            playback: Playback::Loop,
            ground: None,
            directions: Map::new(),
        }
    }
}

impl ViewPose {
    /// 経過時間に対応するフレーム。
    pub fn frame_at(&self, time_ms: u64) -> u32 {
        let frames = u64::from(self.frames.max(1));
        let frame = time_ms / u64::from(self.frame_ms.unwrap_or(1).max(1));
        (match self.playback {
            Playback::Loop => frame % frames,
            Playback::Once => frame.min(frames - 1),
        }) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Playback {
    Loop,
    Once,
}
