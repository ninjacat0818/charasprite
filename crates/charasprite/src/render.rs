//! Rendering of one frame. The steps correspond to "Rendering steps" in the specification.

use std::collections::HashMap;

use charasprite_format::{
    AreaIndex, ByPose, Color, Cover, DataId, Direction, DirectionDef, Display, Grid, Mask,
    MaskShape, Order, Origin, Pictures, Point, Shadow, at_frame,
};
use image::{Rgba, RgbaImage};

use crate::{
    Character, Undrawable, limits,
    resolve::{Placed, Scene},
};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("view `{0}` does not exist or belongs to another rig")]
    View(DataId),
    #[error("pose `{0}` does not exist")]
    Pose(String),
    #[error("direction `{0}` does not exist")]
    Direction(Direction),
    #[error("crop `{0}` does not exist")]
    Crop(String),
    #[error("the component of the light toward the viewer must be at least 1")]
    Light,
    #[error("cannot be drawn in this view: {}", .0.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(", "))]
    Undrawable(Vec<Undrawable>),
    #[error("cannot use the shadow {0}")]
    Grid(String),
    #[error("the output is too large ({0}x{1})")]
    TooLarge(i64, i64),
}

/// A rectangle on the canvas. `max` is exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

impl Bounds {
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

/// One rendered frame.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub image: RgbaImage,
    /// The ground shadow, the same size as `image`, to be placed under it. Transparent without
    /// `ground` or with [`Shadow::Off`].
    pub shadow: RgbaImage,
    /// Position of the feet in the image. `None` if the view has no `ground`.
    pub ground: Option<Point>,
    /// The pose actually used.
    pub pose: String,
    pub frame: u32,
}

/// The color of an area at a depth of shadow.
///
/// Each step multiplies red, green and blue by 180, 170 and 190 out of 256, rounded to the nearest.
pub fn shaded(color: Color, depth: u32) -> Color {
    let mut color = color.0;
    // The color stops changing long before this
    for _ in 0..depth.min(64) {
        for (channel, factor) in color.iter_mut().zip([180, 170, 190]) {
            *channel = ((u32::from(*channel) * factor + 128) / 256) as u8;
        }
    }
    Color(color)
}

#[derive(Clone, Copy)]
struct Cell {
    color: Color,
    /// Depth of the shadow. In a sprite, it is the one written in `shade`.
    depth: u32,
}

struct Sprite {
    owner: usize,
    layer: usize,
    elevation: i32,
    pixels: HashMap<Point, Cell>,
    /// Depth of the shadow that falls on what is behind.
    cast: HashMap<Point, u32>,
}

impl Character {
    /// Renders one frame. When `bounds` is omitted, it fits all frames of the pose and direction.
    pub fn render(
        &self,
        display: &Display,
        bounds: Option<Bounds>,
    ) -> Result<Rendered, RenderError> {
        if matches!(display.shadow, Shadow::Computed { light, .. } if light.2 < 1) {
            return Err(RenderError::Light);
        }
        let scene = self.drawable(&display.view)?;
        let (pose, _) = scene
            .pose(&display.pose)
            .ok_or_else(|| RenderError::Pose(display.pose.clone()))?;
        let frame = scene.view.poses[&pose].frame_at(display.time_ms);
        let bounds = match bounds {
            Some(bounds) => bounds.check()?,
            None => self.bounds(&display.view, &[&display.pose], &[display.direction])?,
        };
        let drawn = display.shadow == Shadow::Drawn;
        let sprites = self.sprites(&scene, &pose, display.direction, frame, drawn)?;
        let (width, height) = bounds.size();
        let mut image = RgbaImage::new(width, height);
        for (point, cell) in flatten(&sprites, display.shadow) {
            if let Some(target) = pixel_at(&mut image, bounds, point) {
                let Color([r, g, b]) = shaded(cell.color, cell.depth);
                *target = Rgba([r, g, b, 255]);
            }
        }
        let ground = scene.view.ground(&pose);
        let mut shadow = RgbaImage::new(width, height);
        if display.shadow != Shadow::Off {
            for point in ground_shadow(&sprites, ground) {
                if let Some(target) = pixel_at(&mut shadow, bounds, point) {
                    *target = Rgba([0, 0, 0, 96]);
                }
            }
        }
        Ok(Rendered {
            image,
            shadow,
            ground: ground.map(|(x, y)| (x - bounds.min.0, y - bounds.min.1)),
            pose,
            frame,
        })
    }

    /// The smallest rectangle that fits all frames of the given pose and direction.
    pub fn bounds(
        &self,
        view: &DataId,
        poses: &[&str],
        directions: &[Direction],
    ) -> Result<Bounds, RenderError> {
        let scene = self.drawable(view)?;
        let (width, height) = scene.view.canvas;
        let mut bounds = Bounds {
            min: (0, 0),
            max: (width as i32, height as i32),
        };
        for pose in poses {
            let (pose, _) = scene
                .pose(pose)
                .ok_or_else(|| RenderError::Pose((*pose).to_owned()))?;
            for direction in directions {
                for frame in 0..scene.view.poses[&pose].frames {
                    let sprites = self.sprites(&scene, &pose, *direction, frame, false)?;
                    let points = sprites.iter().flat_map(|s| s.pixels.keys().copied());
                    points.for_each(|point| bounds.include(point));
                    ground_shadow(&sprites, scene.view.ground(&pose))
                        .for_each(|point| bounds.include(point));
                }
            }
        }
        bounds.check()
    }

    /// The rectangle in the view's `crops`. Pass it to [`Character::render`] to crop.
    /// To avoid shaking between frames, it uses the position of the first frame regardless of `time_ms`.
    pub fn crop(&self, display: &Display, name: &str) -> Result<Bounds, RenderError> {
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
                    scene: &scene,
                    pose: &pose,
                    direction,
                    frame: 0,
                    drawn: false,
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
        Bounds {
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

    /// Art with colors and masks applied, ordered from back to front.
    /// The shadows in the art are read only if `drawn`.
    fn sprites<'a>(
        &'a self,
        scene: &Scene<'a>,
        pose: &str,
        direction: Direction,
        frame: u32,
        drawn: bool,
    ) -> Result<Vec<Sprite>, RenderError> {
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
            scene,
            pose,
            direction,
            frame,
            drawn,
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
                    MaskShape::Full => hidden = true,
                    MaskShape::Grid(pictures) => {
                        erase.extend(shot.view(
                            pictures,
                            &scene.placed[applied.owner],
                            offsets[applied.owner],
                        )?);
                    }
                }
            }
            if hidden {
                continue;
            }
            let colors = self.colors(placed);
            for (order, part) in parts.iter().enumerate() {
                let Some(layer) = layers.iter().position(|l| l.name == part.layer) else {
                    continue;
                };
                let Some(shown) = shot.view(&part.art, placed, offsets[index])? else {
                    continue;
                };
                let kept = |point: &Point| !erase.iter().any(|mask| mask.contains(*point));
                let sprite = Sprite {
                    owner: index,
                    layer,
                    elevation: part.elevation.unwrap_or(layers[layer].elevation),
                    pixels: shown.pixels(&colors).filter(|(p, _)| kept(p)).collect(),
                    cast: shown.cast().filter(|(p, _)| kept(p)).collect(),
                };
                found.push((order, sprite));
            }
        }
        // Even with `Reversed`, art of the same component stays in the order written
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

    fn colors(&self, placed: &Placed) -> HashMap<AreaIndex, Color> {
        let areas = placed.component.areas.iter();
        areas
            .filter_map(|(index, area)| Some((*index, self.area_color(placed.node, area)?)))
            .collect()
    }
}

/// The `covers` that apply to a component.
struct Applied<'a> {
    owner: usize,
    /// The component that matches the kind of `target`: the one being checked or its ancestor.
    target: usize,
    cover: &'a Cover,
}

/// What to draw.
struct Shot<'s, 'a> {
    scene: &'s Scene<'a>,
    pose: &'s str,
    direction: Direction,
    frame: u32,
    /// Whether to read the shadows in the art.
    drawn: bool,
}

impl<'a> Shot<'_, 'a> {
    fn covers(&self, index: usize) -> Vec<Applied<'a>> {
        let placed = &self.scene.placed;
        let mut found = Vec::new();
        for (owner, coverer) in placed.iter().enumerate() {
            // A component does not affect itself or its children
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

    /// Between wearable components, only inner ones are affected.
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

    /// Returns the value for the pose and direction, whether to flip it horizontally, and the pose used.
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

    /// Offset of each component, accumulated from its parents.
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
                    let frame = if same_pose { self.frame } else { 0 };
                    let (x, y) = at_frame(offset, frame).copied().unwrap_or_default();
                    (if mirrored { -x } else { x }, y)
                },
            );
            // Parents always come first
            let (px, py) = offsets[parent];
            offsets.push((px + x, py + y));
        }
        offsets
    }

    /// The drawing to show, or `None` if nothing is drawn.
    fn view(
        &self,
        pictures: &Pictures,
        owner: &Placed<'a>,
        offset: Point,
    ) -> Result<Option<Shown<'a>>, RenderError> {
        let found = self
            .pick(pictures)
            .and_then(|(picture, mirrored, same_pose)| {
                let frames = picture.frames()?;
                let drawings = owner.drawings.get(&frames.name)?;
                let index = if same_pose { self.frame } else { 0 };
                let (number, at) = frames.at_frame(index, drawings.len())?;
                let name = format!("{}/{number}", frames.name);
                Some((name, drawings.get(number)?, at, mirrored))
            });
        let Some((name, drawing, at, mirrored)) = found else {
            return Ok(None);
        };
        let (mut shade, mut cast) = (None, None);
        if self.drawn {
            let id = owner.extra.unwrap_or(&owner.node.component);
            let error = |content: &str, e| {
                RenderError::Grid(format!("`{name}.{content}.txt` of `{id}`: {e}"))
            };
            shade = drawing.shade().map_err(|e| error("shade", e))?;
            cast = drawing.cast().map_err(|e| error("cast", e))?;
        }
        Ok(Some(Shown {
            pixels: &drawing.pixels,
            shade,
            cast,
            at,
            mirror: mirrored.then_some(self.scene.view.canvas.0 as i32),
            offset,
        }))
    }
}

/// A drawing placed on the canvas.
struct Shown<'a> {
    pixels: &'a Grid,
    shade: Option<&'a Grid>,
    cast: Option<&'a Grid>,
    at: Point,
    /// Width of the canvas, if the drawing is flipped horizontally.
    mirror: Option<i32>,
    offset: Point,
}

impl Shown<'_> {
    /// Position on the canvas of a position in the grids.
    fn place(&self, (x, y): Point) -> Point {
        let x = self.at.0 + x;
        let x = self.mirror.map_or(x, |width| width - 1 - x);
        (x + self.offset.0, self.at.1 + y + self.offset.1)
    }

    /// Whether there is a pixel at a position on the canvas.
    fn contains(&self, (x, y): Point) -> bool {
        let x = x - self.offset.0;
        let x = self.mirror.map_or(x, |width| width - 1 - x);
        let point = (x - self.at.0, y - self.offset.1 - self.at.1);
        self.pixels.get(point).is_some()
    }

    fn pixels(&self, colors: &HashMap<AreaIndex, Color>) -> impl Iterator<Item = (Point, Cell)> {
        self.pixels.cells().filter_map(|(point, cell)| {
            let color = *colors.get(&AreaIndex::new(cell)?)?;
            let shade = self.shade.and_then(|shade| shade.get(point));
            let depth = shade.map_or(0, depth);
            Some((self.place(point), Cell { color, depth }))
        })
    }

    fn cast(&self) -> impl Iterator<Item = (Point, u32)> {
        let cells = self.cast.into_iter().flat_map(|cast| cast.cells());
        cells.map(|(point, cell)| (self.place(point), depth(cell)))
    }
}

fn depth(cell: u8) -> u32 {
    u32::from(cell.saturating_sub(b'0'))
}

/// Stacks the sprites, leaving the color and the depth of the shadow of each visible pixel.
fn flatten(sprites: &[Sprite], shadow: Shadow) -> HashMap<Point, Cell> {
    let mut stacked: HashMap<Point, (usize, Cell)> = HashMap::new();
    for sprite in sprites {
        if shadow == Shadow::Drawn {
            for (point, depth) in &sprite.cast {
                if let Some((owner, cell)) = stacked.get_mut(point)
                    && *owner != sprite.owner
                {
                    cell.depth += depth;
                }
            }
        }
        for (&point, &cell) in &sprite.pixels {
            let depth = match shadow {
                Shadow::Drawn => cell.depth,
                Shadow::Computed { light, depth } if in_shadow(sprites, sprite, point, light) => {
                    depth
                }
                Shadow::Computed { .. } | Shadow::Off => 0,
            };
            stacked.insert(point, (sprite.owner, Cell { depth, ..cell }));
        }
    }
    let cells = stacked.into_iter();
    cells.map(|(point, (_, cell))| (point, cell)).collect()
}

/// Whether another component in front keeps the light from the point.
fn in_shadow(sprites: &[Sprite], sprite: &Sprite, point: Point, light: (i32, i32, i32)) -> bool {
    sprites.iter().any(|other| {
        let height = other.elevation.saturating_sub(sprite.elevation);
        let shift = |v: i32| (v as f32 / light.2 as f32 * height as f32).round() as i32;
        let source = (
            point.0.saturating_add(shift(light.0)),
            point.1.saturating_add(shift(light.1)),
        );
        height > 0 && other.owner != sprite.owner && other.pixels.contains_key(&source)
    })
}

fn pixel_at(image: &mut RgbaImage, bounds: Bounds, (x, y): Point) -> Option<&mut Rgba<u8>> {
    let x = u32::try_from(x - bounds.min.0).ok()?;
    let y = u32::try_from(y - bounds.min.1).ok()?;
    image.get_pixel_mut_checked(x, y)
}

/// An ellipse centered on the feet, as wide as the root component. Empty without feet.
fn ground_shadow(sprites: &[Sprite], ground: Option<Point>) -> impl Iterator<Item = Point> {
    let root = sprites.iter().filter(|s| s.owner == 0);
    let xs = root.flat_map(|s| s.pixels.keys().map(|p| p.0));
    let (min, max) = xs.fold((i32::MAX, i32::MIN), |(a, b), x| (a.min(x), b.max(x)));
    let half = if min > max { 0 } else { (max - min + 1) / 2 };
    let height = (half / 3).max(1);
    let inside = move |x: i32, y: i32| {
        let (x, y) = (i64::from(x), i64::from(y));
        let (x, y) = (2 * x, 2 * y);
        // Widen by half a pixel so that single pixels do not stick out at the ends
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
