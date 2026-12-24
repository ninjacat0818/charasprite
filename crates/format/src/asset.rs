use serde::{Deserialize, Serialize};

use crate::{Color, Credit, DataId, Direction, Map, Point};

/// ポーズ → 向き → 値。
pub type ByPose<T> = Map<String, Map<Direction, T>>;
pub type Images = ByPose<Picture>;

/// 体型と頭の型。輪郭の約束を表す。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutlineType {
    pub id: String,
    pub rig: DataId,
    /// ビュー → 基準の輪郭。
    #[serde(default)]
    pub templates: Map<DataId, Images>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub id: String,
    pub rig: DataId,
    pub group: String,
    /// 暗い順。
    pub colors: Vec<Color>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub rig: DataId,
    pub kind: String,
    #[serde(default)]
    pub wear: Option<Wear>,
    #[serde(default)]
    pub colors: Map<String, ColorSlot>,
    /// 満たす体型。優先順。
    #[serde(default)]
    pub body_types: Vec<DataId>,
    /// 満たす頭の型。優先順。
    #[serde(default)]
    pub head_types: Vec<DataId>,
    #[serde(default)]
    pub views: Map<DataId, Art>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub credits: Vec<Credit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wear {
    pub tier: String,
    pub regions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorSlot {
    pub group: String,
    /// 絵を描いた色。
    pub base: DataId,
}

/// 既存のコンポーネントに足す、あるビューの絵。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraArt {
    pub id: String,
    pub component: DataId,
    pub view: DataId,
    pub art: Art,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub credits: Vec<Credit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Art {
    Common(ArtDef),
    ByBody(Vec<ArtDef>),
    ByHead(Vec<ArtDef>),
}

impl Art {
    pub fn defs(&self) -> &[ArtDef] {
        match self {
            Art::Common(def) => std::slice::from_ref(def),
            Art::ByBody(defs) | Art::ByHead(defs) => defs,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtDef {
    /// この絵を使う体型か頭の型。`Common` では書けない。
    #[serde(default)]
    pub types: Vec<DataId>,
    pub parts: Vec<Part>,
    #[serde(default)]
    pub states: Map<String, StateArt>,
    #[serde(default)]
    pub covers: Vec<Cover>,
    /// スロット → 子のずれ。
    #[serde(default)]
    pub offsets: Map<String, ByPose<Offset>>,
}

/// ある状態のとき、`parts` を丸ごと置き換える絵。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateArt {
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub layer: String,
    #[serde(default)]
    pub elevation: Option<i32>,
    pub images: Images,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Picture {
    Image {
        path: String,
        #[serde(default)]
        at: Point,
        #[serde(default)]
        normal: Option<String>,
    },
    Sheet {
        path: String,
        row: u32,
        #[serde(default)]
        frame: Option<(u32, u32)>,
        #[serde(default)]
        at: Point,
        #[serde(default)]
        normal: Option<String>,
    },
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Offset {
    Fixed(i32, i32),
    Frames(Vec<Point>),
}

/// 他の部品の状態を変え、一部を消す指定。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cover {
    pub target: String,
    #[serde(default)]
    pub state: Option<String>,
    pub mask: Mask,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Mask {
    /// 対象に `state` の絵がないときだけ消す。
    Fallback(Shape),
    Always(Shape),
}

impl Mask {
    pub fn shape(&self) -> &Shape {
        match self {
            Mask::Fallback(shape) | Mask::Always(shape) => shape,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// 不透明な部分を消す。
    Images(Images),
    Full,
}
