//! 着せ替え画面の状態と操作。bevyには依存しない。

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use charasprite::{
    Character, EditError, Library, NodePath, RenderError,
    format::{
        self, CharacterDef, Color, Component, Count, DataId, Direction, Display, Kind, Light, Node,
        Rig, Scope, Slot,
    },
    image::{RgbaImage, imageops},
};

/// 選んでいるスロット。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub parent: NodePath,
    pub slot: String,
}

/// スロットの一覧の1行。
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub place: Place,
    pub depth: usize,
    /// 付いている部品の名前。
    pub worn: Vec<String>,
}

/// スロットに付けられる部品。
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub component: DataId,
    /// すでに付いていれば、その位置。
    pub worn: Option<NodePath>,
    /// 選んだときに起きることや、選べない理由。
    pub note: Option<String>,
    pub allowed: bool,
}

/// 色を選べるところ。
#[derive(Debug, Clone, PartialEq)]
pub struct ColorChoice {
    pub label: String,
    pub target: ColorTarget,
    pub options: Vec<Swatch>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColorTarget {
    /// 肌など、全体の色。
    Shared(String),
    Part(NodePath, String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Swatch {
    pub palette: DataId,
    pub color: Color,
    pub selected: bool,
}

/// 表示する絵。接地影を下に重ねてある。
#[derive(Debug, Clone)]
pub struct Preview {
    pub frames: Vec<RgbaImage>,
    /// 1コマの長さ。
    pub frame_ms: u32,
    /// 画像の中での、ビューのキャンバスの左上。
    pub origin: (i32, i32),
    pub canvas: (u32, u32),
    pub size: (u32, u32),
}

struct Entry {
    name: String,
    character: Character,
    /// 読み込んだときの状態。
    original: Character,
}

pub struct Wardrobe {
    library: Arc<Library>,
    entries: Vec<Entry>,
    current: usize,
    view: Option<DataId>,
    pose: String,
    direction: Direction,
    pub light: bool,
    selected: Option<Place>,
    /// 直前の操作の結果。
    pub message: String,
}

impl Wardrobe {
    /// フォルダの中の `*.ron` をキャラクターとして、`packages/` を素材として読む。
    pub fn load(dir: &Path) -> Result<Self, String> {
        let library = Library::load(dir.join("packages")).map_err(|e| e.to_string())?;
        let library = Arc::new(library);
        let mut problems: Vec<String> = library
            .excluded()
            .values()
            .flatten()
            .map(|p| format!("除外: {p}"))
            .collect();
        let read = |e: std::io::Error| format!("`{}` を読めません: {e}", dir.display());
        let mut paths: Vec<PathBuf> = fs::read_dir(dir)
            .and_then(|entries| entries.map(|e| Ok(e?.path())).collect())
            .map_err(read)?;
        paths.retain(|path| path.extension().is_some_and(|e| e == "ron"));
        paths.sort();
        let mut entries = Vec::new();
        for path in paths {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            match open(&library, &path) {
                Ok(character) => entries.push(Entry {
                    name: name.into_owned(),
                    original: character.clone(),
                    character,
                }),
                Err(error) => problems.push(format!("{name}: {error}")),
            }
        }
        if entries.is_empty() {
            problems.insert(0, format!("`{}` にキャラクターがありません", dir.display()));
            return Err(problems.join("\n"));
        }
        let mut wardrobe = Wardrobe {
            library,
            entries,
            current: 0,
            view: None,
            pose: String::new(),
            direction: Direction::Down,
            light: true,
            selected: None,
            message: problems.join("\n"),
        };
        wardrobe.settle();
        Ok(wardrobe)
    }

    pub fn names(&self) -> impl Iterator<Item = (&str, bool)> {
        let current = self.current;
        let names = self.entries.iter().enumerate();
        names.map(move |(i, entry)| (entry.name.as_str(), i == current))
    }

    pub fn choose(&mut self, index: usize) {
        if index < self.entries.len() {
            self.current = index;
            self.message.clear();
            self.settle();
        }
    }

    pub fn character(&self) -> &Character {
        &self.entries[self.current].character
    }

    fn character_mut(&mut self) -> &mut Character {
        &mut self.entries[self.current].character
    }

    pub fn is_changed(&self) -> bool {
        let entry = &self.entries[self.current];
        entry.character.to_def() != entry.original.to_def()
    }

    /// 読み込んだときの状態に戻す。
    pub fn reset(&mut self) {
        let entry = &mut self.entries[self.current];
        entry.character = entry.original.clone();
        self.message = "読み込んだときの状態に戻しました".to_owned();
        self.settle();
    }

    fn rig(&self) -> &Rig {
        let id = &self.character().def().rig;
        self.library.rig(id).expect("検証済みのキャラクター")
    }

    fn kind_at(&self, path: &NodePath) -> Option<&Kind> {
        let node = self.character().get(path)?;
        let component = self.library.component(&node.component)?;
        self.rig().kinds.get(&component.kind)
    }

    fn slot_at(&self, place: &Place) -> Option<&Slot> {
        self.kind_at(&place.parent)?.slots.get(&place.slot)
    }

    fn worn_at(&self, place: &Place) -> &[Node] {
        let parent = self.character().get(&place.parent);
        parent
            .and_then(|node| node.slots.get(&place.slot))
            .map_or(&[], Vec::as_slice)
    }

    /// 選択や表示の指定が今のキャラクターに合わなくなっていたら、合うものに直す。
    fn settle(&mut self) {
        let views = self.views();
        if !self.view.as_ref().is_some_and(|view| views.contains(view)) {
            self.view = views.into_iter().next();
        }
        if !self.rig().poses.contains_key(&self.pose) {
            self.pose = self.rig().default_pose.clone();
        }
        let directions = self.directions();
        if !directions.contains(&self.direction)
            && let Some(first) = directions.first()
        {
            self.direction = *first;
        }
        let rows = self.rows();
        let valid = |place: &Place| rows.iter().any(|row| row.place == *place);
        if !self.selected.as_ref().is_some_and(valid) {
            // 根に付くもののうち、最もたくさん付いているスロットを選んでおく
            let top = rows.iter().filter(|row| row.depth == 0);
            let row = top.rev().max_by_key(|row| row.worn.len());
            self.selected = row.map(|row| row.place.clone());
        }
    }

    pub fn views(&self) -> Vec<DataId> {
        self.library.views_of(&self.character().def().rig)
    }

    pub fn view(&self) -> Option<&DataId> {
        self.view.as_ref()
    }

    pub fn set_view(&mut self, view: DataId) {
        self.view = Some(view);
        self.settle();
    }

    pub fn poses(&self) -> Vec<String> {
        self.rig().poses.keys().cloned().collect()
    }

    pub fn pose(&self) -> &str {
        &self.pose
    }

    pub fn set_pose(&mut self, pose: String) {
        self.pose = pose;
        self.settle();
    }

    pub fn directions(&self) -> Vec<Direction> {
        let view = self.view.as_ref().and_then(|view| self.library.view(view));
        view.map_or_else(Vec::new, |view| view.directions.keys().copied().collect())
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    pub fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
        self.settle();
    }

    pub fn selected(&self) -> Option<&Place> {
        self.selected.as_ref()
    }

    pub fn select(&mut self, place: Place) {
        self.selected = Some(place);
        self.message.clear();
        self.settle();
    }

    /// 部品が付いているか、付けられるスロットを、木の順に並べる。
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.add_rows(&NodePath::root(), 0, &mut rows);
        rows
    }

    fn add_rows(&self, parent: &NodePath, depth: usize, rows: &mut Vec<Row>) {
        let Some(kind) = self.kind_at(parent) else {
            return;
        };
        for (slot, def) in &kind.slots {
            let place = Place {
                parent: parent.clone(),
                slot: slot.clone(),
            };
            let worn = self.worn_at(&place);
            if worn.is_empty() && self.accepted(def).next().is_none() {
                continue;
            }
            rows.push(Row {
                worn: worn.iter().map(name_of).collect(),
                place,
                depth,
            });
            for index in 0..worn.len() {
                self.add_rows(&parent.child(slot, index), depth + 1, rows);
            }
        }
    }

    /// スロットが受け入れる種類の部品。
    fn accepted<'a>(&'a self, slot: &'a Slot) -> impl Iterator<Item = (DataId, &'a Component)> {
        let rig = &self.character().def().rig;
        self.library.packages().iter().flat_map(move |(id, data)| {
            data.components
                .values()
                .filter(move |c| c.rig == *rig && slot.accepts.contains(&c.kind))
                .filter_map(move |c| Some((id.data(&c.id)?, c)))
        })
    }

    /// 選んでいるスロットに付けられる部品。
    pub fn candidates(&self) -> Vec<Candidate> {
        let Some(place) = &self.selected else {
            return Vec::new();
        };
        let Some(slot) = self.slot_at(place) else {
            return Vec::new();
        };
        let worn = self.worn_at(place);
        let mut found = Vec::new();
        for (id, _) in self.accepted(slot) {
            let index = worn.iter().position(|node| node.component == id);
            let mut candidate = Candidate {
                worn: index.map(|i| place.parent.child(&place.slot, i)),
                component: id,
                note: None,
                allowed: true,
            };
            if candidate.worn.is_some() {
                if slot.count == Count::One {
                    candidate.note = Some("必須".to_owned());
                    candidate.allowed = false;
                }
            } else {
                // 実際に付けてみて、何が起きるかを確かめる
                let mut trial = self.character().clone();
                match put_on(&self.library, &mut trial, place, slot, &candidate.component) {
                    Ok(removed) => {
                        if !removed.is_empty() {
                            candidate.note = Some(format!("{} と交換", removed.join("、")));
                        }
                        if let Some(reason) = self.undrawable(&trial, &candidate.component) {
                            candidate.note = Some(reason);
                            candidate.allowed = false;
                        }
                    }
                    Err(error) => {
                        candidate.note = Some(error.to_string());
                        candidate.allowed = false;
                    }
                }
            }
            found.push(candidate);
        }
        found
    }

    /// 今のビューで `component` を描けなければ、その理由。
    fn undrawable(&self, character: &Character, component: &DataId) -> Option<String> {
        let report = character.check_view(self.view.as_ref()?)?;
        let mut undrawable = report.undrawable.iter();
        let found = undrawable.find(|u| u.component == *component)?;
        Some(found.reason.to_string())
    }

    /// 選んでいるスロットの部品を、付いていれば外し、付いていなければ付ける。
    pub fn toggle(&mut self, component: &DataId) {
        let Some(place) = self.selected.clone() else {
            return;
        };
        let worn = self.worn_at(&place);
        let index = worn.iter().position(|node| node.component == *component);
        let name = component.name();
        let result = if let Some(index) = index {
            let path = place.parent.child(&place.slot, index);
            let result = self.character_mut().detach(&path);
            result.map(|_| format!("{name} を外しました"))
        } else if let Some(slot) = self.slot_at(&place).cloned() {
            let library = self.library.clone();
            let result = put_on(&library, self.character_mut(), &place, &slot, component);
            result.map(|removed| {
                if removed.is_empty() {
                    format!("{name} を付けました")
                } else {
                    format!("{name} を付け、{} を外しました", removed.join("、"))
                }
            })
        } else {
            return;
        };
        self.message = result.unwrap_or_else(|e| e.to_string());
        self.settle();
    }

    /// 全体の色と、選んでいるスロットの部品の色。
    pub fn colors(&self) -> Vec<ColorChoice> {
        let mut choices = Vec::new();
        let def = self.character().def();
        for (group, palette) in &def.colors {
            choices.push(ColorChoice {
                label: format!("{group}(全体)"),
                target: ColorTarget::Shared(group.clone()),
                options: self.swatches(group, palette),
            });
        }
        let Some(place) = &self.selected else {
            return choices;
        };
        for (index, node) in self.worn_at(place).iter().enumerate() {
            let Some(component) = self.library.component(&node.component) else {
                continue;
            };
            for (name, slot) in &component.colors {
                let scope = self.rig().color_groups.get(&slot.group).map(|g| g.scope);
                if scope != Some(Scope::Component) {
                    continue;
                }
                let path = place.parent.child(&place.slot, index);
                let current = node.colors.get(name).unwrap_or(&slot.base);
                choices.push(ColorChoice {
                    label: format!("{} / {name}", component.id),
                    target: ColorTarget::Part(path, name.clone()),
                    options: self.swatches(&slot.group, current),
                });
            }
        }
        choices
    }

    fn swatches(&self, group: &str, current: &DataId) -> Vec<Swatch> {
        let rig = &self.character().def().rig;
        let packages = self.library.packages().iter();
        packages
            .flat_map(|(id, data)| data.palettes.values().map(move |p| (id, p)))
            .filter(|(_, palette)| palette.rig == *rig && palette.group == group)
            .filter_map(|(id, palette)| {
                let palette_id = id.data(&palette.id)?;
                Some(Swatch {
                    selected: palette_id == *current,
                    palette: palette_id,
                    // 代表の色。絵で最も広く使われる、明るい方から2番目を見せる
                    color: *palette.colors.iter().rev().take(2).next_back()?,
                })
            })
            .collect()
    }

    pub fn set_color(&mut self, target: &ColorTarget, palette: DataId) {
        let name = palette.name().to_owned();
        let character = self.character_mut();
        let result = match target {
            ColorTarget::Shared(group) => character.set_shared_color(group, palette),
            ColorTarget::Part(path, color) => character.set_color(path, color, palette),
        };
        self.message = match result {
            Ok(()) => format!("色を {name} にしました"),
            Err(error) => error.to_string(),
        };
    }

    /// 今の指定で全フレームを描く。描けなければ、その理由を返す。
    pub fn preview(&self) -> Result<Preview, String> {
        let view_id = self.view.as_ref().ok_or("この骨組みのビューがありません")?;
        let view = self.library.view(view_id).ok_or("ビューがありません")?;
        let text = |e: RenderError| match e {
            RenderError::Undrawable(list) => {
                let lines: Vec<_> = list.iter().map(ToString::to_string).collect();
                lines.join("\n")
            }
            e => e.to_string(),
        };
        let character = self.character();
        let area = character
            .area(view_id, &[&self.pose], &[self.direction])
            .map_err(text)?;
        let mut display = Display {
            view: view_id.clone(),
            pose: self.pose.clone(),
            direction: self.direction,
            time_ms: 0,
            light: self.light.then_some(Light {
                direction: (-1, -1, 2),
                shadow_steps: 1,
            }),
        };
        let first = character.render(&display, Some(area)).map_err(text)?;
        let pose = &view.poses[&first.pose];
        let frame_ms = pose.frame_ms.unwrap_or(1000).max(1);
        let mut frames = Vec::new();
        for frame in 0..pose.frames {
            display.time_ms = u64::from(frame) * u64::from(frame_ms);
            let shot = character.render(&display, Some(area)).map_err(text)?;
            let mut image = shot.shadow;
            imageops::overlay(&mut image, &shot.image, 0, 0);
            frames.push(image);
        }
        Ok(Preview {
            frames,
            frame_ms,
            origin: (-area.min.0, -area.min.1),
            canvas: view.canvas,
            size: area.size(),
        })
    }
}

fn name_of(node: &Node) -> String {
    node.component.name().to_owned()
}

fn open(library: &Arc<Library>, path: &Path) -> Result<Character, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let def: CharacterDef = format::from_str(&text).map_err(|e| e.to_string())?;
    Character::new(library.clone(), def).map_err(|problems| {
        let lines: Vec<_> = problems.iter().map(ToString::to_string).collect();
        lines.join("\n")
    })
}

/// 部品を付け、代わりに外したものの名前を返す。失敗したら何も変えない。
fn put_on(
    library: &Library,
    character: &mut Character,
    place: &Place,
    slot: &Slot,
    id: &DataId,
) -> Result<Vec<String>, EditError> {
    let mut next = character.clone();
    let mut removed = Vec::new();
    // まだ決まっていない全体の色は、絵を描いた色にしておく
    if let Some(component) = library.component(id)
        && let Some(rig) = library.rig(&component.rig)
    {
        for color in component.colors.values() {
            let scope = rig.color_groups.get(&color.group).map(|g| g.scope);
            if scope == Some(Scope::Character) && !next.def().colors.contains_key(&color.group) {
                next.set_shared_color(&color.group, color.base.clone())?;
            }
        }
    }
    let parent = next.get(&place.parent);
    let old = parent.and_then(|node| node.slots.get(&place.slot)?.first());
    match old.map(|node| node.component.clone()) {
        Some(old) if slot.count != Count::Many => {
            let path = place.parent.child(&place.slot, 0);
            // 同じ種類なら、子と色を引き継ぐ
            match next.replace(&path, id.clone()) {
                Err(EditError::OtherKind) => {
                    next.detach(&path)?;
                    next.attach(&place.parent, &place.slot, Node::new(id.clone()))?;
                }
                result => result?,
            }
            removed.push(old.name().to_owned());
        }
        _ => {
            let node = Node::new(id.clone());
            let (_, taken) = next.wear(&place.parent, &place.slot, node)?;
            removed.extend(taken.iter().map(name_of));
        }
    }
    *character = next;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `examples` の `hero` を選んだ状態。
    fn hero() -> Wardrobe {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        let mut wardrobe = Wardrobe::load(Path::new(dir)).unwrap();
        assert_eq!(wardrobe.message, "");
        let index = wardrobe.names().position(|(name, _)| name == "hero");
        wardrobe.choose(index.unwrap());
        wardrobe
    }

    fn select(wardrobe: &mut Wardrobe, slot: &str) {
        let rows = wardrobe.rows();
        let row = rows.iter().find(|row| row.place.slot == slot).unwrap();
        wardrobe.select(row.place.clone());
    }

    fn candidate(wardrobe: &Wardrobe, name: &str) -> Candidate {
        let mut candidates = wardrobe.candidates().into_iter();
        candidates.find(|c| c.component.name() == name).unwrap()
    }

    #[test]
    fn toggles_a_component_and_resets() {
        let mut wardrobe = hero();
        let before = wardrobe.preview().unwrap();
        select(&mut wardrobe, "headwear");
        let cap = candidate(&wardrobe, "cap");
        assert!(cap.allowed && cap.worn.is_none());
        wardrobe.toggle(&cap.component);
        assert!(candidate(&wardrobe, "cap").worn.is_some());
        assert_ne!(wardrobe.preview().unwrap().frames, before.frames);
        wardrobe.toggle(&cap.component);
        assert!(candidate(&wardrobe, "cap").worn.is_none());
        assert_eq!(wardrobe.preview().unwrap().frames, before.frames);
        wardrobe.toggle(&cap.component);
        assert!(wardrobe.is_changed());
        wardrobe.reset();
        assert!(!wardrobe.is_changed());
    }

    #[test]
    fn required_component_cannot_be_removed() {
        let mut wardrobe = hero();
        select(&mut wardrobe, "head");
        let head = candidate(&wardrobe, "head-a");
        assert!(!head.allowed);
        wardrobe.toggle(&head.component);
        assert!(candidate(&wardrobe, "head-a").worn.is_some());
        assert!(!wardrobe.is_changed());
    }

    #[test]
    fn every_offered_component_can_be_worn_and_drawn() {
        let mut wardrobe = hero();
        for row in wardrobe.rows() {
            wardrobe.reset();
            wardrobe.select(row.place);
            for offered in wardrobe.candidates() {
                if offered.allowed && offered.worn.is_none() {
                    wardrobe.toggle(&offered.component);
                    let worn = candidate(&wardrobe, offered.component.name());
                    assert!(worn.worn.is_some(), "{}", wardrobe.message);
                    wardrobe.preview().unwrap();
                    wardrobe.reset();
                }
            }
        }
    }

    #[test]
    fn changes_colors() {
        let mut wardrobe = hero();
        select(&mut wardrobe, "hair");
        let labels: Vec<_> = wardrobe.colors().into_iter().map(|c| c.label).collect();
        for index in 0..labels.len() {
            let choice = wardrobe.colors().swap_remove(index);
            assert_eq!(choice.options.iter().filter(|s| s.selected).count(), 1);
            let Some(other) = choice.options.iter().find(|s| !s.selected) else {
                continue;
            };
            let before = wardrobe.preview().unwrap().frames;
            wardrobe.set_color(&choice.target, other.palette.clone());
            assert_ne!(wardrobe.preview().unwrap().frames, before);
            let options = wardrobe.colors().swap_remove(index).options;
            assert!(options.contains(&Swatch {
                selected: true,
                ..other.clone()
            }));
        }
    }

    #[test]
    fn draws_every_pose_and_direction() {
        let mut wardrobe = hero();
        for pose in wardrobe.poses() {
            for direction in wardrobe.directions() {
                wardrobe.set_pose(pose.clone());
                wardrobe.set_direction(direction);
                assert!(!wardrobe.preview().unwrap().frames.is_empty());
            }
        }
    }
}
