//! Checks whether the version bump fits the changes, compared to the published version.
//!
//! Raising the major version (the minor version for `0.x`) allows any change. Otherwise, every change not listed under "Compatible changes" in the specification is regarded as breaking.
//! Whether the meaning of a name has changed cannot be detected.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
};

use charasprite_format::{Component, Count, DirectionDef, Kind, Map, Rig, View};

use crate::PackageData;

/// Changes that the version bump does not allow. If empty, the package can be published as is.
pub fn package(old: &PackageData, new: &PackageData) -> Vec<String> {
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
    for (name, old) in &old.shapes {
        if let Some(new) = new.shapes.get(name)
            && (&old.rig, &old.kind) != (&new.rig, &new.kind)
        {
            found.push(format!("shapes/{name}: `rig` or `kind` changed"));
        }
    }
    for (name, old) in &old.components {
        if let Some(new) = new.components.get(name) {
            found.extend(
                component(old, new)
                    .into_iter()
                    .map(|m| format!("components/{name}: {m}")),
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

/// Extra art refers to areas by index, and characters by name.
pub fn component(old: &Component, new: &Component) -> Vec<String> {
    let mut changes = Changes::default();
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
