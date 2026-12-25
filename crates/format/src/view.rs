use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{DataId, Map};

/// A position or offset on the canvas. Right and down are positive.
pub type Point = (i32, i32);

/// A view. Defines the appearance from one viewpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct View {
    #[cfg_attr(feature = "schema", schemars(regex(pattern = crate::schema::NAME)))]
    pub id: String,
    pub rig: DataId,
    pub style: Style,
    pub canvas: (u32, u32),
    /// The feet. When omitted, no ground shadow is drawn.
    #[serde(default)]
    pub ground: Option<Point>,
    #[serde(default)]
    pub neck: Option<Point>,
    /// Kinds that are not drawn. Their children are not drawn either.
    #[serde(default)]
    pub omits: Vec<String>,
    /// Draws every pose as `default_pose`.
    #[serde(default)]
    pub default_pose_only: bool,
    /// Name → area to crop.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Map<crate::schema::Name, Crop>"))]
    pub crops: Map<String, Crop>,
    /// Kind → slot → position of the child's base.
    #[serde(default)]
    pub anchors: Map<String, Map<String, Point>>,
    pub directions: Map<Direction, DirectionDef>,
    pub poses: Map<String, ViewPose>,
}

impl View {
    /// The definition of a direction, including overrides per pose.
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

/// An area to crop, for thumbnails and so on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Crop {
    #[serde(default)]
    pub origin: Origin,
    /// Top-left corner, measured from `origin`.
    pub at: Point,
    pub size: (u32, u32),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Origin {
    /// Top-left corner of the canvas.
    #[default]
    Canvas,
    /// `neck` plus the head offset written by the body.
    Neck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Style {
    QuarterView,
    Isometric,
    TopDown,
    SideView,
    /// Face pictures and standing portraits.
    Portrait,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DirectionDef {
    /// Rearmost first.
    Layers(Vec<Layer>),
    /// Flips another direction horizontally.
    Mirror(Direction),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Layer {
    #[cfg_attr(feature = "schema", schemars(with = "crate::schema::Name"))]
    pub name: String,
    /// Height toward the viewer, in pixels.
    pub elevation: i32,
    #[serde(default)]
    pub order: Order,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Order {
    #[default]
    Normal,
    Reversed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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
            playback: Playback::Forward,
            ground: None,
            directions: Map::new(),
        }
    }
}

impl ViewPose {
    /// How many frames are shown before the playback repeats. For `Once`, before it stops.
    pub fn cycle(&self) -> u32 {
        let frames = self.frames.max(1);
        match self.playback {
            Playback::Forward | Playback::Reverse | Playback::Once => frames,
            Playback::PingPong | Playback::PingPongReverse => (2 * (frames - 1)).max(1),
        }
    }

    /// The frame at the elapsed time.
    pub fn frame_at(&self, time_ms: u64) -> u32 {
        let last = u64::from(self.frames.max(1) - 1);
        let shown = time_ms / u64::from(self.frame_ms.unwrap_or(1).max(1));
        let step = shown % u64::from(self.cycle());
        (match self.playback {
            Playback::Forward => step,
            Playback::Reverse => last - step,
            // The first and last frames are not repeated where the direction turns
            Playback::PingPong => step.min(2 * last - step),
            Playback::PingPongReverse => last - step.min(2 * last - step),
            Playback::Once => shown.min(last),
        }) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Playback {
    /// Repeats from the first frame to the last.
    Forward,
    /// Repeats from the last frame to the first.
    Reverse,
    /// Repeats forward and back, such as 0, 1, 2, 1.
    PingPong,
    /// Repeats back and forward, such as 2, 1, 0, 1.
    PingPongReverse,
    /// Plays forward once and stays on the last frame.
    Once,
}
