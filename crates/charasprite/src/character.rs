use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use charasprite_format::{
    CharacterDef, Component, Count, DataId, FORMAT, Kind, Node, PackageId, Rig, Scope, Version,
};

use crate::{Library, NodePath, images::limits};

/// キャラクターが骨組みのルールに合わない理由。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CharacterProblem {
    #[error("データ形式の版 {0} には未対応です")]
    Format(u32),
    #[error("パッケージ `{id}` の {required} が必要ですが、{}", found_text(.found))]
    Package {
        id: PackageId,
        required: Version,
        found: Option<Version>,
    },
    #[error("`{id}` がありません(パッケージ `{}`)", .id.package())]
    Missing { id: DataId },
    #[error("{path}: `{id}` は別の骨組みのものです")]
    OtherRig { path: NodePath, id: DataId },
    #[error("根は種類 `{expected}` にします")]
    Root { expected: String },
    #[error("{path}: スロット `{slot}` はありません")]
    UnknownSlot { path: NodePath, slot: String },
    #[error("{path}: 種類 `{kind}` はここに付けられません")]
    Rejected { path: NodePath, kind: String },
    #[error("{path}: スロット `{slot}` の個数が合いません({found}個)")]
    Count {
        path: NodePath,
        slot: String,
        found: usize,
    },
    #[error("{first} と {second} が、段 `{tier}` の部位 `{region}` でぶつかっています")]
    Conflict {
        first: NodePath,
        second: NodePath,
        tier: String,
        region: String,
    },
    #[error("{path}: 内側の段から順に並んでいません")]
    TierOrder { path: NodePath },
    #[error("{path}: 色 `{name}` は、ここでは替えられません")]
    UnknownColor { path: NodePath, name: String },
    #[error("全体の色 `{group}` は、この骨組みにありません")]
    UnknownSharedColor { group: String },
    #[error("`{palette}` は、グループ `{group}` のパレットではありません")]
    WrongPalette { palette: DataId, group: String },
    #[error("全体の色 `{group}` が必要です")]
    MissingSharedColor { group: String },
    #[error("{path}: `{art}` は、この部品の `{view}` の絵ではありません")]
    WrongArt {
        path: NodePath,
        art: DataId,
        view: DataId,
    },
    #[error("木が深すぎます")]
    TooDeep,
}

fn found_text(found: &Option<Version>) -> String {
    match found {
        Some(version) => format!("{version} があります"),
        None => "ありません".to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("`{0}` に部品がありません")]
    NotFound(NodePath),
    /// 着ようとしたものとぶつかる部品。
    #[error("{} とぶつかります", join(.0))]
    Conflict(Vec<NodePath>),
    #[error("`{0}` は必須なので外せません")]
    Required(NodePath),
    #[error("種類が違うので差し替えられません")]
    OtherKind,
    #[error("{}", join(.0))]
    Invalid(Vec<CharacterProblem>),
}

fn join<T: ToString>(items: &[T]) -> String {
    let items: Vec<_> = items.iter().map(T::to_string).collect();
    items.join("、")
}

/// 骨組みのルールを満たすキャラクター。
///
/// 操作に失敗したときは何も変わらない。絵の有無や型の適合は確かめないので、
/// [`Character::check_view`] で調べる。
#[derive(Debug, Clone)]
pub struct Character {
    library: Arc<Library>,
    def: CharacterDef,
}

impl Character {
    pub fn new(library: Arc<Library>, def: CharacterDef) -> Result<Self, Vec<CharacterProblem>> {
        let problems = validate(&library, &def);
        if problems.is_empty() {
            Ok(Character { library, def })
        } else {
            Err(problems)
        }
    }

    pub fn library(&self) -> &Arc<Library> {
        &self.library
    }

    pub fn def(&self) -> &CharacterDef {
        &self.def
    }

    /// 保存するデータ。使ったパッケージと版を記録する。
    pub fn to_def(&self) -> CharacterDef {
        let mut used = BTreeSet::from([self.def.rig.package()]);
        used.extend(self.def.colors.values().map(DataId::package));
        let mut nodes = vec![&self.def.root];
        while let Some(node) = nodes.pop() {
            used.insert(node.component.package());
            used.extend(node.colors.values().map(DataId::package));
            let arts = node.arts.iter().flat_map(|(view, art)| [view, art]);
            used.extend(arts.map(DataId::package));
            nodes.extend(node.slots.values().flatten());
        }
        let packages = used.into_iter().filter_map(|id| {
            let package = self.library.package(id)?;
            Some((id.clone(), package.manifest.version))
        });
        CharacterDef {
            packages: packages.collect(),
            ..self.def.clone()
        }
    }

    pub fn get(&self, path: &NodePath) -> Option<&Node> {
        path.0.iter().try_fold(&self.def.root, |node, (slot, i)| {
            node.slots.get(slot)?.get(*i)
        })
    }

    /// 段に合う位置へ着せる。同じ段なら一番外側にする。付けた位置を返す。
    pub fn attach(
        &mut self,
        parent: &NodePath,
        slot: &str,
        node: Node,
    ) -> Result<NodePath, EditError> {
        let index = self.place(parent, slot, &node)?;
        self.insert(parent, slot, index, node)
    }

    /// ぶつかる服を脱がせて着せる。付けた位置と、脱がせた服を返す。
    pub fn wear(
        &mut self,
        parent: &NodePath,
        slot: &str,
        node: Node,
    ) -> Result<(NodePath, Vec<Node>), EditError> {
        let mut next = self.clone();
        let mut removed = Vec::new();
        // 後ろから外せば、残りの番号は変わらない
        for path in self.conflicts(parent, &node)?.into_iter().rev() {
            removed.push(take(&mut next.def, &path)?);
        }
        removed.reverse();
        let path = next.attach(parent, slot, node)?;
        *self = next;
        Ok((path, removed))
    }

    /// 子ごと外す。
    pub fn detach(&mut self, path: &NodePath) -> Result<Node, EditError> {
        let mut def = self.def.clone();
        let node = take(&mut def, path)?;
        if let Err(problems) = self.commit(def) {
            let count = |p: &CharacterProblem| matches!(p, CharacterProblem::Count { .. });
            return Err(if problems.iter().any(count) {
                EditError::Required(path.clone())
            } else {
                EditError::Invalid(problems)
            });
        }
        Ok(node)
    }

    /// 位置を指定して付ける。
    pub fn insert(
        &mut self,
        parent: &NodePath,
        slot: &str,
        index: usize,
        node: Node,
    ) -> Result<NodePath, EditError> {
        let conflicts = self.conflicts(parent, &node)?;
        if !conflicts.is_empty() {
            return Err(EditError::Conflict(conflicts));
        }
        let path = parent.child(slot, index);
        self.edit(|def| {
            let slots = &mut get_mut(def, parent)?.slots;
            let nodes = slots.entry(slot.to_owned()).or_default();
            if index > nodes.len() {
                return Err(EditError::NotFound(path.clone()));
            }
            nodes.insert(index, node);
            Ok(())
        })?;
        Ok(path)
    }

    /// 同じスロットの中で位置を変える。
    pub fn reorder(&mut self, path: &NodePath, index: usize) -> Result<NodePath, EditError> {
        let missing = || EditError::NotFound(path.clone());
        let (parent, slot, _) = path.split_last().ok_or_else(missing)?;
        self.edit(|def| {
            let node = take(def, path)?;
            let slots = &mut get_mut(def, &parent)?.slots;
            let nodes = slots.entry(slot.to_owned()).or_default();
            if index > nodes.len() {
                return Err(EditError::NotFound(parent.child(slot, index)));
            }
            nodes.insert(index, node);
            Ok(())
        })?;
        Ok(parent.child(slot, index))
    }

    /// 同じ種類に差し替える。子と、名前もグループも同じ色を引き継ぐ。
    pub fn replace(&mut self, path: &NodePath, component: DataId) -> Result<(), EditError> {
        let old = self
            .get(path)
            .ok_or_else(|| EditError::NotFound(path.clone()))?;
        let old = self.component(&old.component)?;
        let new = self.component(&component)?;
        if old.kind != new.kind || old.rig != new.rig {
            return Err(EditError::OtherKind);
        }
        let group = |c: &Component, name: &str| c.colors.get(name).map(|c| c.group.clone());
        let kept: BTreeSet<String> = old
            .colors
            .keys()
            .filter(|name| group(old, name) == group(new, name))
            .cloned()
            .collect();
        self.edit(|def| {
            let node = get_mut(def, path)?;
            node.component = component;
            node.colors.retain(|name, _| kept.contains(name));
            node.arts.clear();
            Ok(())
        })
    }

    pub fn set_color(
        &mut self,
        path: &NodePath,
        name: &str,
        palette: DataId,
    ) -> Result<(), EditError> {
        self.edit(|def| {
            let colors = &mut get_mut(def, path)?.colors;
            colors.insert(name.to_owned(), palette);
            Ok(())
        })
    }

    pub fn reset_color(&mut self, path: &NodePath, name: &str) -> Result<(), EditError> {
        self.edit(|def| {
            get_mut(def, path)?.colors.remove(name);
            Ok(())
        })
    }

    /// 肌など、全体の色を替える。
    pub fn set_shared_color(&mut self, group: &str, palette: DataId) -> Result<(), EditError> {
        self.edit(|def| {
            def.colors.insert(group.to_owned(), palette);
            Ok(())
        })
    }

    /// あるビューで使う追加の絵を選ぶ。
    pub fn set_art(&mut self, path: &NodePath, view: DataId, art: DataId) -> Result<(), EditError> {
        self.edit(|def| {
            get_mut(def, path)?.arts.insert(view, art);
            Ok(())
        })
    }

    pub fn reset_art(&mut self, path: &NodePath, view: &DataId) -> Result<(), EditError> {
        self.edit(|def| {
            get_mut(def, path)?.arts.remove(view);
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
        change: impl FnOnce(&mut CharacterDef) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let mut def = self.def.clone();
        change(&mut def)?;
        self.commit(def).map_err(EditError::Invalid)
    }

    fn commit(&mut self, mut def: CharacterDef) -> Result<(), Vec<CharacterProblem>> {
        // 必要なパッケージの記録は、保存時に作り直す
        def.packages.clear();
        let problems = validate(&self.library, &def);
        if problems.is_empty() {
            self.def = def;
            Ok(())
        } else {
            Err(problems)
        }
    }

    /// 段に合う位置。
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

fn get_mut<'a>(def: &'a mut CharacterDef, path: &NodePath) -> Result<&'a mut Node, EditError> {
    path.0
        .iter()
        .try_fold(&mut def.root, |node, (slot, i)| {
            node.slots.get_mut(slot)?.get_mut(*i)
        })
        .ok_or_else(|| EditError::NotFound(path.clone()))
}

fn take(def: &mut CharacterDef, path: &NodePath) -> Result<Node, EditError> {
    let missing = || EditError::NotFound(path.clone());
    let (parent, slot, index) = path
        .split_last()
        .ok_or_else(|| EditError::Required(path.clone()))?;
    let slots = &mut get_mut(def, &parent)?.slots;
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

/// 段の番号。小さいほど内側。着るものでなければ `None`。
pub(crate) fn tier_of(library: &Library, component: &Component) -> Option<usize> {
    let tier = &component.wear.as_ref()?.tier;
    let rig = library.rig(&component.rig)?;
    rig.wear.tiers.iter().position(|t| t == tier)
}

fn validate(library: &Library, def: &CharacterDef) -> Vec<CharacterProblem> {
    let mut problems = Vec::new();
    if def.format != FORMAT {
        return vec![CharacterProblem::Format(def.format)];
    }
    for (id, required) in &def.packages {
        let found = library.package(id).map(|p| p.manifest.version);
        if !found.is_some_and(|v| v.satisfies(*required)) {
            problems.push(CharacterProblem::Package {
                id: id.clone(),
                required: *required,
                found,
            });
        }
    }
    let mut check = NodeCheck {
        library,
        def,
        rig: library.rig(&def.rig),
        problems,
        shared: BTreeSet::new(),
    };
    if check.rig.is_none() {
        check.missing(&def.rig);
    }
    let kind = check.node(&def.root, &NodePath::root());
    if let (Some(rig), Some(kind)) = (check.rig, kind)
        && rig.root != kind
    {
        let expected = rig.root.clone();
        check.problems.push(CharacterProblem::Root { expected });
    }
    for (group, palette) in &def.colors {
        if let Some(rig) = check.rig
            && rig.color_groups.get(group).map(|g| g.scope) != Some(Scope::Character)
        {
            let group = group.clone();
            check
                .problems
                .push(CharacterProblem::UnknownSharedColor { group });
        }
        check.palette(palette, group);
    }
    for group in std::mem::take(&mut check.shared) {
        if !def.colors.contains_key(&group) {
            check
                .problems
                .push(CharacterProblem::MissingSharedColor { group });
        }
    }
    check.problems
}

struct NodeCheck<'a> {
    library: &'a Library,
    def: &'a CharacterDef,
    rig: Option<&'a Rig>,
    problems: Vec<CharacterProblem>,
    /// 使われている `scope: Character` のグループ。
    shared: BTreeSet<String>,
}

impl<'a> NodeCheck<'a> {
    fn missing(&mut self, id: &DataId) {
        let problem = CharacterProblem::Missing { id: id.clone() };
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    fn palette(&mut self, id: &DataId, group: &str) {
        match self.library.palette(id) {
            None => self.missing(id),
            Some(palette) if palette.group != group || palette.rig != self.def.rig => {
                self.problems.push(CharacterProblem::WrongPalette {
                    palette: id.clone(),
                    group: group.to_owned(),
                });
            }
            Some(_) => {}
        }
    }

    /// 部品とその子を調べ、種類を返す。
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
            (Some(component), _) if component.rig != self.def.rig => {
                self.problems.push(CharacterProblem::OtherRig {
                    path: path.clone(),
                    id: node.component.clone(),
                });
                None
            }
            (Some(component), rig) => {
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
        // 部品がなくても、足りないものをまとめて報告できるよう、子まで調べる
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
        let scope = |group: &str| Some(self.rig?.color_groups.get(group)?.scope);
        let mut shared = BTreeSet::new();
        let mut own = BTreeMap::new();
        for (name, slot) in &component.colors {
            if scope(&slot.group) == Some(Scope::Character) {
                shared.insert(slot.group.clone());
            } else {
                own.insert(name, &slot.group);
            }
        }
        self.shared.extend(shared);
        for (name, palette) in &node.colors {
            match own.get(name) {
                Some(group) => self.palette(palette, group),
                None => self.problems.push(CharacterProblem::UnknownColor {
                    path: path.clone(),
                    name: name.clone(),
                }),
            }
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

    /// 段と占有部位の重複と、並び順を調べる。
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
