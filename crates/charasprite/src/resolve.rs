//! Determines the art to use in a view and the pose that is actually drawn.

use charasprite_format::{Art, ArtDef, Component, DataId, Kind, Node, Picture, Rig, View};

use crate::{Character, Drawing, Drawings, NodePath, character::tier_of};

/// Why a component cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Reason {
    #[error("no art for the view")]
    NoArt,
    /// The shape of the nearest component of this kind above it.
    #[error("{0} shape does not match")]
    Shape(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{path} (`{component}`): {reason}")]
pub struct Undrawable {
    pub path: NodePath,
    pub component: DataId,
    pub reason: Reason,
}

/// A pose that is drawn as another pose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoseFallback {
    pub pose: String,
    pub used: String,
    /// Components that cause it. If empty, the view does not support the pose.
    pub causes: Vec<NodePath>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewReport {
    pub undrawable: Vec<Undrawable>,
    pub fallbacks: Vec<PoseFallback>,
    /// Components not drawn because of the view's `omits`. Their children are not included.
    pub omitted: Vec<NodePath>,
    /// Components whose art has no shadows, so `Shadow::Drawn` adds nothing.
    pub unshaded: Vec<NodePath>,
}

/// Components whose art has been determined, in the order of traversing the tree.
pub(crate) struct Placed<'a> {
    pub path: NodePath,
    pub parent: Option<usize>,
    /// The slot it is attached to. Empty for the root.
    pub slot: &'a str,
    pub node: &'a Node,
    pub component: &'a Component,
    pub kind: &'a Kind,
    pub art: &'a ArtDef,
    /// The drawings that belong to the component or the extra art.
    pub drawings: &'a Drawings,
    /// The shape that matched, if the kind has `fits`.
    pub matched: Option<&'a DataId>,
    /// The extra art to use.
    pub extra: Option<&'a DataId>,
    pub tier: Option<usize>,
}

pub(crate) struct Scene<'a> {
    pub rig: &'a Rig,
    pub view: &'a View,
    pub placed: Vec<Placed<'a>>,
    pub omitted: Vec<NodePath>,
}

impl Scene<'_> {
    /// Whether `ancestor` is `index` itself or its ancestor.
    pub fn contains(&self, ancestor: usize, index: usize) -> bool {
        let mut next = Some(index);
        while let Some(i) = next {
            if i == ancestor {
                return true;
            }
            next = self.placed[i].parent;
        }
        false
    }

    fn unshaded(&self) -> Vec<NodePath> {
        let shaded = |p: &Placed| {
            let def = p.art;
            let states = def.states.values().flat_map(|state| &state.parts);
            let pictures = def.parts.iter().chain(states);
            pictures
                .flat_map(|part| part.art.values())
                .flat_map(|directions| directions.values())
                .filter_map(Picture::frames)
                .filter_map(|frames| Some((frames, p.drawings.get(&frames.name)?)))
                .flat_map(|(frames, drawings)| {
                    let numbers = frames.numbers(drawings.len()).into_iter();
                    numbers.filter_map(|number| drawings.get(number))
                })
                .any(Drawing::has_shadow)
        };
        let placed = self.placed.iter().filter(|p| !shaded(p));
        placed.map(|p| p.path.clone()).collect()
    }

    /// The pose actually drawn, and the components that did not support the first pose.
    pub fn pose(&self, requested: &str) -> Option<(String, Vec<NodePath>)> {
        if self.view.default_pose_only {
            self.rig.poses.get(requested)?;
            return Some((self.rig.default_pose.clone(), Vec::new()));
        }
        let mut pose = requested;
        let mut causes = Vec::new();
        // Validation has confirmed that there is no cycle
        loop {
            let fallback = &self.rig.poses.get(pose)?.fallback;
            let blocking: Vec<_> = self
                .placed
                .iter()
                .filter(|p| p.kind.by_pose)
                .filter(|p| p.art.parts.iter().any(|part| !part.art.contains_key(pose)))
                .map(|p| p.path.clone())
                .collect();
            let in_view = self.view.poses.contains_key(pose);
            match fallback {
                Some(next) if !in_view || !blocking.is_empty() => {
                    if pose == requested && in_view {
                        causes = blocking;
                    }
                    pose = next;
                }
                _ => return Some((pose.to_owned(), causes)),
            }
        }
    }
}

impl Character {
    /// Finds the components that cannot be drawn in the view, and the poses that fall back.
    /// `None` if the view does not exist or belongs to another rig.
    pub fn check_view(&self, view: &DataId) -> Option<ViewReport> {
        let view = &self.resolve(view);
        let found = self.library().view(view)?;
        if found.rig != *self.rig() {
            return None;
        }
        Some(match self.scene(view)? {
            Err(undrawable) => ViewReport {
                undrawable,
                ..ViewReport::default()
            },
            Ok(scene) => {
                let changed = scene.rig.poses.keys().filter_map(|pose| {
                    let (used, causes) = scene.pose(pose)?;
                    (used != *pose).then(|| PoseFallback {
                        pose: pose.clone(),
                        used,
                        causes,
                    })
                });
                ViewReport {
                    undrawable: Vec::new(),
                    fallbacks: changed.collect(),
                    unshaded: scene.unshaded(),
                    omitted: scene.omitted,
                }
            }
        })
    }

    pub(crate) fn scene(&self, view_id: &DataId) -> Option<Result<Scene<'_>, Vec<Undrawable>>> {
        let library = self.library();
        let view_id = &self.resolve(view_id);
        let rig = library.rig(self.rig())?;
        let view = library.view(view_id)?;
        if view.rig != *self.rig() {
            return None;
        }
        let mut placed: Vec<Placed> = Vec::new();
        let mut undrawable = Vec::new();
        let mut omitted = Vec::new();
        // Every component visited, with the index of its parent. Includes those that cannot be drawn
        let mut visited: Vec<(&Component, Option<usize>)> = Vec::new();
        // Items come out in the reverse order of pushing, so push in reverse to follow the tree order
        let mut next = vec![(&self.look().root, NodePath::root(), None, "", None)];
        while let Some((node, path, parent, slot, above)) = next.pop() {
            let component = library.component(&node.component)?;
            let kind = rig.kinds.get(&component.kind)?;
            if view.omits.contains(&component.kind) {
                omitted.push(path);
                continue;
            }
            visited.push((component, above));
            let this = Some(visited.len() - 1);
            let extra = node.arts.get(view_id);
            let (folder, owner) = match extra {
                Some(id) => ("arts", id),
                None => ("components", &node.component),
            };
            let art = match extra {
                Some(id) => library.extra_art(id).map(|extra| &extra.art),
                None => component.views.get(view_id),
            };
            let chosen = match art {
                None => Err(Reason::NoArt),
                Some(Art::Common(def)) => Ok((def, None)),
                Some(Art::ByShape(defs)) => {
                    let base = kind.fits.as_ref()?;
                    nearest(&visited, above, base)
                        .and_then(|found| choose(&found.shapes, defs))
                        .ok_or_else(|| Reason::Shape(base.clone()))
                }
            };
            let index = match chosen {
                Ok((art, matched)) => {
                    placed.push(Placed {
                        path: path.clone(),
                        parent,
                        slot,
                        node,
                        component,
                        kind,
                        art,
                        drawings: library
                            .package(owner.package())?
                            .drawings(folder, owner.name()),
                        matched,
                        extra,
                        tier: tier_of(library, component),
                    });
                    Some(placed.len() - 1)
                }
                Err(reason) => {
                    undrawable.push(Undrawable {
                        path: path.clone(),
                        component: node.component.clone(),
                        reason,
                    });
                    None
                }
            };
            for (slot, children) in node.slots.iter().rev() {
                for (i, child) in children.iter().enumerate().rev() {
                    next.push((child, path.child(slot, i), index, slot, this));
                }
            }
        }
        Some(if undrawable.is_empty() {
            Ok(Scene {
                rig,
                view,
                placed,
                omitted,
            })
        } else {
            Err(undrawable)
        })
    }
}

/// The nearest component of the kind, going up the tree from `from`.
fn nearest<'a>(
    visited: &[(&'a Component, Option<usize>)],
    from: Option<usize>,
    kind: &str,
) -> Option<&'a Component> {
    let mut next = from;
    while let Some(index) = next {
        let (component, above) = visited[index];
        if component.kind == kind {
            return Some(component);
        }
        next = above;
    }
    None
}

/// Looks at the shapes in order of preference and chooses the first art that matches.
fn choose<'a>(
    shapes: &'a [DataId],
    defs: &'a [ArtDef],
) -> Option<(&'a ArtDef, Option<&'a DataId>)> {
    shapes.iter().find_map(|id| {
        let def = defs.iter().find(|def| def.shapes.contains(id))?;
        Some((def, Some(id)))
    })
}
