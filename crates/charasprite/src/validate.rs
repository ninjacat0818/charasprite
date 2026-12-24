//! パッケージの中身の検証。仕様書の「Validation」に対応する。

use std::collections::{BTreeMap, BTreeSet};

use charasprite_format::{
    Art, ArtDef, ByPose, Component, Count, DataId, Direction, DirectionDef, ExtraArt, Images, Kind,
    Mask, Offset, Origin, OutlineType, PackageId, Palette, Part, Picture, Rig, Shape, Style, View,
};

use crate::{
    Library, Problem,
    images::{self, ImageCache, limits},
    library::PackageData,
};

pub(crate) struct Report {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

/// `library` に加えたばかりのパッケージを調べる。
pub(crate) fn package(library: &Library, id: &PackageId) -> Report {
    let data = library.package(id).expect("加えたばかり");
    let mut check = Check {
        library,
        id,
        data,
        file: String::new(),
        images: ImageCache::default(),
        report: Report {
            errors: Vec::new(),
            warnings: Vec::new(),
        },
    };
    macro_rules! each {
        ($field:ident, $method:ident) => {
            for (name, item) in &data.$field {
                check.file = format!("{}/{name}.ron", stringify!($field));
                check.$method(item);
            }
        };
    }
    each!(rigs, rig);
    each!(views, view);
    each!(body_types, outline_type);
    each!(head_types, head_type);
    each!(palettes, palette);
    each!(components, component);
    each!(arts, extra_art);
    check.report
}

struct Check<'a> {
    library: &'a Library,
    id: &'a PackageId,
    data: &'a PackageData,
    /// 調べているファイル。
    file: String,
    images: ImageCache,
    report: Report,
}

/// 書式を付けてエラーを加える。
macro_rules! bad {
    ($check:expr, $($arg:tt)*) => { $check.error(format!($($arg)*)) };
}

impl<'a> Check<'a> {
    fn problem(&self, message: String) -> Problem {
        Problem {
            package: self.id.to_string(),
            file: self.file.clone(),
            message,
        }
    }

    fn error(&mut self, message: String) {
        let problem = self.problem(message);
        // 同じシートを何度も使うと同じ問題が並ぶので、まとめる
        if !self.report.errors.contains(&problem) {
            self.report.errors.push(problem);
        }
    }

    fn warn(&mut self, message: String) {
        let problem = self.problem(message);
        if !self.report.warnings.contains(&problem) {
            self.report.warnings.push(problem);
        }
    }

    /// 参照先を探す。見つからなければエラーにする。
    fn find<T>(
        &mut self,
        what: &str,
        id: &DataId,
        get: impl Fn(&'a Library, &DataId) -> Option<&'a T>,
    ) -> Option<&'a T> {
        let package = id.package();
        if package != self.id && !self.data.manifest.requires.contains_key(package) {
            bad!(
                self,
                "`{id}` を使うには、`requires` に `{package}` が必要です"
            );
            return None;
        }
        let found = get(self.library, id);
        if found.is_none() {
            bad!(self, "{what} `{id}` がありません");
        }
        found
    }

    fn known<'n>(
        &mut self,
        what: &str,
        names: impl IntoIterator<Item = &'n String>,
        known: impl Fn(&str) -> bool,
    ) {
        for name in names {
            if !known(name) {
                bad!(self, "{what} `{name}` は定義されていません");
            }
        }
    }

    fn unique<T: Ord + std::fmt::Display>(&mut self, what: &str, names: impl Iterator<Item = T>) {
        let mut seen = BTreeSet::new();
        for name in names {
            let text = name.to_string();
            if !seen.insert(name) {
                bad!(self, "{what} `{text}` が重複しています");
            }
        }
    }

    fn rig(&mut self, rig: &Rig) {
        match rig.poses.get(&rig.default_pose) {
            None => bad!(
                self,
                "`default_pose` の `{}` がありません",
                rig.default_pose
            ),
            Some(pose) if pose.fallback.is_some() => {
                bad!(self, "`default_pose` には `fallback` を書けません");
            }
            Some(_) => {}
        }
        for (name, pose) in &rig.poses {
            self.known("ポーズ", &pose.fallback, |n| rig.poses.contains_key(n));
            let mut next = pose.fallback.as_ref();
            for _ in 0..rig.poses.len() {
                next = next.and_then(|n| rig.poses.get(n)?.fallback.as_ref());
            }
            if next.is_some() {
                bad!(self, "ポーズ `{name}` の `fallback` が循環しています");
            }
        }
        for (name, group) in &rig.color_groups {
            if group.size == 0 {
                bad!(self, "色のグループ `{name}` の `size` が0です");
            }
        }
        self.unique("段", rig.wear.tiers.iter());
        self.unique("占有部位", rig.wear.regions.iter());
        let has_kind = |n: &str| rig.kinds.contains_key(n);
        self.known("種類", [&rig.root], has_kind);
        self.known("種類", &rig.head, has_kind);
        for (name, kind) in &rig.kinds {
            if kind.by_body && kind.by_head {
                bad!(
                    self,
                    "種類 `{name}` に `by_body` と `by_head` を同時に指定できません"
                );
            }
            if kind.by_head && rig.head.is_none() {
                bad!(
                    self,
                    "`head` がないので、種類 `{name}` に `by_head` を使えません"
                );
            }
            if kind.tiers.is_some() && kind.wearable.is_none() {
                bad!(
                    self,
                    "種類 `{name}` は `wearable` がないので、`tiers` を使えません"
                );
            }
            let wear = &rig.wear;
            self.known("占有部位", kind.wearable.iter().flatten(), |n| {
                wear.regions.iter().any(|r| r == n)
            });
            self.known("段", kind.tiers.iter().flatten(), |n| {
                wear.tiers.iter().any(|t| t == n)
            });
            for slot in kind.slots.values() {
                self.known("種類", &slot.accepts, has_kind);
            }
        }
        // 必須スロットが循環していれば、いつまでも組み立て終わらない
        let mut finite = BTreeSet::new();
        loop {
            let before = finite.len();
            for (name, kind) in &rig.kinds {
                let mut required = kind.slots.values().filter(|s| s.count == Count::One);
                if required.all(|s| s.accepts.iter().any(|a| finite.contains(a))) {
                    finite.insert(name.clone());
                }
            }
            if finite.len() == before {
                break;
            }
        }
        for name in rig.kinds.keys().filter(|name| !finite.contains(*name)) {
            bad!(self, "種類 `{name}` の必須スロットを満たせません");
        }
        // 頭を通らずに届く種類は、頭の型を選べない
        let mut outside = BTreeSet::new();
        let mut next = vec![&rig.root];
        while let Some(name) = next.pop() {
            if rig.head.as_ref() == Some(name) || !outside.insert(name) {
                continue;
            }
            if let Some(kind) = rig.kinds.get(name) {
                if kind.by_head && rig.head.is_some() {
                    bad!(
                        self,
                        "`by_head` の種類 `{name}` を、頭の外に置けてしまいます"
                    );
                }
                next.extend(kind.slots.values().flat_map(|slot| &slot.accepts));
            }
        }
    }

    fn view(&mut self, view: &View) {
        let Some(rig) = self.find("骨組み", &view.rig, Library::rig) else {
            return;
        };
        for (name, pose) in &rig.poses {
            let needed = if view.default_pose_only {
                *name == rig.default_pose
            } else {
                pose.fallback.is_none()
            };
            let written = view.poses.contains_key(name);
            if needed && !written {
                bad!(self, "ポーズ `{name}` がありません");
            }
            if view.default_pose_only && !needed && written {
                bad!(
                    self,
                    "`default_pose_only` のビューに、ポーズ `{name}` は書けません"
                );
            }
        }
        self.known("種類", &view.omits, |n| rig.kinds.contains_key(n));
        self.unique("`omits` の種類", view.omits.iter());
        for name in &view.omits {
            if *name == rig.root || rig.head.as_ref() == Some(name) {
                bad!(self, "根と頭の種類 `{name}` は、`omits` に書けません");
            }
        }
        self.known("ポーズ", view.poses.keys(), |n| {
            rig.poses.contains_key(n)
        });
        let (width, height) = view.canvas;
        let size = 1..=limits::IMAGE_SIZE;
        if !size.contains(&width) || !size.contains(&height) {
            bad!(self, "`canvas` の大きさが範囲外です");
            return;
        }
        if view.neck.is_some() != rig.head.is_some() {
            bad!(self, "`neck` は、骨組みに `head` があるときだけ必要です");
        }
        if view.ground.is_none() && view.poses.values().any(|p| p.ground.is_some()) {
            bad!(
                self,
                "`ground` のないビューでは、ポーズにも `ground` を書けません"
            );
        }
        for (name, crop) in &view.crops {
            let size = 1..=limits::OUTPUT_SIZE;
            if !size.contains(&crop.size.0) || !size.contains(&crop.size.1) {
                bad!(self, "切り抜き `{name}` の大きさが範囲外です");
            }
            self.positions(&[crop.at]);
            if crop.origin == Origin::Neck && view.neck.is_none() {
                bad!(self, "切り抜き `{name}` の `Neck` には、`neck` が必要です");
            }
        }
        let mut points = Vec::new();
        points.extend(view.ground.map(|p| ("ground", p)));
        points.extend(view.neck.map(|p| ("neck", p)));
        points.extend(
            view.poses
                .values()
                .filter_map(|p| Some(("ground", p.ground?))),
        );
        for (kind, slots) in &view.anchors {
            self.known("種類", [kind], |n| rig.kinds.contains_key(n));
            if let Some(kind) = rig.kinds.get(kind) {
                self.known("スロット", slots.keys(), |n| kind.slots.contains_key(n));
            }
            points.extend(slots.values().map(|p| ("anchors", *p)));
        }
        for (what, (x, y)) in points {
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                bad!(self, "`{what}` の ({x}, {y}) がキャンバスの外です");
            }
        }
        if view.directions.is_empty() {
            bad!(self, "向きがありません");
        }
        let mut names: Option<BTreeSet<&str>> = None;
        let poses = view.poses.iter();
        let maps = std::iter::once((None, &view.directions))
            .chain(poses.map(|(name, pose)| (Some(name.as_str()), &pose.directions)));
        for (pose, map) in maps {
            for (direction, def) in map {
                let side = matches!(direction, Direction::Left | Direction::Right);
                if view.style == Style::SideView && !side {
                    bad!(self, "`SideView` では向き `{direction}` を使えません");
                }
                if !view.directions.contains_key(direction) {
                    bad!(self, "向き `{direction}` が `directions` にありません");
                }
                match def {
                    DirectionDef::Layers(layers) => {
                        self.unique("レイヤー", layers.iter().map(|l| l.name.as_str()));
                        if layers.windows(2).any(|w| w[0].elevation > w[1].elevation) {
                            bad!(
                                self,
                                "`{direction}` の `elevation` が、奥から手前へ減っています"
                            );
                        }
                        let set: BTreeSet<_> = layers.iter().map(|l| l.name.as_str()).collect();
                        if *names.get_or_insert_with(|| set.clone()) != set {
                            bad!(self, "`{direction}` のレイヤーの名前が、他の向きと違います");
                        }
                    }
                    DirectionDef::Mirror(_) => {}
                }
            }
            for direction in view.directions.keys() {
                let get = |d| view.direction(pose.unwrap_or_default(), d);
                if let Some(DirectionDef::Mirror(source)) = get(*direction)
                    && !matches!(get(*source), Some(DirectionDef::Layers(_)))
                {
                    bad!(
                        self,
                        "`{direction}` の `Mirror` の参照先 `{source}` が `Layers` ではありません"
                    );
                }
            }
        }
        for (name, pose) in &view.poses {
            if !(1..=limits::FRAMES).contains(&pose.frames) {
                bad!(self, "ポーズ `{name}` の `frames` が範囲外です");
            }
            if pose.frames > 1 && pose.frame_ms.unwrap_or(0) == 0 {
                bad!(self, "ポーズ `{name}` には、1以上の `frame_ms` が必要です");
            }
            if *name == rig.default_pose && pose.frames != 1 {
                bad!(self, "`default_pose` は1フレームにします");
            }
        }
    }

    fn head_type(&mut self, outline: &OutlineType) {
        self.outline_type(outline);
        if self
            .library
            .rig(&outline.rig)
            .is_some_and(|rig| rig.head.is_none())
        {
            bad!(self, "`head` のない骨組みに、頭の型は作れません");
        }
    }

    fn outline_type(&mut self, outline: &OutlineType) {
        self.find("骨組み", &outline.rig, Library::rig);
        for (id, images) in &outline.templates {
            let Some(view) = self.find("ビュー", id, Library::view) else {
                continue;
            };
            if view.rig != outline.rig {
                bad!(self, "ビュー `{id}` は別の骨組みのものです");
                continue;
            }
            self.images(view, images, &[], false);
        }
    }

    fn palette(&mut self, palette: &Palette) {
        let Some(rig) = self.find("骨組み", &palette.rig, Library::rig) else {
            return;
        };
        match rig.color_groups.get(&palette.group) {
            None => bad!(
                self,
                "色のグループ `{}` は定義されていません",
                palette.group
            ),
            Some(group) if group.size != palette.colors.len() => bad!(
                self,
                "色数が {} ですが、グループ `{}` は {} です",
                palette.colors.len(),
                palette.group,
                group.size
            ),
            Some(_) => {}
        }
        let colors = palette.colors.iter().map(|c| c.luminance());
        if !colors.is_sorted() {
            self.warn("色が暗い順ではありません".to_owned());
        }
    }

    fn component(&mut self, component: &'a Component) {
        let Some(rig) = self.find("骨組み", &component.rig, Library::rig) else {
            return;
        };
        let Some(kind) = rig.kinds.get(&component.kind) else {
            bad!(self, "種類 `{}` は定義されていません", component.kind);
            return;
        };
        self.known_license(&component.license);
        match (&kind.wearable, &component.wear) {
            (Some(regions), Some(wear)) => {
                let tiers = kind.tiers.as_ref().unwrap_or(&rig.wear.tiers);
                if !tiers.contains(&wear.tier) {
                    bad!(
                        self,
                        "種類 `{}` は段 `{}` を使えません",
                        component.kind,
                        wear.tier
                    );
                }
                for region in wear.regions.iter().filter(|r| !regions.contains(r)) {
                    bad!(
                        self,
                        "種類 `{}` は部位 `{region}` を占有できません",
                        component.kind
                    );
                }
                self.unique("占有部位", wear.regions.iter());
            }
            (Some(_), None) => bad!(self, "種類 `{}` には `wear` が必要です", component.kind),
            (None, Some(_)) => bad!(self, "種類 `{}` に `wear` は書けません", component.kind),
            (None, None) => {}
        }
        let is_root = component.kind == rig.root;
        let is_head = rig.head.as_ref() == Some(&component.kind);
        self.satisfied(
            "body_types",
            "体型",
            component,
            is_root,
            &component.body_types,
        );
        self.satisfied(
            "head_types",
            "頭の型",
            component,
            is_head,
            &component.head_types,
        );
        let mut bases = BTreeMap::new();
        for (name, slot) in &component.colors {
            self.known("色のグループ", [&slot.group], |n| {
                rig.color_groups.contains_key(n)
            });
            let Some(palette) = self.find("パレット", &slot.base, Library::palette) else {
                continue;
            };
            if palette.rig != component.rig || palette.group != slot.group {
                bad!(
                    self,
                    "`{}` は、グループ `{}` のパレットではありません",
                    slot.base,
                    slot.group
                );
            }
            for color in &palette.colors {
                if let Some(other) = bases.insert(*color, name) {
                    bad!(
                        self,
                        "`base` の色 `{color}` が、`{other}` と `{name}` で重複しています"
                    );
                }
            }
        }
        for (id, art) in &component.views {
            self.art(component, kind, rig, id, art);
        }
    }

    fn known_license(&mut self, license: &Option<String>) {
        if license.as_ref().is_some_and(|l| l.trim().is_empty()) {
            bad!(self, "`license` が空です");
        }
    }

    fn satisfied(
        &mut self,
        field: &str,
        what: &str,
        component: &Component,
        needed: bool,
        types: &[DataId],
    ) {
        if needed == types.is_empty() {
            let verb = if needed {
                "必要です"
            } else {
                "書けません"
            };
            bad!(self, "種類 `{}` に `{field}` は{verb}", component.kind);
        }
        self.types(what, &component.rig, types, field == "body_types");
    }

    fn types(&mut self, what: &str, rig: &DataId, types: &[DataId], body: bool) {
        self.unique(what, types.iter());
        for id in types {
            let get = if body {
                Library::body_type
            } else {
                Library::head_type
            };
            if let Some(found) = self.find(what, id, get)
                && found.rig != *rig
            {
                bad!(self, "{what} `{id}` は別の骨組みのものです");
            }
        }
    }

    fn extra_art(&mut self, extra: &'a ExtraArt) {
        self.known_license(&extra.license);
        let Some(component) = self.find("コンポーネント", &extra.component, Library::component)
        else {
            return;
        };
        // 登録済みのコンポーネントなので、骨組みと種類はある
        if let Some(rig) = self.library.rig(&component.rig)
            && let Some(kind) = rig.kinds.get(&component.kind)
        {
            self.art(component, kind, rig, &extra.view, &extra.art);
        }
    }

    fn art(&mut self, component: &Component, kind: &Kind, rig: &Rig, id: &DataId, art: &Art) {
        let Some(view) = self.find("ビュー", id, Library::view) else {
            return;
        };
        if view.rig != component.rig {
            bad!(self, "ビュー `{id}` は別の骨組みのものです");
            return;
        }
        if view.omits.contains(&component.kind) {
            bad!(
                self,
                "ビュー `{id}` は、種類 `{}` を描きません",
                component.kind
            );
            return;
        }
        let form = match art {
            Art::Common(def) => {
                if !def.types.is_empty() {
                    bad!(self, "`Common` に `types` は書けません");
                }
                !kind.by_body && !kind.by_head
            }
            Art::ByBody(_) => kind.by_body,
            Art::ByHead(_) => kind.by_head,
        };
        if !form {
            bad!(self, "絵の書き方が、種類 `{}` に合いません", component.kind);
            return;
        }
        if !matches!(art, Art::Common(_)) {
            let all: Vec<_> = art.defs().iter().flat_map(|d| d.types.clone()).collect();
            if art.defs().is_empty() || art.defs().iter().any(|d| d.types.is_empty()) {
                bad!(self, "`types` が空の絵があります");
            }
            let what = if kind.by_body { "体型" } else { "頭の型" };
            self.types(what, &component.rig, &all, kind.by_body);
        }
        for def in art.defs() {
            self.art_def(kind, rig, view, def);
        }
        self.unused_colors(component, view, art);
        self.templates(component, id, view, art);
    }

    fn art_def(&mut self, kind: &Kind, rig: &Rig, view: &View, def: &ArtDef) {
        let default = [rig.default_pose.clone()];
        let mut required = default.to_vec();
        if kind.by_pose {
            if !view.default_pose_only {
                let poses = rig.poses.iter().filter(|(_, p)| p.fallback.is_none());
                required = poses.map(|(name, _)| name.clone()).collect();
            }
            // `fallback` のあるポーズは、1か所に書いたら全部に書く
            let written = def.parts.iter().flat_map(|p| p.images.keys());
            required.extend(written.cloned());
            required.sort();
            required.dedup();
        }
        self.parts(view, &def.parts, &required);
        self.known("状態", def.states.keys(), |n| {
            kind.states.iter().any(|s| s == n)
        });
        for state in def.states.values() {
            self.parts(view, &state.parts, &default);
        }
        for cover in &def.covers {
            match rig.kinds.get(&cover.target) {
                None => bad!(self, "種類 `{}` は定義されていません", cover.target),
                Some(target) => self.known("状態", &cover.state, |n| {
                    target.states.iter().any(|s| s == n)
                }),
            }
            if cover.state.is_none() && matches!(cover.mask, Mask::Fallback(_)) {
                bad!(self, "`state` のない `covers` には `Always` を使います");
            }
            if let Shape::Images(images) = cover.mask.shape() {
                self.images(view, images, &required, true);
            }
        }
        self.known("スロット", def.offsets.keys(), |n| {
            kind.slots.contains_key(n)
        });
        for (slot, poses) in &def.offsets {
            self.poses(view, &format!("`{slot}` の `offsets`"), poses, &required);
            for (pose, directions) in poses {
                let frames = view.poses.get(pose).map_or(1, |p| p.frames) as usize;
                for offset in directions.values() {
                    let points = match offset {
                        Offset::Fixed(x, y) => &[(*x, *y)][..],
                        Offset::Frames(points) => {
                            if points.len() != frames {
                                bad!(
                                    self,
                                    "`{slot}` の `offsets` の数が、`{pose}` のフレーム数と違います"
                                );
                            }
                            points
                        }
                    };
                    self.positions(points);
                }
            }
        }
    }

    fn positions(&mut self, points: &[(i32, i32)]) {
        let range = -limits::POSITION..=limits::POSITION;
        for (x, y) in points {
            if !range.contains(x) || !range.contains(y) {
                bad!(self, "位置 ({x}, {y}) が範囲外です");
            }
        }
    }

    fn parts(&mut self, view: &View, parts: &[Part], required: &[String]) {
        let layers = view.directions.values().find_map(|def| match def {
            DirectionDef::Layers(layers) => Some(layers),
            DirectionDef::Mirror(_) => None,
        });
        for part in parts {
            self.known("レイヤー", [&part.layer], |n| {
                layers.is_some_and(|layers| layers.iter().any(|l| l.name == n))
            });
            self.images(view, &part.images, required, false);
        }
    }

    /// 必要なポーズと向きがそろい、余計なものがないかを調べる。
    fn poses<T>(&mut self, view: &View, what: &str, map: &ByPose<T>, required: &[String]) {
        for pose in required.iter().filter(|p| !map.contains_key(*p)) {
            bad!(self, "{what}に、ポーズ `{pose}` がありません");
        }
        for (pose, directions) in map {
            if !view.poses.contains_key(pose) {
                bad!(self, "{what}のポーズ `{pose}` は、ビューにありません");
                continue;
            }
            for direction in view.directions.keys() {
                let layers = matches!(
                    view.direction(pose, *direction),
                    Some(DirectionDef::Layers(_))
                );
                if layers && !directions.contains_key(direction) {
                    bad!(
                        self,
                        "{what}の `{pose}` に、向き `{direction}` がありません"
                    );
                }
            }
            for direction in directions.keys() {
                if !view.directions.contains_key(direction) {
                    bad!(self, "{what}の向き `{direction}` は、ビューにありません");
                }
            }
        }
    }

    fn images(&mut self, view: &View, images: &Images, required: &[String], mask: bool) {
        self.poses(view, "絵", images, required);
        for (pose, directions) in images {
            let frames = view.poses.get(pose).map_or(1, |p| p.frames);
            for picture in directions.values() {
                self.picture(view, picture, frames.min(limits::FRAMES), mask);
            }
        }
    }

    fn picture(&mut self, view: &View, picture: &Picture, frames: u32, mask: bool) {
        // 1枚絵は全フレームで同じ
        let frames = match picture {
            Picture::Sheet { .. } => frames,
            _ => 1,
        };
        for frame in 0..frames {
            match images::cell(&self.images, &self.data.dir, view.canvas, picture, frame) {
                Err(message) => {
                    self.error(message);
                    return;
                }
                Ok(None) => return,
                Ok(Some(cell)) => {
                    self.positions(&[cell.at]);
                    if mask && pixels(&cell).any(|(_, _, p)| !matches!(p[3], 0 | 255)) {
                        self.warn("マスクに半透明の部分があります".to_owned());
                    }
                }
            }
        }
    }

    /// `base` の色が、どの絵にも使われていなければ警告する。
    fn unused_colors(&mut self, component: &Component, view: &View, art: &Art) {
        let mut used = BTreeSet::new();
        for def in art.defs() {
            let states = def.states.values().flat_map(|s| &s.parts);
            for part in def.parts.iter().chain(states) {
                for (pose, directions) in &part.images {
                    let frames = view.poses.get(pose).map_or(1, |p| p.frames);
                    for picture in directions.values() {
                        for frame in 0..frames.min(limits::FRAMES) {
                            let dir = &self.data.dir;
                            if let Ok(Some(cell)) =
                                images::cell(&self.images, dir, view.canvas, picture, frame)
                            {
                                used.extend(pixels(&cell).filter(|p| p.2[3] > 0).map(|p| {
                                    let [r, g, b, _] = p.2;
                                    [r, g, b]
                                }));
                            }
                        }
                    }
                }
            }
        }
        for (name, slot) in &component.colors {
            if let Some(palette) = self.library.palette(&slot.base)
                && !palette.colors.iter().any(|c| used.contains(&c.0))
            {
                self.warn(format!("`{name}` の `base` の色が、絵に使われていません"));
            }
        }
    }

    /// 身体と頭の輪郭を、型の見本と比べる。
    fn templates(&mut self, component: &Component, id: &DataId, view: &View, art: &Art) {
        let library = self.library;
        let bodies = component.body_types.iter();
        let bodies = bodies.filter_map(|t| Some((t, library.body_type(t)?)));
        let heads = component.head_types.iter();
        let heads = heads.filter_map(|t| Some((t, library.head_type(t)?)));
        for (type_id, outline) in bodies.chain(heads) {
            let Some(images) = outline.templates.get(id) else {
                continue;
            };
            let Some(owner) = library.package(type_id.package()) else {
                continue;
            };
            for def in art.defs() {
                for (pose, directions) in images {
                    let frames = view.poses.get(pose).map_or(1, |p| p.frames);
                    for (direction, template) in directions {
                        let parts: Vec<_> = def
                            .parts
                            .iter()
                            .filter_map(|p| p.images.get(pose)?.get(direction))
                            .collect();
                        if parts.is_empty() {
                            continue;
                        }
                        let same = (0..frames.min(limits::FRAMES)).all(|frame| {
                            let shape = |dir, pictures: &[&Picture]| {
                                let mut points = BTreeSet::new();
                                for picture in pictures {
                                    let cell = images::cell(
                                        &self.images,
                                        dir,
                                        view.canvas,
                                        picture,
                                        frame,
                                    );
                                    if let Ok(Some(cell)) = cell {
                                        let solid = pixels(&cell).filter(|p| p.2[3] > 0);
                                        points.extend(solid.map(|(x, y, _)| {
                                            (cell.at.0 + x as i32, cell.at.1 + y as i32)
                                        }));
                                    }
                                }
                                points
                            };
                            shape(&self.data.dir, &parts) == shape(&owner.dir, &[template])
                        });
                        if !same {
                            bad!(
                                self,
                                "`{pose}` の `{direction}` の輪郭が、`{type_id}` の見本と違います"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// コマの中の位置と色。
fn pixels(cell: &images::Cell) -> impl Iterator<Item = (u32, u32, [u8; 4])> + '_ {
    let (width, height) = cell.size;
    (0..height).flat_map(move |y| {
        (0..width).map(move |x| {
            let pixel = cell.image.get_pixel(cell.origin.0 + x, cell.origin.1 + y);
            (x, y, pixel.0)
        })
    })
}
