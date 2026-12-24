//! ビューで使う絵と、実際に描くポーズを決める。

use std::path::Path;

use charasprite_format::{Art, ArtDef, Component, DataId, Kind, Node, Rig, View};

use crate::{Character, NodePath, character::tier_of};

/// 部品を描けない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Reason {
    #[error("ビューの絵がありません")]
    NoArt,
    #[error("体型が合いません")]
    BodyType,
    #[error("頭の型が合いません")]
    HeadType,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{path} (`{component}`): {reason}")]
pub struct Undrawable {
    pub path: NodePath,
    pub component: DataId,
    pub reason: Reason,
}

/// 代わりのポーズで描くことになるポーズ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoseFallback {
    pub pose: String,
    pub used: String,
    /// 原因の部品。空なら、ビューが対応していない。
    pub causes: Vec<NodePath>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewReport {
    pub undrawable: Vec<Undrawable>,
    pub fallbacks: Vec<PoseFallback>,
    /// ビューの `omits` で描かない部品。その子は含めない。
    pub omitted: Vec<NodePath>,
}

/// 使う絵を決めた部品。木をたどる順に並べる。
pub(crate) struct Placed<'a> {
    pub path: NodePath,
    pub parent: Option<usize>,
    /// 付いているスロット。根なら空。
    pub slot: &'a str,
    pub node: &'a Node,
    pub component: &'a Component,
    pub kind: &'a Kind,
    pub art: &'a ArtDef,
    /// `ByBody` と `ByHead` で、合った型。
    pub matched: Option<&'a DataId>,
    /// 絵のあるパッケージのフォルダ。
    pub dir: &'a Path,
    /// 使う追加の絵。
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
    /// `ancestor` が `index` 自身か、その祖先か。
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

    /// 実際に描くポーズと、最初に対応していなかった部品。
    pub fn pose(&self, requested: &str) -> Option<(String, Vec<NodePath>)> {
        if self.view.default_pose_only {
            self.rig.poses.get(requested)?;
            return Some((self.rig.default_pose.clone(), Vec::new()));
        }
        let mut pose = requested;
        let mut causes = Vec::new();
        // 循環していないことは検証済み
        loop {
            let fallback = &self.rig.poses.get(pose)?.fallback;
            let blocking: Vec<_> = self
                .placed
                .iter()
                .filter(|p| p.kind.by_pose)
                .filter(|p| {
                    p.art
                        .parts
                        .iter()
                        .any(|part| !part.images.contains_key(pose))
                })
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
    /// そのビューで描けない部品と、代わりのポーズになるポーズを調べる。
    /// ビューがないか、別の骨組みのものなら `None`。
    pub fn check_view(&self, view: &DataId) -> Option<ViewReport> {
        let found = self.library().view(view)?;
        if found.rig != self.def().rig {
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
                    omitted: scene.omitted,
                }
            }
        })
    }

    pub(crate) fn scene(&self, view_id: &DataId) -> Option<Result<Scene<'_>, Vec<Undrawable>>> {
        let library = self.library();
        let rig = library.rig(&self.def().rig)?;
        let view = library.view(view_id)?;
        if view.rig != self.def().rig {
            return None;
        }
        let body = library.component(&self.def().root.component)?;
        let mut placed: Vec<Placed> = Vec::new();
        let mut undrawable = Vec::new();
        let mut omitted = Vec::new();
        // 積んだ順の逆に取り出すので、逆順に積んで木の順にたどる
        let mut next = vec![(&self.def().root, NodePath::root(), None, "", None)];
        while let Some((node, path, parent, slot, head)) = next.pop() {
            let component = library.component(&node.component)?;
            let kind = rig.kinds.get(&component.kind)?;
            if view.omits.contains(&component.kind) {
                omitted.push(path);
                continue;
            }
            let head: Option<&Component> = if rig.head.as_ref() == Some(&component.kind) {
                Some(component)
            } else {
                head
            };
            let extra = node.arts.get(view_id);
            let (owner, art) = match extra {
                Some(id) => (id, library.extra_art(id).map(|extra| &extra.art)),
                None => (&node.component, component.views.get(view_id)),
            };
            let chosen = match art {
                None => Err(Reason::NoArt),
                Some(Art::Common(def)) => Ok((def, None)),
                Some(Art::ByBody(defs)) => choose(&body.body_types, defs).ok_or(Reason::BodyType),
                Some(Art::ByHead(defs)) => head
                    .and_then(|head| choose(&head.head_types, defs))
                    .ok_or(Reason::HeadType),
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
                        matched,
                        dir: &library.package(owner.package())?.dir,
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
                    next.push((child, path.child(slot, i), index, slot, head));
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

/// 優先順に型を見て、最初に合う絵を選ぶ。
fn choose<'a>(types: &'a [DataId], defs: &'a [ArtDef]) -> Option<(&'a ArtDef, Option<&'a DataId>)> {
    types.iter().find_map(|id| {
        let def = defs.iter().find(|def| def.types.contains(id))?;
        Some((def, Some(id)))
    })
}
