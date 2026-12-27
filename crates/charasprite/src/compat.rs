//! Checks whether the version bump fits the changes, compared to the published version.
//!
//! Raising the major version (the minor version for `0.x`) allows any change. Otherwise, every change not listed under "Compatible changes" in the specification is regarded as breaking.
//! Whether the meaning of a name has changed cannot be detected.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
};

use charasprite_format::{
    Art, ArtDef, Component, Count, DataId, DirectionDef, ExtraArt, Kind, Map, Picture, Rig, Shape,
    View,
};

use crate::{Drawings, Library, PackageData, limits, validate::solid};

/// Changes that the version bump does not allow. If empty, the package can be published as is.
///
/// `library` has the dependencies of `new`. They are needed only if art lost a pose, because the
/// rig decides whether that is allowed.
pub fn package(old: &PackageData, new: &PackageData, library: &Library) -> Vec<String> {
    let mut found = Vec::new();
    let (before, after) = (old.manifest.version, new.manifest.version);
    if old.manifest.id != new.manifest.id {
        found.push("the package ID differs".to_owned());
    }
    if after <= before {
        found.push(format!("the version has not been raised from {before}"));
    }
    if after.series() != before.series() {
        return found;
    }
    // If the series of a dependency changes, IDs written the same way refer to something else
    for (id, old) in &old.manifest.dependencies {
        if let Some(new) = new.manifest.dependencies.get(id)
            && old.series() != new.series()
        {
            let (old, new) = (old.series(), new.series());
            found.push(format!("dependency `{id}` has changed from {old} to {new}"));
        }
    }
    macro_rules! removed {
        ($($field:ident)*) => {$(
            for name in old.$field.keys().filter(|n| !new.$field.contains_key(*n)) {
                found.push(format!("{}/{name}: removed", stringify!($field)));
            }
        )*};
    }
    removed!(rigs views shapes components arts);
    for (name, old) in &old.rigs {
        if let Some(new) = new.rigs.get(name) {
            found.extend(
                rig(old, new)
                    .into_iter()
                    .map(|m| format!("rigs/{name}: {m}")),
            );
        }
    }
    for (name, old) in &old.views {
        if let Some(new) = new.views.get(name) {
            found.extend(
                view(old, new)
                    .into_iter()
                    .map(|m| format!("views/{name}: {m}")),
            );
        }
    }
    let old_drawings = |name: &str| old.drawings("shapes", name);
    let new_drawings = |name: &str| new.drawings("shapes", name);
    for (name, old) in &old.shapes {
        if let Some(new) = new.shapes.get(name) {
            found.extend(
                shape((old, old_drawings(name)), (new, new_drawings(name)))
                    .into_iter()
                    .map(|m| format!("shapes/{name}: {m}")),
            );
        }
    }
    let packages = Packages { new, library };
    for (name, old) in &old.components {
        if let Some(new) = new.components.get(name) {
            found.extend(
                component(old, new, &packages)
                    .into_iter()
                    .map(|m| format!("components/{name}: {m}")),
            );
        }
    }
    for (name, old) in &old.arts {
        if let Some(new) = new.arts.get(name) {
            found.extend(
                extra_art(old, new, &packages)
                    .into_iter()
                    .map(|m| format!("arts/{name}: {m}")),
            );
        }
    }
    found
}

#[derive(Default)]
struct Changes(Vec<String>);

impl Changes {
    fn same<T: PartialEq>(&mut self, what: impl Display, old: &T, new: &T) {
        if old != new {
            self.0.push(format!("{what}: changed"));
        }
    }

    /// Checks that existing entries are kept and passes each pair of old and new. Passes additions to `added`.
    fn entries<'a, V>(
        &mut self,
        what: &str,
        old: &'a BTreeMap<String, V>,
        new: &'a BTreeMap<String, V>,
        mut both: impl FnMut(&mut Self, &str, &'a V, &'a V),
        mut added: impl FnMut(&mut Self, &str, &'a V),
    ) {
        for (name, value) in old {
            match new.get(name) {
                Some(other) => both(self, name, value, other),
                None => self.0.push(format!("{what} `{name}`: removed")),
            }
        }
        for (name, value) in new.iter().filter(|(name, _)| !old.contains_key(*name)) {
            added(self, name, value);
        }
    }

    /// A list that allows only additions. Checks that the original order is also kept.
    fn list(&mut self, what: impl Display, old: &[String], new: &[String]) {
        let kept: Vec<_> = new.iter().filter(|n| old.contains(n)).collect();
        if !kept.into_iter().eq(old.iter()) {
            self.0.push(format!("{what}: removed or reordered"));
        }
    }

    /// A list whose order has no meaning.
    fn set(&mut self, what: impl Display, old: &[String], new: &[String]) {
        if old.iter().any(|name| !new.contains(name)) {
            self.0.push(format!("{what}: entries removed"));
        }
    }
}

pub fn rig(old: &Rig, new: &Rig) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("default_pose", &old.default_pose, &new.default_pose);
    changes.same("root", &old.root, &new.root);
    changes.same("head", &old.head, &new.head);
    changes.entries(
        "pose",
        &old.poses,
        &new.poses,
        |c, name, old, new| c.same(format!("pose `{name}`"), old, new),
        |c, name, pose| {
            if pose.fallback.is_none() {
                let message = format!("pose `{name}`: added without `fallback`");
                c.0.push(message);
            }
        },
    );
    changes.entries(
        "shared color",
        &old.shared_colors,
        &new.shared_colors,
        |_, _, _, _| {},
        |_, _, _| {},
    );
    changes.list("tiers", &old.wear.tiers, &new.wear.tiers);
    changes.set("regions", &old.wear.regions, &new.wear.regions);
    // Components of a kind need `shapes` once another kind refers to it in `fits`
    let has_shapes = |name: &String| old.kinds.values().any(|k| k.fits.as_ref() == Some(name));
    changes.entries("kind", &old.kinds, &new.kinds, kind, |c, name, added| {
        if let Some(base) = &added.fits
            && old.kinds.contains_key(base)
            && !has_shapes(base)
        {
            let message =
                format!("kind `{name}`: existing components of `{base}` have no `shapes`");
            c.0.push(message);
        }
    });
    changes.0
}

fn kind(changes: &mut Changes, name: &str, old: &Kind, new: &Kind) {
    changes.same(
        format!("`by_pose` of kind `{name}`"),
        &old.by_pose,
        &new.by_pose,
    );
    changes.same(format!("`fits` of kind `{name}`"), &old.fits, &new.fits);
    changes.set(
        format!("`states` of kind `{name}`"),
        &old.states,
        &new.states,
    );
    match (&old.wearable, &new.wearable) {
        (Some(old), Some(new)) => changes.set(format!("`wearable` of kind `{name}`"), old, new),
        (old, new) => changes.same(format!("`wearable` of kind `{name}`"), old, new),
    }
    match (&old.tiers, &new.tiers) {
        (Some(old), Some(new)) => changes.set(format!("`tiers` of kind `{name}`"), old, new),
        (old, new) => changes.same(format!("`tiers` of kind `{name}`"), old, new),
    }
    changes.entries(
        &format!("kind `{name}`, slot"),
        &old.slots,
        &new.slots,
        |c, slot, old, new| {
            let what = format!("kind `{name}`, slot `{slot}`");
            c.same(format!("{what}, `count`"), &old.count, &new.count);
            c.set(format!("{what}, `accepts`"), &old.accepts, &new.accepts);
        },
        |c, slot, def| {
            if def.count == Count::One {
                let message = format!("kind `{name}`, slot `{slot}`: added as a required slot");
                c.0.push(message);
            }
        },
    );
}

/// Where to find what the new version refers to.
struct Packages<'a> {
    new: &'a PackageData,
    library: &'a Library,
}

impl<'a> Packages<'a> {
    fn find<T>(
        &self,
        id: &DataId,
        data: impl Fn(&'a PackageData) -> &'a BTreeMap<String, T>,
    ) -> Option<&'a T> {
        let manifest = &self.new.manifest;
        let package = id.package();
        let package = if package.without_series() == manifest.id {
            self.new
        } else if package.series().is_some() {
            self.library.package(package)?
        } else {
            let version = manifest.dependencies.get(package)?;
            self.library.package(&package.at(version.series()))?
        };
        data(package).get(id.name())
    }

    fn kind(&self, component: &Component) -> Option<&'a Kind> {
        let rig = self.find(&component.rig, |p| &p.rigs)?;
        rig.kinds.get(&component.kind)
    }
}

/// Components of other packages must match the templates.
fn shape(
    (old, old_drawings): (&Shape, &Drawings),
    (new, new_drawings): (&Shape, &Drawings),
) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("rig", &old.rig, &new.rig);
    changes.same("kind", &old.kind, &new.kind);
    for (view, poses) in &new.templates {
        for (pose, directions) in poses {
            for (direction, new) in directions {
                let what = format!("template of `{pose}`, `{direction}` for `{view}`");
                let before = old.templates.get(view).and_then(|poses| poses.get(pose));
                let Some(old) = before.and_then(|directions| directions.get(direction)) else {
                    changes.0.push(format!("{what}: added"));
                    continue;
                };
                let frames = frames(old, old_drawings).max(frames(new, new_drawings));
                let same = (0..frames.min(limits::FRAMES)).all(|frame| {
                    solid(old_drawings, &[old], frame) == solid(new_drawings, &[new], frame)
                });
                if !same {
                    changes.0.push(format!("{what}: outline changed"));
                }
            }
        }
    }
    changes.0
}

/// How many frames a picture tells apart. Its lists have one item for each frame of the pose, or
/// a single one for all of them.
fn frames(picture: &Picture, drawings: &Drawings) -> u32 {
    let Some(frames) = picture.frames() else {
        return 1;
    };
    let numbers = match &frames.order {
        Some(order) => order.len(),
        None => drawings.get(&frames.name).map_or(1, Vec::len),
    };
    u32::try_from(numbers.max(frames.at.len())).unwrap_or(u32::MAX)
}

/// Looks must stay valid and drawable, in the same poses.
fn component(old: &Component, new: &Component, packages: &Packages) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("rig", &old.rig, &new.rig);
    changes.same("kind", &old.kind, &new.kind);
    match (&old.wear, &new.wear) {
        (Some(old), Some(new)) => {
            changes.same("`tier` of `wear`", &old.tier, &new.tier);
            for region in new.regions.iter().filter(|r| !old.regions.contains(r)) {
                let message = format!("region `{region}`: added to `wear`");
                changes.0.push(message);
            }
        }
        (old, new) => changes.same("wear", old, new),
    }
    // The first shape with matching art is used
    if !new.shapes.starts_with(&old.shapes) {
        let message = "`shapes`: removed, reordered, or added before an existing one";
        changes.0.push(message.to_owned());
    }
    for (view, old) in &old.views {
        match new.views.get(view) {
            Some(art) => changes.art(view, old, art, packages, || packages.kind(new)),
            None => changes.0.push(format!("view `{view}`: removed")),
        }
    }
    // Extra art refers to areas by index, and looks by name
    for (index, old) in &old.areas {
        match new.areas.get(index) {
            Some(new) => {
                changes.same(format!("`name` of area `{index}`"), &old.name, &new.name);
                changes.same(
                    format!("`shared` of area `{index}`"),
                    &old.shared,
                    &new.shared,
                );
            }
            None => changes.0.push(format!("area `{index}`: removed")),
        }
    }
    changes.0
}

/// Looks choose it for a component and a view.
fn extra_art(old: &ExtraArt, new: &ExtraArt, packages: &Packages) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("component", &old.component, &new.component);
    changes.same("view", &old.view, &new.view);
    if changes.0.is_empty() {
        changes.art(&new.view, &old.art, &new.art, packages, || {
            packages.kind(packages.find(&new.component, |p| &p.components)?)
        });
    }
    changes.0
}

impl Changes {
    /// Compares the art for one view, for each shape and not by the place in the list.
    fn art<'a>(
        &mut self,
        view: &DataId,
        old: &Art,
        new: &Art,
        packages: &Packages<'a>,
        kind: impl Fn() -> Option<&'a Kind>,
    ) {
        let after = by_shape(new);
        for (shape, old) in by_shape(old) {
            let mut what = format!("view `{view}`");
            if let Some(shape) = shape {
                what = format!("{what}, shape `{shape}`");
            }
            let Some(new) = after.get(&shape) else {
                self.0.push(format!("{what}: art removed"));
                continue;
            };
            if !may_lose_poses(old, new) {
                continue;
            }
            let found = kind().zip(packages.find(view, |p| &p.views));
            let Some((kind, view)) = found else {
                let message = "has art for fewer poses, which cannot be checked without the \
                               packages of the rig, the view and the component";
                self.0.push(format!("{what}: {message}"));
                continue;
            };
            // Other kinds use `default_pose` only for themselves
            if !kind.by_pose {
                continue;
            }
            for pose in view.poses.keys() {
                if supports(old, pose) && !supports(new, pose) {
                    self.0.push(format!("{what}: pose `{pose}` removed"));
                }
            }
        }
    }
}

/// The art for each shape. Art of kinds without `fits` has no shape.
fn by_shape<'a>(art: &'a Art) -> BTreeMap<Option<&'a DataId>, &'a ArtDef> {
    match art {
        Art::Common(def) => [(None, def)].into(),
        Art::ByShape(defs) => {
            let shapes = |def: &'a ArtDef| def.shapes.iter().map(move |shape| (Some(shape), def));
            defs.iter().flat_map(shapes).collect()
        }
    }
}

/// Whether the whole character can be drawn in the pose, as far as this art decides it. Art
/// without parts has nothing to draw, so it supports every pose.
fn supports(def: &ArtDef, pose: &str) -> bool {
    def.parts.iter().all(|part| part.art.contains_key(pose))
}

/// Whether some pose may be missing, judged without the rig and the view.
fn may_lose_poses(old: &ArtDef, new: &ArtDef) -> bool {
    match old.parts.first() {
        Some(part) => (part.art.keys()).any(|pose| supports(old, pose) && !supports(new, pose)),
        None => !new.parts.is_empty(),
    }
}

pub fn view(old: &View, new: &View) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("rig", &old.rig, &new.rig);
    changes.same("style", &old.style, &new.style);
    changes.same("canvas", &old.canvas, &new.canvas);
    changes.same("ground", &old.ground, &new.ground);
    changes.same("neck", &old.neck, &new.neck);
    let omits = |v: &View| v.omits.iter().cloned().collect::<BTreeSet<_>>();
    changes.same("omits", &omits(old), &omits(new));
    changes.same(
        "default_pose_only",
        &old.default_pose_only,
        &new.default_pose_only,
    );
    changes.entries(
        "crop",
        &old.crops,
        &new.crops,
        |c, name, old, new| c.same(format!("crop `{name}`"), old, new),
        |_, _, _| {},
    );
    let none = Map::new();
    for (kind, old) in &old.anchors {
        changes.entries(
            &format!("`anchors` of `{kind}`, slot"),
            old,
            new.anchors.get(kind).unwrap_or(&none),
            |c, slot, old, new| c.same(format!("`anchors` of `{kind}`, slot `{slot}`"), old, new),
            |_, _, _| {},
        );
    }
    for (direction, old) in &old.directions {
        match new.directions.get(direction) {
            Some(new) => layers(&mut changes, &format!("direction `{direction}`"), old, new),
            None => changes.0.push(format!("direction `{direction}`: removed")),
        }
    }
    for (direction, def) in &new.directions {
        if !old.directions.contains_key(direction) && matches!(def, DirectionDef::Layers(_)) {
            let message = format!("direction `{direction}`: added without `Mirror`");
            changes.0.push(message);
        }
    }
    changes.entries(
        "pose",
        &old.poses,
        &new.poses,
        |c, name, old, new| {
            let what = format!("pose `{name}`");
            let timing = |p: &charasprite_format::ViewPose| (p.frames, p.frame_ms, p.playback);
            c.same(format!("{what}, frames"), &timing(old), &timing(new));
            c.same(format!("{what}, `ground`"), &old.ground, &new.ground);
            if !old.directions.keys().eq(new.directions.keys()) {
                c.0.push(format!("{what}, `directions`: changed"));
            }
            for (direction, old) in &old.directions {
                if let Some(new) = new.directions.get(direction) {
                    layers(c, &format!("{what}, direction `{direction}`"), old, new);
                }
            }
        },
        // Validation ensures that the view has every rig pose without `fallback`, so additions always have one
        |_, _, _| {},
    );
    changes.0
}

fn layers(changes: &mut Changes, what: &str, old: &DirectionDef, new: &DirectionDef) {
    let (DirectionDef::Layers(old), DirectionDef::Layers(new)) = (old, new) else {
        return changes.same(what, old, new);
    };
    let kept = new.iter().filter(|l| old.iter().any(|o| o.name == l.name));
    if !kept.eq(old.iter()) {
        changes.0.push(format!("{what}: existing layers changed"));
    }
}
