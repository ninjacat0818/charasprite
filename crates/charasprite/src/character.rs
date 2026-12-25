use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use charasprite_format::{
    Area, CharacterDef, Color, Component, Count, DataId, FORMAT, Kind, Look, Map, Node, PackageId,
    References, Rig, Usable, Version,
};

use crate::{Library, NodePath, library::found_text, limits};

/// The packages that a project uses and the minimum versions required.
pub type Dependencies = Map<PackageId, Version>;

/// Why a look cannot be worn by a character.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CharacterProblem {
    #[error("format version {0} is not supported")]
    Format(u32),
    #[error("package `{id}` {required} is required, but {}", found_text(found))]
    Package {
        id: PackageId,
        required: Version,
        /// Versions available instead.
        found: Vec<Version>,
    },
    #[error("`dependencies` in `charasprite.yaml` has no `{}`", .0.folder())]
    Unlisted(PackageId),
    #[error("character `{0}` does not exist")]
    UnknownCharacter(String),
    #[error("`components` of the character is empty")]
    NoComponents,
    #[error("{path}: `{id}` is not in `components` of the character")]
    NotUsable { path: NodePath, id: DataId },
    #[error("shared color `{name}` is fixed by the character")]
    FixedColor { name: String },
    #[error("`{id}` does not exist (package `{}`)", .id.package())]
    Missing { id: DataId },
    #[error("{path}: `{id}` belongs to another rig")]
    OtherRig { path: NodePath, id: DataId },
    #[error("the root must be of kind `{expected}`")]
    Root { expected: String },
    #[error("{path}: slot `{slot}` does not exist")]
    UnknownSlot { path: NodePath, slot: String },
    #[error("{path}: kind `{kind}` cannot be attached here")]
    Rejected { path: NodePath, kind: String },
    #[error("{path}: wrong number of components in slot `{slot}` ({found})")]
    Count {
        path: NodePath,
        slot: String,
        found: usize,
    },
    #[error("{first} and {second} conflict at tier `{tier}`, region `{region}`")]
    Conflict {
        first: NodePath,
        second: NodePath,
        tier: String,
        region: String,
    },
    #[error("{path}: not ordered from the innermost tier")]
    TierOrder { path: NodePath },
    #[error("{path}: color `{name}` cannot be changed here")]
    UnknownColor { path: NodePath, name: String },
    #[error("this rig has no shared color `{name}`")]
    UnknownSharedColor { name: String },
    #[error("{path}: `{art}` is not art of this component for `{view}`")]
    WrongArt {
        path: NodePath,
        art: DataId,
        view: DataId,
    },
    #[error("the tree is too deep")]
    TooDeep,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("there is no component at `{0}`")]
    NotFound(NodePath),
    /// Components that conflict with the one being put on.
    #[error("conflicts with {}", join(.0))]
    Conflict(Vec<NodePath>),
    #[error("`{0}` is required and cannot be removed")]
    Required(NodePath),
    #[error("cannot be replaced by a different kind")]
    OtherKind,
    #[error("{}", join(.0))]
    Invalid(Vec<CharacterProblem>),
}

fn join<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join(", ")
}

/// A character wearing a look, which keeps the rules of the rig and uses only the components that
/// the character can use.
///
/// Nothing changes when an operation fails. Whether art exists and shapes match is not checked here;
/// use [`Character::check_view`] for that.
#[derive(Debug, Clone)]
pub struct Character {
    library: Arc<Library>,
    dependencies: Arc<Dependencies>,
    /// The references have their series.
    def: Arc<CharacterDef>,
    look: Look,
    /// The rig of the root component. No operation changes it.
    rig: DataId,
}

impl Character {
    /// The versions of the references are determined by the `dependencies` of the project.
    /// Usually called through [`Project::open`] or [`Project::wear`].
    ///
    /// [`Project::open`]: crate::Project::open
    /// [`Project::wear`]: crate::Project::wear
    pub fn new(
        library: Arc<Library>,
        dependencies: Arc<Dependencies>,
        mut def: CharacterDef,
        mut look: Look,
    ) -> Result<Self, Vec<CharacterProblem>> {
        set_series(&mut def, &dependencies);
        set_series(&mut look, &dependencies);
        let mut problems = check_def(&library, &dependencies, &def);
        if def.format != FORMAT || def.components.is_empty() {
            return Err(problems);
        }
        for problem in validate(&library, &dependencies, &def, &look) {
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
        let root = library.component(&look.root.component);
        match root.map(|root| root.rig.clone()) {
            Some(rig) if problems.is_empty() => Ok(Character {
                library,
                dependencies,
                def: Arc::new(def),
                look,
                rig,
            }),
            _ => Err(problems),
        }
    }

    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    /// What it can wear.
    pub fn def(&self) -> &CharacterDef {
        &self.def
    }

    /// What it wears.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// The rig, which is that of the root component.
    pub fn rig(&self) -> &DataId {
        &self.rig
    }

    /// The look to save.
    pub fn to_look(&self) -> Look {
        let mut look = self.look.clone();
        look.each_package(&mut |id| *id = id.without_series());
        look
    }

    /// The components of its rig that it can use.
    pub fn usable(&self) -> impl Iterator<Item = (DataId, &Component)> {
        let packages = self.library.packages().iter();
        packages.flat_map(move |(id, data)| {
            let components = data.components.values();
            components
                .filter(|component| component.rig == self.rig)
                .filter_map(|component| Some((id.data(&component.id)?, component)))
                .filter(|(id, _)| can_use(&self.def, id))
        })
    }

    /// Determines the series of an ID made from text. An ID that has one is returned as is.
    ///
    /// It is the one in the `dependencies` of the project. For a package that is not there, it is the
    /// newest one that depends on the same rig.
    pub fn resolve(&self, id: &DataId) -> DataId {
        let mut id = id.clone();
        self.bind(&mut id);
        id
    }

    fn bind(&self, data: &mut impl References) {
        let rig = self.rig.package();
        let fits = |id: &&PackageId| {
            let package = self.library.package(id);
            let version = package.and_then(|p| p.manifest.dependencies.get(&rig.without_series()));
            *id == rig || version.map(|v| v.series()) == rig.series()
        };
        data.each_package(&mut |id| {
            if id.series().is_some() {
                return;
            }
            if let Some(version) = self.dependencies.get(id) {
                *id = id.at(version.series());
                return;
            }
            let loaded = || self.library.series_of(id).rev();
            let found = loaded().find(fits).or_else(|| loaded().next()).cloned();
            if let Some(found) = found {
                *id = found;
            }
        });
    }

    pub fn get(&self, path: &NodePath) -> Option<&Node> {
        path.0.iter().try_fold(&self.look.root, |node, (slot, i)| {
            node.slots.get(slot)?.get(*i)
        })
    }

    /// Puts it on at the position for its tier, outermost within the same tier. Returns the position.
    pub fn attach(
        &mut self,
        parent: &NodePath,
        slot: &str,
        mut node: Node,
    ) -> Result<NodePath, EditError> {
        self.bind(&mut node);
        let index = self.place(parent, slot, &node)?;
        self.insert(parent, slot, index, node)
    }

    /// Puts it on after taking off what conflicts. Returns the position and what was taken off.
    pub fn wear(
        &mut self,
        parent: &NodePath,
        slot: &str,
        mut node: Node,
    ) -> Result<(NodePath, Vec<Node>), EditError> {
        self.bind(&mut node);
        let mut next = self.clone();
        let mut removed = Vec::new();
        // Removing from the back keeps the remaining indices unchanged
        for path in self.conflicts(parent, &node)?.into_iter().rev() {
            removed.push(take(&mut next.look, &path)?);
        }
        removed.reverse();
        let path = next.attach(parent, slot, node)?;
        *self = next;
        Ok((path, removed))
    }

    /// Removes it together with its children.
    pub fn detach(&mut self, path: &NodePath) -> Result<Node, EditError> {
        let mut look = self.look.clone();
        let node = take(&mut look, path)?;
        if let Err(problems) = self.commit(look) {
            let count = |p: &CharacterProblem| matches!(p, CharacterProblem::Count { .. });
            return Err(if problems.iter().any(count) {
                EditError::Required(path.clone())
            } else {
                EditError::Invalid(problems)
            });
        }
        Ok(node)
    }

    /// Attaches it at the given position.
    pub fn insert(
        &mut self,
        parent: &NodePath,
        slot: &str,
        index: usize,
        mut node: Node,
    ) -> Result<NodePath, EditError> {
        self.bind(&mut node);
        let conflicts = self.conflicts(parent, &node)?;
        if !conflicts.is_empty() {
            return Err(EditError::Conflict(conflicts));
        }
        let path = parent.child(slot, index);
        self.edit(|look| {
            let slots = &mut get_mut(look, parent)?.slots;
            let nodes = slots.entry(slot.to_owned()).or_default();
            if index > nodes.len() {
                return Err(EditError::NotFound(path.clone()));
            }
            nodes.insert(index, node);
            Ok(())
        })?;
        Ok(path)
    }

    /// Moves it within the same slot.
    pub fn reorder(&mut self, path: &NodePath, index: usize) -> Result<NodePath, EditError> {
        let missing = || EditError::NotFound(path.clone());
        let (parent, slot, _) = path.split_last().ok_or_else(missing)?;
        self.edit(|look| {
            let node = take(look, path)?;
            let slots = &mut get_mut(look, &parent)?.slots;
            let nodes = slots.entry(slot.to_owned()).or_default();
            if index > nodes.len() {
                return Err(EditError::NotFound(parent.child(slot, index)));
            }
            nodes.insert(index, node);
            Ok(())
        })?;
        Ok(parent.child(slot, index))
    }

    /// Replaces it with one of the same kind. Keeps the children, and the colors whose names the new one also has.
    pub fn replace(&mut self, path: &NodePath, component: DataId) -> Result<(), EditError> {
        let component = self.resolve(&component);
        let old = self
            .get(path)
            .ok_or_else(|| EditError::NotFound(path.clone()))?;
        let old = self.component(&old.component)?;
        let new = self.component(&component)?;
        if old.kind != new.kind || old.rig != new.rig {
            return Err(EditError::OtherKind);
        }
        let kept: BTreeSet<String> = own_colors(new).map(str::to_owned).collect();
        self.edit(|look| {
            let node = get_mut(look, path)?;
            node.component = component;
            node.colors.retain(|name, _| kept.contains(name));
            node.arts.clear();
            Ok(())
        })
    }

    /// Changes the color of an area.
    pub fn set_color(
        &mut self,
        path: &NodePath,
        name: &str,
        color: Color,
    ) -> Result<(), EditError> {
        self.edit(|look| {
            let colors = &mut get_mut(look, path)?.colors;
            colors.insert(name.to_owned(), color);
            Ok(())
        })
    }

    pub fn reset_color(&mut self, path: &NodePath, name: &str) -> Result<(), EditError> {
        self.edit(|look| {
            get_mut(look, path)?.colors.remove(name);
            Ok(())
        })
    }

    /// Changes a color shared by the whole character, such as skin.
    pub fn set_shared_color(&mut self, name: &str, color: Color) -> Result<(), EditError> {
        self.edit(|look| {
            look.colors.insert(name.to_owned(), color);
            Ok(())
        })
    }

    /// Returns a shared color to the one defined by the rig.
    pub fn reset_shared_color(&mut self, name: &str) -> Result<(), EditError> {
        self.edit(|look| {
            look.colors.remove(name);
            Ok(())
        })
    }

    /// The color of a shared color of the rig.
    pub fn shared_color(&self, name: &str) -> Option<Color> {
        let rig = self.library.rig(&self.rig)?;
        let default = rig.shared_colors.get(name)?;
        let chosen = self.def.colors.get(name).or(self.look.colors.get(name));
        Some(*chosen.unwrap_or(default))
    }

    /// The color of an area of a component in this character.
    pub fn area_color(&self, node: &Node, area: &Area) -> Option<Color> {
        match &area.shared {
            Some(name) => self.shared_color(name),
            None => node.colors.get(&area.name).copied().or(area.color),
        }
    }

    /// Chooses the extra art to use in a view.
    pub fn set_art(&mut self, path: &NodePath, view: DataId, art: DataId) -> Result<(), EditError> {
        let (view, art) = (self.resolve(&view), self.resolve(&art));
        self.edit(|look| {
            get_mut(look, path)?.arts.insert(view, art);
            Ok(())
        })
    }

    pub fn reset_art(&mut self, path: &NodePath, view: &DataId) -> Result<(), EditError> {
        let view = &self.resolve(view);
        self.edit(|look| {
            get_mut(look, path)?.arts.remove(view);
            Ok(())
        })
    }

    fn component(&self, id: &DataId) -> Result<&Component, EditError> {
        self.library
            .component(id)
            .ok_or_else(|| EditError::Invalid(vec![CharacterProblem::Missing { id: id.clone() }]))
    }

    fn edit(
        &mut self,
        change: impl FnOnce(&mut Look) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let mut look = self.look.clone();
        change(&mut look)?;
        self.commit(look).map_err(EditError::Invalid)
    }

    fn commit(&mut self, look: Look) -> Result<(), Vec<CharacterProblem>> {
        let problems = validate(&self.library, &self.dependencies, &self.def, &look);
        if problems.is_empty() {
            self.look = look;
            Ok(())
        } else {
            Err(problems)
        }
    }

    /// The position for the tier.
    fn place(&self, parent: &NodePath, slot: &str, node: &Node) -> Result<usize, EditError> {
        let owner = self
            .get(parent)
            .ok_or_else(|| EditError::NotFound(parent.clone()))?;
        let nodes = owner.slots.get(slot).map_or(&[][..], Vec::as_slice);
        let new = tier_of(&self.library, self.component(&node.component)?);
        let after = nodes.iter().position(|node| {
            let component = self.library.component(&node.component);
            new.is_some() && component.and_then(|c| tier_of(&self.library, c)) > new
        });
        Ok(after.unwrap_or(nodes.len()))
    }

    fn conflicts(&self, parent: &NodePath, node: &Node) -> Result<Vec<NodePath>, EditError> {
        let owner = self
            .get(parent)
            .ok_or_else(|| EditError::NotFound(parent.clone()))?;
        let Some(new) = &self.component(&node.component)?.wear else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for (slot, nodes) in &owner.slots {
            for (i, node) in nodes.iter().enumerate() {
                let worn = self.library.component(&node.component);
                if let Some(worn) = worn.and_then(|c| c.wear.as_ref())
                    && worn.tier == new.tier
                    && worn.regions.iter().any(|r| new.regions.contains(r))
                {
                    found.push(parent.child(slot, i));
                }
            }
        }
        Ok(found)
    }
}

/// Determines the series of the references. Leaves those not in `dependencies` undetermined.
fn set_series(data: &mut impl References, dependencies: &Dependencies) {
    data.each_package(&mut |id| {
        *id = id.without_series();
        if let Some(version) = dependencies.get(id) {
            *id = id.at(version.series());
        }
    });
}

fn can_use(def: &CharacterDef, component: &DataId) -> bool {
    def.components
        .iter()
        .any(|usable| usable.contains(component))
}

/// Problems of one package in the `dependencies` of the project.
pub(crate) fn check_dependency(
    library: &Library,
    id: &PackageId,
    required: Version,
) -> Option<CharacterProblem> {
    let version = library.version(&id.at(required.series()));
    (!version.is_some_and(|v| v.satisfies(required))).then(|| CharacterProblem::Package {
        id: id.without_series(),
        required,
        found: library.versions(id),
    })
}

/// Checks that every referenced package is in `dependencies` and present.
fn check_packages(
    library: &Library,
    dependencies: &Dependencies,
    mut data: impl References,
) -> Vec<CharacterProblem> {
    let mut used = BTreeSet::new();
    data.each_package(&mut |id| {
        used.insert(id.clone());
    });
    let problems = used.into_iter().filter_map(|id| {
        let required = dependencies.get(&id.without_series());
        match required.filter(|required| id.series() == Some(required.series())) {
            Some(required) => check_dependency(library, &id, *required),
            None => Some(CharacterProblem::Unlisted(id)),
        }
    });
    problems.collect()
}

/// Checks what does not depend on the look.
fn check_def(
    library: &Library,
    dependencies: &Dependencies,
    def: &CharacterDef,
) -> Vec<CharacterProblem> {
    if def.format != FORMAT {
        return vec![CharacterProblem::Format(def.format)];
    }
    if def.components.is_empty() {
        return vec![CharacterProblem::NoComponents];
    }
    let mut problems = check_packages(library, dependencies, def.clone());
    for usable in &def.components {
        if let Usable::Component(id) = usable
            && library.package(id.package()).is_some()
            && library.component(id).is_none()
        {
            problems.push(CharacterProblem::Missing { id: id.clone() });
        }
    }
    problems
}

/// Same as [`check_def`], for a definition as it is in the file.
pub(crate) fn check_file(
    library: &Library,
    dependencies: &Dependencies,
    def: &CharacterDef,
) -> Vec<CharacterProblem> {
    let mut def = def.clone();
    set_series(&mut def, dependencies);
    check_def(library, dependencies, &def)
}

fn get_mut<'a>(look: &'a mut Look, path: &NodePath) -> Result<&'a mut Node, EditError> {
    path.0
        .iter()
        .try_fold(&mut look.root, |node, (slot, i)| {
            node.slots.get_mut(slot)?.get_mut(*i)
        })
        .ok_or_else(|| EditError::NotFound(path.clone()))
}

fn take(look: &mut Look, path: &NodePath) -> Result<Node, EditError> {
    let missing = || EditError::NotFound(path.clone());
    let (parent, slot, index) = path
        .split_last()
        .ok_or_else(|| EditError::Required(path.clone()))?;
    let slots = &mut get_mut(look, &parent)?.slots;
    let nodes = slots.get_mut(slot).ok_or_else(missing)?;
    if index >= nodes.len() {
        return Err(missing());
    }
    let node = nodes.remove(index);
    if nodes.is_empty() {
        slots.remove(slot);
    }
    Ok(node)
}

/// Names of the areas whose colors can be changed per component.
fn own_colors(component: &Component) -> impl Iterator<Item = &str> {
    let areas = component.areas.values();
    areas
        .filter(|area| area.shared.is_none())
        .map(|area| area.name.as_str())
}

/// Index of the tier, smaller for inner ones. `None` if it is not wearable.
pub(crate) fn tier_of(library: &Library, component: &Component) -> Option<usize> {
    let tier = &component.wear.as_ref()?.tier;
    let rig = library.rig(&component.rig)?;
    rig.wear.tiers.iter().position(|t| t == tier)
}

fn validate(
    library: &Library,
    dependencies: &Dependencies,
    def: &CharacterDef,
    look: &Look,
) -> Vec<CharacterProblem> {
    if look.format != FORMAT {
        return vec![CharacterProblem::Format(look.format)];
    }
    let problems = check_packages(library, dependencies, look.clone());
    let root = library.component(&look.root.component);
    let rig_id = root.map(|root| &root.rig);
    let mut check = NodeCheck {
        library,
        def,
        rig_id,
        rig: rig_id.and_then(|id| library.rig(id)),
        problems,
    };
    let kind = check.node(&look.root, &NodePath::root());
    if let (Some(rig), Some(kind)) = (check.rig, kind)
        && rig.root != kind
    {
        let expected = rig.root.clone();
        check.problems.push(CharacterProblem::Root { expected });
    }
    for name in look.colors.keys().filter(|n| def.colors.contains_key(*n)) {
        let name = name.clone();
        check.problems.push(CharacterProblem::FixedColor { name });
    }
    for name in def.colors.keys().chain(look.colors.keys()) {
        if check
            .rig
            .is_some_and(|rig| !rig.shared_colors.contains_key(name))
        {
            let name = name.clone();
            check
                .problems
                .push(CharacterProblem::UnknownSharedColor { name });
        }
    }
    let mut problems = check.problems;
    // If the version is undetermined, not being found is natural, so do not repeat it
    problems.retain(|problem| match problem {
        CharacterProblem::Missing { id } => id.package().series().is_some(),
        _ => true,
    });
    problems
}

struct NodeCheck<'a> {
    library: &'a Library,
    def: &'a CharacterDef,
    /// `None` if the root component is missing. What depends on the rig is then not checked.
    rig_id: Option<&'a DataId>,
    rig: Option<&'a Rig>,
    problems: Vec<CharacterProblem>,
}

impl<'a> NodeCheck<'a> {
    fn missing(&mut self, id: &DataId) {
        let problem = CharacterProblem::Missing { id: id.clone() };
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    /// Checks a component and its children, and returns its kind.
    fn node(&mut self, node: &'a Node, path: &NodePath) -> Option<&'a str> {
        if path.0.len() > limits::DEPTH {
            self.problems.push(CharacterProblem::TooDeep);
            return None;
        }
        let component = self.library.component(&node.component);
        let kind = match (component, self.rig) {
            (None, _) => {
                self.missing(&node.component);
                None
            }
            (Some(component), _) if self.rig_id.is_some_and(|rig| component.rig != *rig) => {
                self.problems.push(CharacterProblem::OtherRig {
                    path: path.clone(),
                    id: node.component.clone(),
                });
                None
            }
            (Some(component), rig) => {
                if !can_use(self.def, &node.component) {
                    self.problems.push(CharacterProblem::NotUsable {
                        path: path.clone(),
                        id: node.component.clone(),
                    });
                }
                self.colors(node, component, path);
                rig.and_then(|rig| rig.kinds.get(&component.kind))
            }
        };
        for (view, id) in &node.arts {
            match self.library.extra_art(id) {
                None => self.missing(id),
                Some(art) if art.component != node.component || art.view != *view => {
                    self.problems.push(CharacterProblem::WrongArt {
                        path: path.clone(),
                        art: id.clone(),
                        view: view.clone(),
                    });
                }
                Some(_) => {}
            }
        }
        // Check the children even without the component, so that everything missing is reported together
        for (slot, children) in &node.slots {
            for (i, child) in children.iter().enumerate() {
                let path = path.child(slot, i);
                let found = self.node(child, &path);
                let accepts = kind.and_then(|k| k.slots.get(slot)).map(|s| &s.accepts);
                if let (Some(found), Some(accepts)) = (found, accepts)
                    && !accepts.iter().any(|a| a == found)
                {
                    let kind = found.to_owned();
                    self.problems
                        .push(CharacterProblem::Rejected { path, kind });
                }
            }
        }
        if let Some(kind) = kind {
            self.slots(node, kind, path);
        }
        self.worn(node, path);
        component.map(|c| c.kind.as_str())
    }

    fn colors(&mut self, node: &Node, component: &Component, path: &NodePath) {
        let own: BTreeSet<&str> = own_colors(component).collect();
        for name in node.colors.keys().filter(|n| !own.contains(n.as_str())) {
            self.problems.push(CharacterProblem::UnknownColor {
                path: path.clone(),
                name: name.clone(),
            });
        }
    }

    fn slots(&mut self, node: &Node, kind: &Kind, path: &NodePath) {
        for slot in node.slots.keys().filter(|s| !kind.slots.contains_key(*s)) {
            self.problems.push(CharacterProblem::UnknownSlot {
                path: path.clone(),
                slot: slot.clone(),
            });
        }
        for (name, slot) in &kind.slots {
            let found = node.slots.get(name).map_or(0, Vec::len);
            let fits = match slot.count {
                Count::One => found == 1,
                Count::Optional => found <= 1,
                Count::Many => true,
            };
            if !fits {
                self.problems.push(CharacterProblem::Count {
                    path: path.clone(),
                    slot: name.clone(),
                    found,
                });
            }
        }
    }

    /// Checks for overlaps of tier and region, and the order.
    fn worn(&mut self, node: &Node, path: &NodePath) {
        let mut taken: BTreeMap<(&str, &str), NodePath> = BTreeMap::new();
        for (slot, children) in &node.slots {
            let mut outermost = None;
            for (i, child) in children.iter().enumerate() {
                let Some(component) = self.library.component(&child.component) else {
                    continue;
                };
                let Some(wear) = &component.wear else {
                    continue;
                };
                let path = path.child(slot, i);
                let tier = tier_of(self.library, component);
                if tier < outermost {
                    let path = path.clone();
                    self.problems.push(CharacterProblem::TierOrder { path });
                }
                outermost = outermost.max(tier);
                for region in &wear.regions {
                    if let Some(first) = taken.insert((&wear.tier, region), path.clone()) {
                        self.problems.push(CharacterProblem::Conflict {
                            first,
                            second: path.clone(),
                            tier: wear.tier.clone(),
                            region: region.clone(),
                        });
                    }
                }
            }
        }
    }
}
