//! 1コマの描画。手順は仕様書の「Rendering steps」に対応する。

use std::{collections::HashMap, path::Path};

use charasprite_format::{
    ByPose, Color, Cover, DataId, Direction, DirectionDef, Display, Images, Layer, Light, Mask,
    Offset, Order, Origin, Part, Point, Scope, Shape,
};
use image::{Rgba, RgbaImage};

use crate::{
    Character, Undrawable,
    images::{self, limits},
    resolve::{Placed, Scene},
};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("ビュー `{0}` がないか、別の骨組みのものです")]
    View(DataId),
    #[error("ポーズ `{0}` はありません")]
    Pose(String),
    #[error("向き `{0}` はありません")]
    Direction(Direction),
    #[error("切り抜き `{0}` はありません")]
    Crop(String),
    #[error("光の手前の成分は1以上にします")]
    Light,
    #[error("このビューでは描けません: {}", .0.iter().map(|u| u.to_string()).collect::<Vec<_>>().join("、"))]
    Undrawable(Vec<Undrawable>),
    #[error("{0}")]
    Image(String),
    #[error("出力が大きすぎます({0}x{1})")]
    TooLarge(i64, i64),
}

/// キャンバス上の範囲。`max` は含まない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub min: Point,
    pub max: Point,
}

impl Area {
    pub fn size(&self) -> (u32, u32) {
        let side = |min, max| i32::max(max - min, 0) as u32;
        (side(self.min.0, self.max.0), side(self.min.1, self.max.1))
    }

    fn include(&mut self, (x, y): Point) {
        self.min = (self.min.0.min(x), self.min.1.min(y));
        self.max = (self.max.0.max(x + 1), self.max.1.max(y + 1));
    }

    fn check(self) -> Result<Self, RenderError> {
        let side = |min, max| i64::from(max) - i64::from(min);
        let (w, h) = (side(self.min.0, self.max.0), side(self.min.1, self.max.1));
        let range = 1..=i64::from(limits::OUTPUT_SIZE);
        if range.contains(&w) && range.contains(&h) {
            Ok(self)
        } else {
            Err(RenderError::TooLarge(w, h))
        }
    }
}

/// 描いた1コマ。
#[derive(Debug, Clone)]
pub struct Rendered {
    pub image: RgbaImage,
    /// 接地影。`image` と同じ大きさで、下に重ねる。`ground` がなければ透明。
    pub shadow: RgbaImage,
    /// 画像の中での足元の位置。ビューに `ground` がなければ `None`。
    pub ground: Option<Point>,
    /// 実際に使ったポーズ。
    pub pose: String,
    pub frame: u32,
}

/// 色を替える前後で、パレットの何番目かを覚えておく。
type Ramp<'a> = &'a [Color];

#[derive(Clone, Copy)]
struct Pixel<'a> {
    color: [u8; 4],
    /// パレットで管理している色なら、パレットと段。
    ramp: Option<(Ramp<'a>, usize)>,
    normal: Option<[f32; 3]>,
}

struct Sprite<'a> {
    owner: usize,
    layer: usize,
    elevation: i32,
    pixels: HashMap<Point, Pixel<'a>>,
}

impl Character {
    /// 1コマを描く。`area` を省略すると、そのポーズと向きの全フレームが入る範囲にする。
    pub fn render(&self, display: &Display, area: Option<Area>) -> Result<Rendered, RenderError> {
        if display.light.is_some_and(|light| light.direction.2 < 1) {
            return Err(RenderError::Light);
        }
        let scene = self.drawable(&display.view)?;
        let (pose, _) = scene
            .pose(&display.pose)
            .ok_or_else(|| RenderError::Pose(display.pose.clone()))?;
        let frame = scene.view.poses[&pose].frame_at(display.time_ms);
        let area = match area {
            Some(area) => area.check()?,
            None => self.area(&display.view, &[&display.pose], &[display.direction])?,
        };
        let sprites = self.sprites(&scene, &pose, display.direction, frame)?;
        let (width, height) = area.size();
        let mut image = RgbaImage::new(width, height);
        for sprite in &sprites {
            for (&point, pixel) in &sprite.pixels {
                let Some(target) = pixel_at(&mut image, area, point) else {
                    continue;
                };
                let color = match &display.light {
                    Some(light) => shade(&sprites, sprite, point, pixel, light),
                    None => pixel.color,
                };
                blend(target, color);
            }
        }
        let ground = scene.view.ground(&pose);
        let mut shadow = RgbaImage::new(width, height);
        for point in ground_shadow(&sprites, ground) {
            if let Some(target) = pixel_at(&mut shadow, area, point) {
                *target = Rgba([0, 0, 0, 96]);
            }
        }
        Ok(Rendered {
            image,
            shadow,
            ground: ground.map(|(x, y)| (x - area.min.0, y - area.min.1)),
            pose,
            frame,
        })
    }

    /// 指定したポーズと向きの全フレームが入る、最小の範囲。
    pub fn area(
        &self,
        view: &DataId,
        poses: &[&str],
        directions: &[Direction],
    ) -> Result<Area, RenderError> {
        let scene = self.drawable(view)?;
        let (width, height) = scene.view.canvas;
        let mut area = Area {
            min: (0, 0),
            max: (width as i32, height as i32),
        };
        for pose in poses {
            let (pose, _) = scene
                .pose(pose)
                .ok_or_else(|| RenderError::Pose((*pose).to_owned()))?;
            for direction in directions {
                for frame in 0..scene.view.poses[&pose].frames {
                    let sprites = self.sprites(&scene, &pose, *direction, frame)?;
                    let points = sprites.iter().flat_map(|s| s.pixels.keys().copied());
                    points.for_each(|point| area.include(point));
                    ground_shadow(&sprites, scene.view.ground(&pose))
                        .for_each(|point| area.include(point));
                }
            }
        }
        area.check()
    }

    /// ビューの `crops` にある範囲。[`Character::render`] に渡して切り抜く。
    /// コマごとに揺れないよう、`time_ms` によらず、最初のフレームの位置で決める。
    pub fn crop(&self, display: &Display, name: &str) -> Result<Area, RenderError> {
        let scene = self.drawable(&display.view)?;
        let view = scene.view;
        let crop = view
            .crops
            .get(name)
            .ok_or_else(|| RenderError::Crop(name.to_owned()))?;
        let (pose, _) = scene
            .pose(&display.pose)
            .ok_or_else(|| RenderError::Pose(display.pose.clone()))?;
        let direction = display.direction;
        let mirrored = match view.direction(&pose, direction) {
            Some(DirectionDef::Mirror(_)) => true,
            Some(DirectionDef::Layers(_)) => false,
            None => return Err(RenderError::Direction(direction)),
        };
        let (base, offset) = match crop.origin {
            Origin::Canvas => ((0, 0), (0, 0)),
            Origin::Neck => {
                let shot = Shot {
                    character: self,
                    scene: &scene,
                    pose: &pose,
                    direction,
                    frame: 0,
                };
                let mut placed = scene.placed.iter();
                let head = placed.position(|p| scene.rig.head.as_ref() == Some(&p.component.kind));
                let offset = head.map_or((0, 0), |head| shot.offsets()[head]);
                (view.neck.unwrap_or_default(), offset)
            }
        };
        let (width, height) = (crop.size.0 as i32, crop.size.1 as i32);
        let mut x = base.0 + crop.at.0;
        if mirrored {
            x = view.canvas.0 as i32 - x - width;
        }
        let min = (x + offset.0, base.1 + crop.at.1 + offset.1);
        Area {
            min,
            max: (min.0 + width, min.1 + height),
        }
        .check()
    }

    pub(crate) fn drawable(&self, view: &DataId) -> Result<Scene<'_>, RenderError> {
        self.scene(view)
            .ok_or_else(|| RenderError::View(view.clone()))?
            .map_err(RenderError::Undrawable)
    }

    /// 奥から手前の順に並べた、マスクと色替えを済ませた絵。
    fn sprites<'a>(
        &'a self,
        scene: &Scene<'a>,
        pose: &str,
        direction: Direction,
        frame: u32,
    ) -> Result<Vec<Sprite<'a>>, RenderError> {
        let view = scene.view;
        let layers = match view.direction(pose, direction) {
            Some(DirectionDef::Layers(layers)) => layers,
            Some(DirectionDef::Mirror(source)) => match view.direction(pose, *source) {
                Some(DirectionDef::Layers(layers)) => layers,
                _ => return Err(RenderError::Direction(*source)),
            },
            None => return Err(RenderError::Direction(direction)),
        };
        let shot = Shot {
            character: self,
            scene,
            pose,
            direction,
            frame,
        };
        let offsets = shot.offsets();
        let mut found = Vec::new();
        for (index, placed) in scene.placed.iter().enumerate() {
            let covers = shot.covers(index);
            let state = covers
                .iter()
                .filter(|c| c.target == index)
                .filter_map(|c| Some((c, c.cover.state.as_ref()?)))
                .max_by_key(|(c, _)| (scene.placed[c.owner].tier, c.owner))
                .and_then(|(_, state)| placed.art.states.get(state));
            let parts = state.map_or(&placed.art.parts, |state| &state.parts);
            let mut erase = Vec::new();
            let mut hidden = false;
            for applied in &covers {
                let states = &scene.placed[applied.target].art.states;
                let has_state = |state: &String| states.contains_key(state);
                if matches!(applied.cover.mask, Mask::Fallback(_))
                    && applied.cover.state.as_ref().is_some_and(has_state)
                {
                    continue;
                }
                match applied.cover.mask.shape() {
                    Shape::Full => hidden = true,
                    Shape::Images(images) => {
                        let owner = &scene.placed[applied.owner];
                        erase.push(shot.draw(images, owner.dir, offsets[applied.owner], None)?);
                    }
                }
            }
            if hidden {
                continue;
            }
            let ramps = self.ramps(placed);
            for (order, part) in parts.iter().enumerate() {
                let Some(layer) = layers.iter().position(|l| l.name == part.layer) else {
                    continue;
                };
                let mut sprite =
                    shot.sprite(index, part, layer, &layers[layer], &offsets, &ramps)?;
                for mask in &erase {
                    sprite.pixels.retain(|point, _| !mask.contains_key(point));
                }
                found.push((order, sprite));
            }
        }
        // `Reversed` でも、同じ部品の画像は書いた順のままにする
        found.sort_by_key(|(order, sprite)| {
            let tree = sprite.owner as i64;
            let tree = match layers[sprite.layer].order {
                Order::Normal => tree,
                Order::Reversed => -tree,
            };
            (sprite.layer, tree, *order)
        });
        Ok(found.into_iter().map(|(_, sprite)| sprite).collect())
    }

    /// 絵を描いた色 → 替えた後のパレットと段。
    fn ramps<'a>(&'a self, placed: &Placed<'a>) -> HashMap<[u8; 3], (Ramp<'a>, usize)> {
        let library = self.library();
        let rig = library.rig(&placed.component.rig);
        let mut ramps = HashMap::new();
        for (name, slot) in &placed.component.colors {
            let scope = rig.and_then(|rig| Some(rig.color_groups.get(&slot.group)?.scope));
            let chosen = match scope {
                Some(Scope::Character) => self.def().colors.get(&slot.group),
                _ => placed.node.colors.get(name),
            };
            let palette = |id| library.palette(id).map(|p| p.colors.as_slice());
            if let Some(base) = palette(&slot.base)
                && let Some(new) = palette(chosen.unwrap_or(&slot.base))
            {
                for (step, color) in base.iter().enumerate() {
                    ramps.insert(color.0, (new, step));
                }
            }
        }
        ramps
    }
}

/// ある部品にかかる `covers`。
struct Applied<'a> {
    owner: usize,
    /// `target` の種類に合った部品。調べている部品自身か、その祖先。
    target: usize,
    cover: &'a Cover,
}

/// 描くコマ。
struct Shot<'s, 'a> {
    character: &'a Character,
    scene: &'s Scene<'a>,
    pose: &'s str,
    direction: Direction,
    frame: u32,
}

impl<'a> Shot<'_, 'a> {
    fn covers(&self, index: usize) -> Vec<Applied<'a>> {
        let placed = &self.scene.placed;
        let mut found = Vec::new();
        for (owner, coverer) in placed.iter().enumerate() {
            // 自分自身と、自分の子は対象にしない
            if self.scene.contains(owner, index) {
                continue;
            }
            for cover in &coverer.art.covers {
                let mut next = Some(index);
                while let Some(target) = next {
                    if placed[target].component.kind == cover.target && self.reaches(owner, target)
                    {
                        found.push(Applied {
                            owner,
                            target,
                            cover,
                        });
                    }
                    next = placed[target].parent;
                }
            }
        }
        found
    }

    /// 着るもの同士では、内側のものだけを対象にする。
    fn reaches(&self, owner: usize, target: usize) -> bool {
        let (a, b) = (&self.scene.placed[owner], &self.scene.placed[target]);
        match (a.tier, b.tier) {
            (Some(outer), Some(inner)) => {
                let same_slot = a.parent == b.parent && a.slot == b.slot;
                inner < outer || (inner == outer && same_slot && target < owner)
            }
            _ => true,
        }
    }

    /// ポーズと向きに合う値と、左右反転するか、使ったポーズを返す。
    fn pick<'m, T>(&self, poses: &'m ByPose<T>) -> Option<(&'m T, bool, bool)> {
        let default = self.scene.rig.default_pose.as_str();
        let (pose, map) = [self.pose, default]
            .into_iter()
            .find_map(|pose| Some((pose, poses.get(pose)?)))?;
        let same_pose = pose == self.pose;
        if let Some(value) = map.get(&self.direction) {
            return Some((value, false, same_pose));
        }
        match self.scene.view.direction(pose, self.direction)? {
            DirectionDef::Mirror(source) => Some((map.get(source)?, true, same_pose)),
            DirectionDef::Layers(_) => None,
        }
    }

    /// 部品ごとの、親から積み上げたずれ。
    fn offsets(&self) -> Vec<Point> {
        let mut offsets: Vec<Point> = Vec::with_capacity(self.scene.placed.len());
        for placed in &self.scene.placed {
            let Some(parent) = placed.parent else {
                offsets.push((0, 0));
                continue;
            };
            let own = self.scene.placed[parent].art.offsets.get(placed.slot);
            let (x, y) = own.and_then(|poses| self.pick(poses)).map_or(
                (0, 0),
                |(offset, mirrored, same_pose)| {
                    let frame = if same_pose { self.frame as usize } else { 0 };
                    let (x, y) = match offset {
                        Offset::Fixed(x, y) => (*x, *y),
                        Offset::Frames(points) => points.get(frame).copied().unwrap_or_default(),
                    };
                    (if mirrored { -x } else { x }, y)
                },
            );
            // 親は必ず先に並んでいる
            let (px, py) = offsets[parent];
            offsets.push((px + x, py + y));
        }
        offsets
    }

    fn sprite(
        &self,
        owner: usize,
        part: &Part,
        layer: usize,
        def: &Layer,
        offsets: &[Point],
        ramps: &HashMap<[u8; 3], (Ramp<'a>, usize)>,
    ) -> Result<Sprite<'a>, RenderError> {
        let dir = self.scene.placed[owner].dir;
        Ok(Sprite {
            owner,
            layer,
            elevation: part.elevation.unwrap_or(def.elevation),
            pixels: self.draw(&part.images, dir, offsets[owner], Some(ramps))?,
        })
    }

    /// 透明でない画素を、キャンバス上の位置に並べる。
    fn draw(
        &self,
        images: &Images,
        dir: &Path,
        offset: Point,
        ramps: Option<&HashMap<[u8; 3], (Ramp<'a>, usize)>>,
    ) -> Result<HashMap<Point, Pixel<'a>>, RenderError> {
        let mut pixels = HashMap::new();
        let Some((picture, mirrored, same_pose)) = self.pick(images) else {
            return Ok(pixels);
        };
        let canvas = self.scene.view.canvas;
        let frame = if same_pose { self.frame } else { 0 };
        let cache = &self.character.library().images;
        let Some(cell) =
            images::cell(cache, dir, canvas, picture, frame).map_err(RenderError::Image)?
        else {
            return Ok(pixels);
        };
        for y in 0..cell.size.1 {
            for x in 0..cell.size.0 {
                let (ix, iy) = (cell.origin.0 + x, cell.origin.1 + y);
                let color = cell.image.get_pixel(ix, iy).0;
                let [r, g, b, alpha] = color;
                if alpha == 0 {
                    continue;
                }
                let mut px = cell.at.0 + x as i32;
                if mirrored {
                    px = canvas.0 as i32 - 1 - px;
                }
                let ramp = ramps.and_then(|ramps| ramps.get(&[r, g, b]).copied());
                let color = ramp.map_or(color, |(ramp, step)| with_alpha(ramp[step], alpha));
                let normal = cell.normal.as_ref().map(|normal| {
                    let [nx, ny, nz, _] = normal.get_pixel(ix, iy).0;
                    let unit = |v: u8| f32::from(v) / 127.5 - 1.0;
                    // 法線マップは上が正、キャンバスは下が正
                    let nx = if mirrored { -unit(nx) } else { unit(nx) };
                    [nx, -unit(ny), unit(nz)]
                });
                let point = (px + offset.0, cell.at.1 + y as i32 + offset.1);
                pixels.insert(
                    point,
                    Pixel {
                        color,
                        ramp,
                        normal,
                    },
                );
            }
        }
        Ok(pixels)
    }
}

fn with_alpha(Color([r, g, b]): Color, alpha: u8) -> [u8; 4] {
    [r, g, b, alpha]
}

fn pixel_at(image: &mut RgbaImage, area: Area, (x, y): Point) -> Option<&mut Rgba<u8>> {
    let x = u32::try_from(x - area.min.0).ok()?;
    let y = u32::try_from(y - area.min.1).ok()?;
    image.get_pixel_mut_checked(x, y)
}

fn blend(Rgba(below): &mut Rgba<u8>, above: [u8; 4]) {
    let (a, b) = (u32::from(above[3]), u32::from(below[3]));
    let rest = b * (255 - a);
    let total = a * 255 + rest;
    if total == 0 {
        return;
    }
    for i in 0..3 {
        let mixed = u32::from(above[i]) * a * 255 + u32::from(below[i]) * rest;
        below[i] = ((mixed + total / 2) / total) as u8;
    }
    below[3] = ((total + 127) / 255) as u8;
}

/// 法線と、手前の部品が落とす影から、パレットの段をずらす。
fn shade(
    sprites: &[Sprite],
    sprite: &Sprite,
    point: Point,
    pixel: &Pixel,
    light: &Light,
) -> [u8; 4] {
    let Some((ramp, step)) = pixel.ramp else {
        return pixel.color;
    };
    let (lx, ly, lz) = light.direction;
    let (lx, ly, lz) = (lx as f32, ly as f32, lz as f32);
    let mut step = step as i64;
    if let Some([nx, ny, nz]) = pixel.normal {
        let light_len = (lx * lx + ly * ly + lz * lz).sqrt();
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(f32::EPSILON);
        let facing = (nx * lx + ny * ly + nz * lz) / (len * light_len);
        // 平らな面を基準にする
        step += ((facing - lz / light_len) * 2.0).round() as i64;
    }
    let shadowed = sprites.iter().any(|other| {
        let height = other.elevation.saturating_sub(sprite.elevation);
        let shift = |v: f32| (v / lz * height as f32).round() as i32;
        let source = (
            point.0.saturating_add(shift(lx)),
            point.1.saturating_add(shift(ly)),
        );
        height > 0 && other.owner != sprite.owner && other.pixels.contains_key(&source)
    });
    if shadowed {
        step -= i64::from(light.shadow_steps);
    }
    let step = step.clamp(0, ramp.len() as i64 - 1) as usize;
    with_alpha(ramp[step], pixel.color[3])
}

/// 足元を中心に、根の部品の幅に合わせた楕円。足元がなければ空。
fn ground_shadow(sprites: &[Sprite], ground: Option<Point>) -> impl Iterator<Item = Point> {
    let root = sprites.iter().filter(|s| s.owner == 0);
    let xs = root.flat_map(|s| s.pixels.keys().map(|p| p.0));
    let (min, max) = xs.fold((i32::MAX, i32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    let half = if min > max { 0 } else { (max - min + 1) / 2 };
    let height = (half / 3).max(1);
    let inside = move |x: i32, y: i32| {
        let (x, y) = (i64::from(x), i64::from(y));
        let (x, y) = (2 * x, 2 * y);
        // 端に1画素だけ飛び出さないよう、半画素だけ広げる
        let (w, h) = (2 * i64::from(half) + 1, 2 * i64::from(height) + 1);
        half > 0 && x * x * h * h + y * y * w * w <= w * w * h * h
    };
    ground.into_iter().flat_map(move |ground| {
        (-height..=height)
            .flat_map(move |y| (-half..=half).map(move |x| (x, y)))
            .filter(move |(x, y)| inside(*x, *y))
            .map(move |(x, y)| (ground.0 + x, ground.1 + y))
    })
}
