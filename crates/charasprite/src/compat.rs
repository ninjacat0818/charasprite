//! 公開済みの版と比べて、同じIDのまま出してよい変更かを調べる。
//!
//! 仕様書の「Compatible changes」にない変更は、すべて破壊的とみなす。
//! 名前の意味が変わったかどうかは分からない。

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Display,
};

use charasprite_format::{Count, DirectionDef, Kind, Map, Rig, View};

use crate::PackageData;

/// 破壊的な変更の一覧。空なら互換。
pub fn package(old: &PackageData, new: &PackageData) -> Vec<String> {
    let mut found = Vec::new();
    let (before, after) = (old.manifest.version, new.manifest.version);
    if old.manifest.id != new.manifest.id {
        found.push("パッケージのIDが違います".to_owned());
    }
    if after <= before {
        found.push(format!("版が {before} から上がっていません"));
    }
    // メジャー版を上げれば、IDを削除できる
    if after.major == before.major {
        macro_rules! removed {
            ($($field:ident)*) => {$(
                for name in old.$field.keys().filter(|n| !new.$field.contains_key(*n)) {
                    found.push(format!("{}/{name}: 削除されています", stringify!($field)));
                }
            )*};
        }
        removed!(rigs views body_types head_types palettes components arts);
    }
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
    found
}

#[derive(Default)]
struct Changes(Vec<String>);

impl Changes {
    fn same<T: PartialEq>(&mut self, what: impl Display, old: &T, new: &T) {
        if old != new {
            self.0.push(format!("{what} が変わっています"));
        }
    }

    /// 既存のものを残しているか調べ、新旧の組を渡す。追加分は `added` に渡す。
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
                None => self.0.push(format!("{what} `{name}` が削除されています")),
            }
        }
        for (name, value) in new.iter().filter(|(name, _)| !old.contains_key(*name)) {
            added(self, name, value);
        }
    }

    /// 追加だけを認める一覧。元の並び順も保たれているか調べる。
    fn list(&mut self, what: impl Display, old: &[String], new: &[String]) {
        let kept: Vec<_> = new.iter().filter(|n| old.contains(n)).collect();
        if !kept.into_iter().eq(old.iter()) {
            self.0
                .push(format!("{what} が削除されたか、順序が変わっています"));
        }
    }

    /// 順序に意味のない一覧。
    fn set(&mut self, what: impl Display, old: &[String], new: &[String]) {
        if old.iter().any(|name| !new.contains(name)) {
            self.0.push(format!("{what} から削除されています"));
        }
    }
}

pub fn rig(old: &Rig, new: &Rig) -> Vec<String> {
    let mut changes = Changes::default();
    changes.same("default_pose", &old.default_pose, &new.default_pose);
    changes.same("root", &old.root, &new.root);
    changes.same("head", &old.head, &new.head);
    changes.entries(
        "ポーズ",
        &old.poses,
        &new.poses,
        |c, name, old, new| c.same(format!("ポーズ `{name}`"), old, new),
        |c, name, pose| {
            if pose.fallback.is_none() {
                let message = format!("`fallback` のないポーズ `{name}` が追加されています");
                c.0.push(message);
            }
        },
    );
    changes.entries(
        "色のグループ",
        &old.color_groups,
        &new.color_groups,
        |c, name, old, new| c.same(format!("色のグループ `{name}`"), old, new),
        |_, _, _| {},
    );
    changes.list("段", &old.wear.tiers, &new.wear.tiers);
    changes.set("占有部位", &old.wear.regions, &new.wear.regions);
    changes.entries("種類", &old.kinds, &new.kinds, kind, |_, _, _| {});
    changes.0
}

fn kind(changes: &mut Changes, name: &str, old: &Kind, new: &Kind) {
    let flags = |k: &Kind| (k.by_pose, k.by_body, k.by_head);
    changes.same(format!("種類 `{name}` の `by_*`"), &flags(old), &flags(new));
    changes.set(
        format!("種類 `{name}` の `states`"),
        &old.states,
        &new.states,
    );
    match (&old.wearable, &new.wearable) {
        (Some(old), Some(new)) => changes.set(format!("種類 `{name}` の `wearable`"), old, new),
        (old, new) => changes.same(format!("種類 `{name}` の `wearable`"), old, new),
    }
    match (&old.tiers, &new.tiers) {
        (Some(old), Some(new)) => changes.set(format!("種類 `{name}` の `tiers`"), old, new),
        (old, new) => changes.same(format!("種類 `{name}` の `tiers`"), old, new),
    }
    changes.entries(
        &format!("種類 `{name}` のスロット"),
        &old.slots,
        &new.slots,
        |c, slot, old, new| {
            let what = format!("種類 `{name}` のスロット `{slot}`");
            c.same(format!("{what} の `count`"), &old.count, &new.count);
            c.set(format!("{what} の `accepts`"), &old.accepts, &new.accepts);
        },
        |c, slot, def| {
            if def.count == Count::One {
                let message =
                    format!("種類 `{name}` に、必須のスロット `{slot}` が追加されています");
                c.0.push(message);
            }
        },
    );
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
        "切り抜き",
        &old.crops,
        &new.crops,
        |c, name, old, new| c.same(format!("切り抜き `{name}`"), old, new),
        |_, _, _| {},
    );
    let none = Map::new();
    for (kind, old) in &old.anchors {
        changes.entries(
            &format!("`{kind}` の `anchors`"),
            old,
            new.anchors.get(kind).unwrap_or(&none),
            |c, slot, old, new| c.same(format!("`{kind}` の `{slot}` の `anchors`"), old, new),
            |_, _, _| {},
        );
    }
    for (direction, old) in &old.directions {
        match new.directions.get(direction) {
            Some(new) => layers(&mut changes, &format!("向き `{direction}`"), old, new),
            None => changes
                .0
                .push(format!("向き `{direction}` が削除されています")),
        }
    }
    for (direction, def) in &new.directions {
        if !old.directions.contains_key(direction) && matches!(def, DirectionDef::Layers(_)) {
            let message = format!("`Mirror` でない向き `{direction}` が追加されています");
            changes.0.push(message);
        }
    }
    changes.entries(
        "ポーズ",
        &old.poses,
        &new.poses,
        |c, name, old, new| {
            let what = format!("ポーズ `{name}`");
            let timing = |p: &charasprite_format::ViewPose| (p.frames, p.frame_ms, p.playback);
            c.same(format!("{what} のフレーム"), &timing(old), &timing(new));
            c.same(format!("{what} の `ground`"), &old.ground, &new.ground);
            if !old.directions.keys().eq(new.directions.keys()) {
                c.0.push(format!("{what} の `directions` が変わっています"));
            }
            for (direction, old) in &old.directions {
                if let Some(new) = new.directions.get(direction) {
                    layers(c, &format!("{what} の向き `{direction}`"), old, new);
                }
            }
        },
        // `fallback` のないポーズは、骨組みの検証でそろっているので、追加分は必ず `fallback` がある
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
        changes
            .0
            .push(format!("{what} の既存のレイヤーが変わっています"));
    }
}
