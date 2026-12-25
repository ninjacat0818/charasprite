//! State and operations of the dress-up screen. Does not depend on Bevy.

use std::{path::Path, sync::Arc};

use charasprite::{
    Character, EditError, Library, NodePath, Project, RenderError, SaveError,
    format::{Color, Component, Count, DataId, Direction, Display, Kind, Node, Rig, Shadow, Slot},
    image::{RgbaImage, imageops},
};

/// The selected slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub parent: NodePath,
    pub slot: String,
}

/// A row in the list of slots.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub place: Place,
    pub depth: usize,
    /// Names of the attached components.
    pub worn: Vec<String>,
}

/// A component that can be attached to the slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub component: DataId,
    /// Its index, if it is already attached.
    pub worn: Option<NodePath>,
    /// What happens when it is chosen, or why it cannot be.
    pub note: Option<String>,
    pub allowed: bool,
}

/// A color that can be chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorChoice {
    pub label: String,
    pub target: ColorTarget,
    pub options: Vec<Swatch>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ColorTarget {
    /// A color shared by the whole character, such as skin.
    Shared(String),
    Part(NodePath, String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    pub color: Color,
    pub selected: bool,
}

/// Colors offered in addition to the ones already used.
const SWATCHES: [u32; 20] = [
    0x34262E, 0x4A4E5C, 0x8E96A8, 0xF7EEDA, 0x4A1B22, 0xB34F5C, 0xE08F9A, 0xD98A3D, 0xF2C94C,
    0x24502F, 0x5B9A55, 0xA6CF8A, 0x1C2748, 0x4A6BA8, 0x7698D0, 0x4B2F6B, 0x8B66B8, 0x54301F,
    0x8A6036, 0xF0B090,
];

/// Direction and depth used for [`Shadow::Computed`].
pub const SHADOWS: [(&str, Shadow); 3] = [
    ("Drawn", Shadow::Drawn),
    (
        "Computed",
        Shadow::Computed {
            light: (-1, -1, 2),
            depth: 1,
        },
    ),
    ("Off", Shadow::Off),
];

/// The art to show, with the ground shadow under it.
#[derive(Debug, Clone)]
pub struct Preview {
    pub frames: Vec<RgbaImage>,
    /// Duration of one frame.
    pub frame_ms: u32,
    /// Top-left corner of the view's canvas within the image.
    pub origin: (i32, i32),
    pub canvas: (u32, u32),
    pub size: (u32, u32),
}

struct Entry {
    name: String,
    character: Character,
    /// The state when loaded or last saved.
    original: Character,
}

impl Entry {
    fn is_changed(&self) -> bool {
        self.character.to_look() != self.original.to_look()
    }
}

pub struct Wardrobe {
    project: Project,
    library: Arc<Library>,
    entries: Vec<Entry>,
    current: usize,
    view: Option<DataId>,
    pose: String,
    direction: Direction,
    pub shadow: Shadow,
    selected: Option<Place>,
    /// The name being typed for a new look.
    pub naming: Option<String>,
    /// The result of the last operation.
    pub message: String,
}

impl Wardrobe {
    /// Loads the project in the folder. Each look of its characters is an entry.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let project = Project::load(dir).map_err(|e| format!("`{}`: {e}", dir.display()))?;
        let library = project.library().clone();
        let excluded = library.excluded().values().flatten();
        let mut problems: Vec<String> = excluded.map(|p| format!("excluded: {p}")).collect();
        problems.extend(project.problems().iter().map(ToString::to_string));
        let mut entries = Vec::new();
        for (name, look) in project.looks() {
            match project.wear(look.clone()) {
                Ok(character) => entries.push(Entry {
                    name: name.clone(),
                    original: character.clone(),
                    character,
                }),
                Err(found) => problems.extend(found.iter().map(|p| format!("{name}: {p}"))),
            }
        }
        if entries.is_empty() {
            problems.insert(
                0,
                format!(
                    "there are no looks (`*.chara-look.yaml`) in `{}`",
                    dir.display()
                ),
            );
            return Err(problems.join("\n"));
        }
        let mut wardrobe = Wardrobe {
            project,
            library,
            entries,
            current: 0,
            view: None,
            pose: String::new(),
            direction: Direction::Down,
            shadow: Shadow::Drawn,
            selected: None,
            naming: None,
            message: problems.join("\n"),
        };
        wardrobe.settle();
        Ok(wardrobe)
    }

    /// The names of the looks, and whether each has changes that are not saved.
    pub fn names(&self) -> impl Iterator<Item = (&str, bool)> {
        let entries = self.entries.iter();
        entries.map(|entry| (entry.name.as_str(), entry.is_changed()))
    }

    pub fn current(&self) -> usize {
        self.current
    }

    pub fn choose(&mut self, index: usize) {
        if index < self.entries.len() {
            self.current = index;
            self.naming = None;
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
        self.entries[self.current].is_changed()
    }

    /// Whether saving loses the comments in the file.
    pub fn loses_comments(&self) -> bool {
        self.project.has_comments(&self.entries[self.current].name)
    }

    /// Writes the current look over its file.
    pub fn save(&mut self) {
        let entry = &mut self.entries[self.current];
        let result = self
            .project
            .save_look(&entry.name, entry.character.to_look());
        self.message = match result {
            Ok(()) => {
                entry.original = entry.character.clone();
                format!("Saved {}", entry.name)
            }
            Err(error @ SaveError::Changed(_)) => {
                format!(
                    "Not saved: {error}. Save it as a new look, or restart to read the file again"
                )
            }
            Err(error) => format!("Not saved: {error}"),
        };
    }

    /// Starts typing the name of a new look, with a name that is not used yet.
    pub fn start_naming(&mut self) {
        let character = &self.character().look().character;
        let mut names = (2..).map(|number| format!("{character}-{number}"));
        self.naming = names.find(|name| !self.project.looks().contains_key(name));
        self.message.clear();
    }

    pub fn cancel_naming(&mut self) {
        self.naming = None;
        self.message.clear();
    }

    /// Saves the current state as a new look and chooses it. The look it was made from returns to its
    /// saved state.
    pub fn save_as_new(&mut self) {
        let Some(name) = self.naming.clone() else {
            return;
        };
        let name = name.trim().to_owned();
        let character = self.character().clone();
        if let Err(error) = self.project.add_look(&name, character.to_look()) {
            self.message = format!("Not saved: {error}");
            return;
        }
        let entry = &mut self.entries[self.current];
        entry.character = entry.original.clone();
        let index = self.entries.partition_point(|entry| entry.name < name);
        self.message = format!("Saved {name}");
        self.entries.insert(
            index,
            Entry {
                name,
                original: character.clone(),
                character,
            },
        );
        self.current = index;
        self.naming = None;
        self.settle();
    }

    /// Returns to the state when loaded or last saved.
    pub fn reset(&mut self) {
        let entry = &mut self.entries[self.current];
        entry.character = entry.original.clone();
        self.message = "Reset to the saved state".to_owned();
        self.settle();
    }

    fn rig(&self) -> &Rig {
        let id = self.character().rig();
        self.library.rig(id).expect("the character is valid")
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

    /// Corrects selections and display settings that no longer fit the current character.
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
            // Preselect the slot of the root that has the most components
            let top = rows.iter().filter(|row| row.depth == 0);
            let row = top.rev().max_by_key(|row| row.worn.len());
            self.selected = row.map(|row| row.place.clone());
        }
    }

    pub fn views(&self) -> Vec<DataId> {
        self.library.views_of(self.character().rig())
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

    /// Lists the slots that have components or accept them, in tree order.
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

    /// Components that the character can use, of the kinds that the slot accepts.
    fn accepted<'a>(&'a self, slot: &'a Slot) -> impl Iterator<Item = (DataId, &'a Component)> {
        let usable = self.character().usable();
        usable.filter(|(_, component)| slot.accepts.contains(&component.kind))
    }

    /// Components that can be attached to the selected slot.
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
                    candidate.note = Some("required".to_owned());
                    candidate.allowed = false;
                }
            } else {
                // Actually attach it to see what happens
                let mut trial = self.character().clone();
                match put_on(&mut trial, place, slot, &candidate.component) {
                    Ok(removed) => {
                        if !removed.is_empty() {
                            candidate.note = Some(format!("replaces {}", removed.join(", ")));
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

    /// Why `component` cannot be drawn in the current view, if so.
    fn undrawable(&self, character: &Character, component: &DataId) -> Option<String> {
        let report = character.check_view(self.view.as_ref()?)?;
        let mut undrawable = report.undrawable.iter();
        let found = undrawable.find(|u| u.component == *component)?;
        Some(found.reason.to_string())
    }

    /// Detaches the component from the selected slot if it is attached, and attaches it otherwise.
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
            result.map(|_| format!("Detached {name}"))
        } else if let Some(slot) = self.slot_at(&place).cloned() {
            let result = put_on(self.character_mut(), &place, &slot, component);
            result.map(|removed| {
                if removed.is_empty() {
                    format!("Attached {name}")
                } else {
                    format!("Attached {name} and detached {}", removed.join(", "))
                }
            })
        } else {
            return;
        };
        self.message = result.unwrap_or_else(|e| e.to_string());
        self.settle();
    }

    /// Shared colors and the colors of the components in the selected slot.
    pub fn colors(&self) -> Vec<ColorChoice> {
        let mut choices = Vec::new();
        let character = self.character();
        for (name, default) in &self.rig().shared_colors {
            if character.def().colors.contains_key(name) {
                continue;
            }
            let current = character.shared_color(name).unwrap_or(*default);
            choices.push(ColorChoice {
                label: format!("{name} (shared)"),
                target: ColorTarget::Shared(name.clone()),
                options: swatches(*default, current),
            });
        }
        let Some(place) = &self.selected else {
            return choices;
        };
        for (index, node) in self.worn_at(place).iter().enumerate() {
            let Some(component) = self.library.component(&node.component) else {
                continue;
            };
            for area in component.areas.values() {
                let (Some(default), Some(current)) = (area.color, character.area_color(node, area))
                else {
                    continue;
                };
                let path = place.parent.child(&place.slot, index);
                choices.push(ColorChoice {
                    label: format!("{} / {}", component.id, area.name),
                    target: ColorTarget::Part(path, area.name.clone()),
                    options: swatches(default, current),
                });
            }
        }
        choices
    }

    pub fn set_color(&mut self, target: &ColorTarget, color: Color) {
        let character = self.character_mut();
        let result = match target {
            ColorTarget::Shared(name) => character.set_shared_color(name, color),
            ColorTarget::Part(path, name) => character.set_color(path, name, color),
        };
        self.message = match result {
            Ok(()) => format!("Changed the color to {color}"),
            Err(error) => error.to_string(),
        };
    }

    /// Draws one cycle of the playback with the current settings, or returns why they cannot be drawn.
    pub fn preview(&self) -> Result<Preview, String> {
        let view_id = self.view.as_ref().ok_or("this rig has no view")?;
        let view = self
            .library
            .view(view_id)
            .ok_or("the view does not exist")?;
        let text = |e: RenderError| match e {
            RenderError::Undrawable(list) => {
                let lines: Vec<_> = list.iter().map(ToString::to_string).collect();
                lines.join("\n")
            }
            e => e.to_string(),
        };
        let character = self.character();
        let bounds = character
            .bounds(view_id, &[&self.pose], &[self.direction])
            .map_err(text)?;
        let mut display = Display {
            view: view_id.clone(),
            pose: self.pose.clone(),
            direction: self.direction,
            time_ms: 0,
            shadow: self.shadow,
        };
        let first = character.render(&display, Some(bounds)).map_err(text)?;
        let pose = &view.poses[&first.pose];
        let frame_ms = pose.frame_ms.unwrap_or(1000).max(1);
        let mut frames = Vec::new();
        for step in 0..pose.cycle() {
            display.time_ms = u64::from(step) * u64::from(frame_ms);
            let shot = character.render(&display, Some(bounds)).map_err(text)?;
            let mut image = shot.shadow;
            imageops::overlay(&mut image, &shot.image, 0, 0);
            frames.push(image);
        }
        Ok(Preview {
            frames,
            frame_ms,
            origin: (-bounds.min.0, -bounds.min.1),
            canvas: view.canvas,
            size: bounds.size(),
        })
    }
}

/// The default and the current color, followed by [`SWATCHES`].
fn swatches(default: Color, current: Color) -> Vec<Swatch> {
    let presets = SWATCHES.map(|rgb| {
        let [_, r, g, b] = rgb.to_be_bytes();
        Color([r, g, b])
    });
    let mut found: Vec<Swatch> = Vec::new();
    for color in [default, current].into_iter().chain(presets) {
        if !found.iter().any(|swatch| swatch.color == color) {
            found.push(Swatch {
                color,
                selected: color == current,
            });
        }
    }
    found
}

fn name_of(node: &Node) -> String {
    node.component.name().to_owned()
}

/// Attaches the component and returns the names of what it replaced. Changes nothing on failure.
fn put_on(
    character: &mut Character,
    place: &Place,
    slot: &Slot,
    id: &DataId,
) -> Result<Vec<String>, EditError> {
    let mut next = character.clone();
    let mut removed = Vec::new();
    let parent = next.get(&place.parent);
    let old = parent.and_then(|node| node.slots.get(&place.slot)?.first());
    match old.map(|node| node.component.clone()) {
        Some(old) if slot.count != Count::Many => {
            let path = place.parent.child(&place.slot, 0);
            // Keep the children and colors if the kind is the same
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

    /// `examples` with the look of `hero` selected.
    fn hero() -> Wardrobe {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        select_hero(Path::new(dir))
    }

    fn select_hero(dir: &Path) -> Wardrobe {
        let mut wardrobe = Wardrobe::load(dir).unwrap();
        assert_eq!(wardrobe.message, "");
        let index = wardrobe.names().position(|(name, _)| name == "hero-normal");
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
    fn offers_only_what_the_character_can_use() {
        let mut wardrobe = hero();
        select(&mut wardrobe, "outfit");
        let names = |wardrobe: &Wardrobe| -> Vec<_> {
            let candidates = wardrobe.candidates().into_iter();
            candidates.map(|c| c.component.name().to_owned()).collect()
        };
        assert!(!names(&wardrobe).contains(&"coat".to_owned()));
        let cat = wardrobe
            .names()
            .position(|(name, _)| name == "winter-cat-normal");
        wardrobe.choose(cat.unwrap());
        select(&mut wardrobe, "outfit");
        assert!(names(&wardrobe).contains(&"coat".to_owned()));
        // The colors fixed by the character
        let mut colors = wardrobe.colors().into_iter();
        assert!(!colors.any(|c| c.target == ColorTarget::Shared("skin".to_owned())));
    }

    #[test]
    fn saves_over_a_look_and_as_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let examples = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        copy(Path::new(examples), dir.path());
        let mut wardrobe = select_hero(dir.path());
        let put_on_cap = |wardrobe: &mut Wardrobe| {
            select(wardrobe, "headwear");
            let cap = candidate(wardrobe, "cap").component;
            wardrobe.toggle(&cap);
        };
        put_on_cap(&mut wardrobe);
        let worn = wardrobe.character().to_look();

        wardrobe.start_naming();
        assert_eq!(wardrobe.naming.as_deref(), Some("hero-2"));
        // A name in use changes nothing, and can be corrected
        wardrobe.naming = Some("hero-normal".to_owned());
        wardrobe.save_as_new();
        assert!(wardrobe.message.contains("already exists"));
        assert!(wardrobe.is_changed() && wardrobe.naming.is_some());
        wardrobe.naming = Some(" hero-cap ".to_owned());
        wardrobe.save_as_new();
        assert_eq!(wardrobe.message, "Saved hero-cap");
        let names: Vec<_> = wardrobe.names().collect();
        assert_eq!(names[wardrobe.current()], ("hero-cap", false));
        assert!(names.is_sorted() && names.iter().all(|(_, changed)| !changed));
        assert_eq!(wardrobe.character().to_look(), worn);

        // The original has not changed until it is saved itself
        let normal = names.iter().position(|(name, _)| *name == "hero-normal");
        wardrobe.choose(normal.unwrap());
        assert_ne!(wardrobe.character().to_look(), worn);
        put_on_cap(&mut wardrobe);
        assert!(wardrobe.is_changed() && wardrobe.loses_comments());
        wardrobe.save();
        assert_eq!(wardrobe.message, "Saved hero-normal");
        assert!(!wardrobe.is_changed() && !wardrobe.loses_comments());
        assert_eq!(select_hero(dir.path()).character().to_look(), worn);
    }

    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let to = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy(&entry.path(), &to);
            } else {
                std::fs::copy(entry.path(), to).unwrap();
            }
        }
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
            wardrobe.set_color(&choice.target, other.color);
            assert_ne!(wardrobe.preview().unwrap().frames, before);
            let options = wardrobe.colors().swap_remove(index).options;
            assert!(options.contains(&Swatch {
                selected: true,
                ..*other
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
