//! Validation of package contents. Corresponds to "Validation" in the specification.

use std::collections::BTreeSet;

use charasprite_format::{
    AreaIndex, Art, ArtDef, ByPose, Component, Count, DataId, Direction, DirectionDef, ExtraArt,
    Frames, GridName, Kind, Mask, MaskShape, Origin, PackageId, Part, Picture, Pictures, Point,
    Rig, Shape, Style, View, is_valid_name,
};

use crate::{
    Drawing, Drawings, Library, Problem,
    library::{PackageData, file_name},
    limits,
};

pub(crate) struct Report {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

/// Checks a package that has just been added to `library`.
pub(crate) fn package(library: &Library, id: &PackageId) -> Report {
    let data: &PackageData = library.package(id).expect("just added");
    let mut check = Check {
        library,
        id,
        drawings: data.drawings("", ""),
        used: BTreeSet::new(),
        folder: String::new(),
        file: String::new(),
        report: Report {
            errors: Vec::new(),
            warnings: Vec::new(),
        },
    };
    macro_rules! each {
        ($field:ident, $method:ident) => {
            for (name, item) in &data.$field {
                check.start(data, stringify!($field), name);
                check.$method(item);
                check.unused();
            }
        };
    }
    each!(rigs, rig);
    each!(views, view);
    each!(shapes, shape);
    each!(components, component);
    each!(arts, extra_art);
    check.report
}

struct Check<'a> {
    library: &'a Library,
    id: &'a PackageId,
    /// The drawings that belong to the file, and those used by its art.
    drawings: &'a Drawings,
    used: BTreeSet<(GridName, usize)>,
    /// Folder of the drawings.
    folder: String,
    /// The file being checked.
    file: String,
    report: Report,
}

/// Adds a formatted error.
macro_rules! bad {
    ($check:expr, $($arg:tt)*) => { $check.error(format!($($arg)*)) };
}

impl<'a> Check<'a> {
    /// Moves on to the next file.
    fn start(&mut self, data: &'a PackageData, folder: &str, name: &str) {
        self.drawings = data.drawings(folder, name);
        self.used.clear();
        self.folder = format!("{folder}/{name}");
        self.file = format!("{folder}/{}", file_name(folder, name));
    }

    /// Warns about the drawings that the file does not use.
    fn unused(&mut self) {
        for (name, drawings) in self.drawings {
            for number in 0..drawings.len() {
                if !self.used.contains(&(name.clone(), number)) {
                    self.file = format!("{}/{name}/{number}.pixels.txt", self.folder);
                    self.warn("not used in the art".to_owned());
                }
            }
        }
    }

    fn problem(&self, message: String) -> Problem {
        Problem {
            package: self.id.folder(),
            file: self.file.clone(),
            message,
        }
    }

    fn error(&mut self, message: String) {
        let problem = self.problem(message);
        // Similar art often has the same problem, so report it once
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

    /// Looks up a reference. Not finding it is an error.
    fn find<T>(
        &mut self,
        what: &str,
        id: &DataId,
        get: impl Fn(&'a Library, &DataId) -> Option<&'a T>,
    ) -> Option<&'a T> {
        let package = id.package();
        // When reading, the series can be determined only for the package itself and those in `dependencies`
        if package.series().is_none() {
            bad!(
                self,
                "`dependencies` must contain `{package}` to use `{id}`"
            );
            return None;
        }
        let found = get(self.library, id);
        if found.is_none() {
            bad!(self, "{what} `{id}` does not exist");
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
                bad!(self, "{what} `{name}` is not defined");
            }
        }
    }

    /// Checks names where a rig, view or component defines them. Capitalized names are left to the format, such as `Down`.
    fn names<'n>(&mut self, what: &str, names: impl IntoIterator<Item = &'n String>) {
        for name in names {
            if !is_valid_name(name) {
                bad!(
                    self,
                    "{what} `{name}` can contain only lowercase letters, digits, `-` and `_`"
                );
            }
        }
    }

    fn unique<T: Ord + std::fmt::Display>(&mut self, what: &str, names: impl Iterator<Item = T>) {
        let mut seen = BTreeSet::new();
        for name in names {
            let text = name.to_string();
            if !seen.insert(name) {
                bad!(self, "duplicate {what} `{text}`");
            }
        }
    }

    fn rig(&mut self, rig: &Rig) {
        self.names("pose", rig.poses.keys());
        self.names("shared color", rig.shared_colors.keys());
        self.names("tier", &rig.wear.tiers);
        self.names("region", &rig.wear.regions);
        self.names("kind", rig.kinds.keys());
        for kind in rig.kinds.values() {
            self.names("state", &kind.states);
            self.names("slot", kind.slots.keys());
        }
        match rig.poses.get(&rig.default_pose) {
            None => bad!(self, "`default_pose` `{}` does not exist", rig.default_pose),
            Some(pose) if pose.fallback.is_some() => {
                bad!(self, "`default_pose` cannot have `fallback`");
            }
            Some(_) => {}
        }
        for (name, pose) in &rig.poses {
            self.known("pose", &pose.fallback, |n| rig.poses.contains_key(n));
            let mut next = pose.fallback.as_ref();
            for _ in 0..rig.poses.len() {
                next = next.and_then(|n| rig.poses.get(n)?.fallback.as_ref());
            }
            if next.is_some() {
                bad!(self, "`fallback` of pose `{name}` is circular");
            }
        }
        self.unique("tier", rig.wear.tiers.iter());
        self.unique("region", rig.wear.regions.iter());
        let has_kind = |n: &str| rig.kinds.contains_key(n);
        self.known("kind", [&rig.root], has_kind);
        self.known("kind", &rig.head, has_kind);
        for (name, kind) in &rig.kinds {
            self.known("kind", &kind.fits, has_kind);
            if kind.tiers.is_some() && kind.wearable.is_none() {
                bad!(
                    self,
                    "kind `{name}` cannot use `tiers` because it has no `wearable`"
                );
            }
            let wear = &rig.wear;
            self.known("region", kind.wearable.iter().flatten(), |n| {
                wear.regions.iter().any(|r| r == n)
            });
            self.known("tier", kind.tiers.iter().flatten(), |n| {
                wear.tiers.iter().any(|t| t == n)
            });
            for slot in kind.slots.values() {
                self.known("kind", &slot.accepts, has_kind);
            }
        }
        // If required slots form a cycle, the character can never be completed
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
            bad!(self, "the required slots of kind `{name}` cannot be filled");
        }
        // Kinds that can be reached without passing through the kind in `fits` cannot choose a shape
        let bases: BTreeSet<_> = rig.kinds.values().filter_map(|k| k.fits.as_ref()).collect();
        for base in bases.into_iter().filter(|base| has_kind(base)) {
            let mut outside = BTreeSet::new();
            let mut next = vec![&rig.root];
            while let Some(name) = next.pop() {
                if !outside.insert(name) {
                    continue;
                }
                let Some(kind) = rig.kinds.get(name) else {
                    continue;
                };
                if kind.fits.as_ref() == Some(base) {
                    bad!(
                        self,
                        "kind `{name}` with `fits: {base}` could be placed outside `{base}`"
                    );
                }
                if name != base {
                    next.extend(kind.slots.values().flat_map(|slot| &slot.accepts));
                }
            }
        }
    }

    fn view(&mut self, view: &View) {
        let Some(rig) = self.find("rig", &view.rig, Library::rig) else {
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
                bad!(self, "pose `{name}` is missing");
            }
            if view.default_pose_only && !needed && written {
                bad!(
                    self,
                    "a view with `default_pose_only` cannot have pose `{name}`"
                );
            }
        }
        self.known("kind", &view.omits, |n| rig.kinds.contains_key(n));
        self.unique("kind in `omits`", view.omits.iter());
        for name in &view.omits {
            if *name == rig.root || rig.head.as_ref() == Some(name) {
                bad!(
                    self,
                    "`omits` cannot contain the root or head kind `{name}`"
                );
            }
        }
        self.known("pose", view.poses.keys(), |n| rig.poses.contains_key(n));
        let (width, height) = view.canvas;
        let size = 1..=limits::CANVAS_SIZE;
        if !size.contains(&width) || !size.contains(&height) {
            bad!(self, "the size of `canvas` is out of range");
            return;
        }
        if view.neck.is_some() != rig.head.is_some() {
            bad!(
                self,
                "`neck` is required if the rig has `head`, and not allowed otherwise"
            );
        }
        if view.ground.is_none() && view.poses.values().any(|p| p.ground.is_some()) {
            bad!(
                self,
                "in a view without `ground`, poses cannot have `ground` either"
            );
        }
        self.names("crop", view.crops.keys());
        for (name, crop) in &view.crops {
            let size = 1..=limits::OUTPUT_SIZE;
            if !size.contains(&crop.size.0) || !size.contains(&crop.size.1) {
                bad!(self, "the size of crop `{name}` is out of range");
            }
            self.positions(&[crop.at]);
            if crop.origin == Origin::Neck && view.neck.is_none() {
                bad!(self, "`Neck` in crop `{name}` requires `neck`");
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
            self.known("kind", [kind], |n| rig.kinds.contains_key(n));
            if let Some(kind) = rig.kinds.get(kind) {
                self.known("slot", slots.keys(), |n| kind.slots.contains_key(n));
            }
            points.extend(slots.values().map(|p| ("anchors", *p)));
        }
        for (what, (x, y)) in points {
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                bad!(self, "`{what}` ({x}, {y}) is outside the canvas");
            }
        }
        if view.directions.is_empty() {
            bad!(self, "there are no directions");
        }
        let mut names: Option<BTreeSet<&str>> = None;
        let poses = view.poses.iter();
        let maps = std::iter::once((None, &view.directions))
            .chain(poses.map(|(name, pose)| (Some(name.as_str()), &pose.directions)));
        for (pose, map) in maps {
            for (direction, def) in map {
                let side = matches!(direction, Direction::Left | Direction::Right);
                if view.style == Style::SideView && !side {
                    bad!(self, "`SideView` cannot use direction `{direction}`");
                }
                if !view.directions.contains_key(direction) {
                    bad!(self, "direction `{direction}` is not in `directions`");
                }
                match def {
                    DirectionDef::Layers(layers) => {
                        self.names("layer", layers.iter().map(|l| &l.name));
                        self.unique("layer", layers.iter().map(|l| l.name.as_str()));
                        if layers.windows(2).any(|w| w[0].elevation > w[1].elevation) {
                            bad!(
                                self,
                                "`elevation` in `{direction}` decreases from back to front"
                            );
                        }
                        let set: BTreeSet<_> = layers.iter().map(|l| l.name.as_str()).collect();
                        if *names.get_or_insert_with(|| set.clone()) != set {
                            bad!(
                                self,
                                "the layer names of `{direction}` differ from the other directions"
                            );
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
                        "`{source}`, referenced by `Mirror` in `{direction}`, is not `Layers`"
                    );
                }
            }
        }
        for (name, pose) in &view.poses {
            if !(1..=limits::FRAMES).contains(&pose.frames) {
                bad!(self, "`frames` of pose `{name}` is out of range");
            }
            if pose.frames > 1 && pose.frame_ms.unwrap_or(0) == 0 {
                bad!(self, "pose `{name}` requires `frame_ms` of at least 1");
            }
            if *name == rig.default_pose && pose.frames != 1 {
                bad!(self, "`default_pose` must have 1 frame");
            }
        }
    }

    fn shape(&mut self, outline: &Shape) {
        if let Some(rig) = self.find("rig", &outline.rig, Library::rig) {
            self.known("kind", [&outline.kind], |n| rig.kinds.contains_key(n));
        }
        for (id, pictures) in &outline.templates {
            let Some(view) = self.find("view", id, Library::view) else {
                continue;
            };
            if view.rig != outline.rig {
                bad!(self, "view `{id}` belongs to another rig");
                continue;
            }
            self.pictures(view, pictures, &[], Use::Outline);
        }
    }

    fn component(&mut self, component: &'a Component) {
        let Some(rig) = self.find("rig", &component.rig, Library::rig) else {
            return;
        };
        let Some(kind) = rig.kinds.get(&component.kind) else {
            bad!(self, "kind `{}` is not defined", component.kind);
            return;
        };
        self.known_license(&component.license);
        match (&kind.wearable, &component.wear) {
            (Some(regions), Some(wear)) => {
                let tiers = kind.tiers.as_ref().unwrap_or(&rig.wear.tiers);
                if !tiers.contains(&wear.tier) {
                    bad!(
                        self,
                        "kind `{}` cannot use tier `{}`",
                        component.kind,
                        wear.tier
                    );
                }
                for region in wear.regions.iter().filter(|r| !regions.contains(r)) {
                    bad!(
                        self,
                        "kind `{}` cannot occupy region `{region}`",
                        component.kind
                    );
                }
                self.unique("region", wear.regions.iter());
            }
            (Some(_), None) => bad!(self, "kind `{}` requires `wear`", component.kind),
            (None, Some(_)) => bad!(self, "kind `{}` cannot have `wear`", component.kind),
            (None, None) => {}
        }
        let mut kinds = rig.kinds.values();
        let needed = kinds.any(|k| k.fits.as_ref() == Some(&component.kind));
        if needed && component.shapes.is_empty() {
            bad!(self, "kind `{}` requires `shapes`", component.kind);
        }
        self.shapes(&component.rig, &component.kind, &component.shapes);
        self.areas(component, rig);
        for (id, art) in &component.views {
            self.art(component, kind, rig, id, art);
        }
    }

    fn known_license(&mut self, license: &Option<String>) {
        if license.as_ref().is_some_and(|l| l.trim().is_empty()) {
            bad!(self, "`license` is empty");
        }
    }

    /// Checks references to shapes, which must be for `kind`.
    fn shapes(&mut self, rig: &DataId, kind: &str, shapes: &[DataId]) {
        self.unique("shape", shapes.iter());
        for id in shapes {
            let Some(found) = self.find("shape", id, Library::shape) else {
                continue;
            };
            if found.rig != *rig {
                bad!(self, "shape `{id}` belongs to another rig");
            } else if found.kind != kind {
                bad!(
                    self,
                    "shape `{id}` is for kind `{}`, not `{kind}`",
                    found.kind
                );
            }
        }
    }

    fn extra_art(&mut self, extra: &'a ExtraArt) {
        self.known_license(&extra.license);
        let Some(component) = self.find("component", &extra.component, Library::component) else {
            return;
        };
        // The component is already registered, so its rig and kind exist
        if let Some(rig) = self.library.rig(&component.rig)
            && let Some(kind) = rig.kinds.get(&component.kind)
        {
            self.art(component, kind, rig, &extra.view, &extra.art);
        }
    }

    fn art(&mut self, component: &Component, kind: &Kind, rig: &Rig, id: &DataId, art: &Art) {
        let Some(view) = self.find("view", id, Library::view) else {
            return;
        };
        if view.rig != component.rig {
            bad!(self, "view `{id}` belongs to another rig");
            return;
        }
        if view.omits.contains(&component.kind) {
            bad!(self, "view `{id}` does not draw kind `{}`", component.kind);
            return;
        }
        match (art, &kind.fits) {
            (Art::Common(_), Some(_)) => {
                bad!(
                    self,
                    "the art of kind `{}` must be a list with `shapes`, because the kind has `fits`",
                    component.kind
                );
                return;
            }
            (Art::ByShape(_), None) => {
                bad!(
                    self,
                    "the art of kind `{}` cannot be a list, because the kind has no `fits`",
                    component.kind
                );
                return;
            }
            (Art::Common(def), None) if !def.shapes.is_empty() => {
                bad!(
                    self,
                    "the art of kind `{}` cannot have `shapes`, because the kind has no `fits`",
                    component.kind
                );
            }
            _ => {}
        }
        if let Some(base) = &kind.fits {
            let all: Vec<_> = art.defs().iter().flat_map(|d| d.shapes.clone()).collect();
            if art.defs().is_empty() || art.defs().iter().any(|d| d.shapes.is_empty()) {
                bad!(self, "some art has empty `shapes`");
            }
            self.shapes(&component.rig, base, &all);
        }
        for def in art.defs() {
            self.art_def(component, kind, rig, view, def);
        }
        self.templates(component, id, view, art);
    }

    fn art_def(
        &mut self,
        component: &Component,
        kind: &Kind,
        rig: &Rig,
        view: &View,
        def: &ArtDef,
    ) {
        let default = [rig.default_pose.clone()];
        let mut required = default.to_vec();
        if kind.by_pose {
            if !view.default_pose_only {
                let poses = rig.poses.iter().filter(|(_, p)| p.fallback.is_none());
                required = poses.map(|(name, _)| name.clone()).collect();
            }
            // A pose with `fallback` that is written in one place must be written everywhere
            let written = def.parts.iter().flat_map(|p| p.art.keys());
            required.extend(written.cloned());
            required.sort();
            required.dedup();
        }
        self.parts(component, view, &def.parts, &required);
        self.known("state", def.states.keys(), |n| {
            kind.states.iter().any(|s| s == n)
        });
        for state in def.states.values() {
            self.parts(component, view, &state.parts, &default);
        }
        for cover in &def.covers {
            match rig.kinds.get(&cover.target) {
                None => bad!(self, "kind `{}` is not defined", cover.target),
                Some(target) => self.known("state", &cover.state, |n| {
                    target.states.iter().any(|s| s == n)
                }),
            }
            if cover.state.is_none() && matches!(cover.mask, Mask::Fallback(_)) {
                bad!(self, "`covers` without `state` must use `Always`");
            }
            if let MaskShape::Grid(pictures) = cover.mask.shape() {
                self.pictures(view, pictures, &required, Use::Outline);
            }
        }
        self.known("slot", def.offsets.keys(), |n| kind.slots.contains_key(n));
        for (slot, poses) in &def.offsets {
            self.poses(view, &format!("`offsets` of `{slot}`"), poses, &required);
            for (pose, directions) in poses {
                let frames = view.poses.get(pose).map_or(1, |p| p.frames) as usize;
                for (direction, points) in directions {
                    if points.len() != 1 && points.len() != frames {
                        bad!(
                            self,
                            "`offsets` of `{slot}` has {} positions in `{pose}`, `{direction}`, but needs 1 or {frames}",
                            points.len()
                        );
                    }
                    self.positions(points);
                }
            }
        }
    }

    fn positions(&mut self, points: &[Point]) {
        let range = -limits::POSITION..=limits::POSITION;
        for (x, y) in points {
            if !range.contains(x) || !range.contains(y) {
                bad!(self, "position ({x}, {y}) is out of range");
            }
        }
    }

    fn parts(&mut self, component: &Component, view: &View, parts: &[Part], required: &[String]) {
        let layers = view.directions.values().find_map(|def| match def {
            DirectionDef::Layers(layers) => Some(layers),
            DirectionDef::Mirror(_) => None,
        });
        for part in parts {
            self.known("layer", [&part.layer], |n| {
                layers.is_some_and(|layers| layers.iter().any(|l| l.name == n))
            });
            self.pictures(view, &part.art, required, Use::Art(component));
        }
    }

    /// Checks that the required poses and directions are all present, with nothing extra.
    fn poses<T>(&mut self, view: &View, what: &str, map: &ByPose<T>, required: &[String]) {
        for pose in required.iter().filter(|p| !map.contains_key(*p)) {
            bad!(self, "{what}: pose `{pose}` is missing");
        }
        for (pose, directions) in map {
            if !view.poses.contains_key(pose) {
                bad!(self, "{what}: pose `{pose}` is not in the view");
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
                        "{what}: direction `{direction}` is missing in `{pose}`"
                    );
                }
            }
            for direction in directions.keys() {
                if !view.directions.contains_key(direction) {
                    bad!(self, "{what}: direction `{direction}` is not in the view");
                }
            }
        }
    }

    fn pictures(&mut self, view: &View, pictures: &Pictures, required: &[String], used: Use) {
        self.poses(view, "art", pictures, required);
        for (pose, directions) in pictures {
            let expected = view.poses.get(pose).map_or(1, |p| p.frames) as usize;
            for (direction, picture) in directions {
                if let Some(frames) = picture.frames() {
                    let place = format!("`{pose}`, `{direction}`");
                    self.frames(frames, &place, expected, used);
                }
            }
        }
    }

    /// `expected` is the number of frames of the pose.
    fn frames(&mut self, frames: &Frames, place: &str, expected: usize, used: Use) {
        let fits = |count| count == 1 || count == expected;
        let needs = format!("but needs 1 or {expected}");
        self.positions(&frames.at);
        if !fits(frames.at.len()) {
            bad!(
                self,
                "{place}: `at` has {} positions, {needs}",
                frames.at.len()
            );
        }
        let name = &frames.name;
        let Some(drawings) = self.drawings.get(name) else {
            bad!(
                self,
                "folder `{}/{name}` does not exist or has no drawings",
                self.folder
            );
            return;
        };
        match &frames.order {
            Some(order) if !fits(order.len()) => {
                bad!(
                    self,
                    "{place}: `order` has {} numbers, {needs}",
                    order.len()
                );
            }
            None if !fits(drawings.len()) => {
                bad!(
                    self,
                    "{place}: `{name}` has {} drawings, {needs}. Choose them with `order`",
                    drawings.len()
                );
            }
            _ => {}
        }
        for number in frames.numbers(drawings.len()) {
            let Some(drawing) = drawings.get(number) else {
                bad!(self, "drawing `{name}/{number}` does not exist");
                continue;
            };
            self.used.insert((name.clone(), number));
            if let Err(message) = check_use(drawing, used) {
                bad!(self, "drawing `{name}/{number}`: {message}");
            }
        }
    }

    fn areas(&mut self, component: &Component, rig: &Rig) {
        self.names("area", component.areas.values().map(|area| &area.name));
        self.unique("area", component.areas.values().map(|area| &area.name));
        for (index, area) in &component.areas {
            if area.color.is_some() == area.shared.is_some() {
                bad!(self, "area `{index}` must have either `color` or `shared`");
            }
            self.known("shared color", &area.shared, |n| {
                rig.shared_colors.contains_key(n)
            });
        }
        let used: BTreeSet<AreaIndex> = component
            .views
            .values()
            .flat_map(Art::defs)
            .flat_map(|def| {
                let states = def.states.values().flat_map(|s| &s.parts);
                def.parts.iter().chain(states)
            })
            .flat_map(|part| part.art.values())
            .flat_map(|directions| directions.values())
            .filter_map(Picture::frames)
            .filter_map(|frames| Some((frames, self.drawings.get(&frames.name)?)))
            .flat_map(|(frames, drawings)| {
                let numbers = frames.numbers(drawings.len()).into_iter();
                numbers.filter_map(|number| drawings.get(number))
            })
            .flat_map(|drawing| drawing.pixels.cells())
            .filter_map(|(_, cell)| AreaIndex::new(cell))
            .collect();
        if component.views.is_empty() {
            return;
        }
        for (index, area) in &component.areas {
            if !used.contains(index) {
                self.warn(format!(
                    "area `{index}` (`{}`) is not used in the art",
                    area.name
                ));
            }
        }
    }

    /// Compares the outlines of a component with the templates of its shapes.
    fn templates(&mut self, component: &Component, id: &DataId, view: &View, art: &Art) {
        let library = self.library;
        for shape_id in &component.shapes {
            let Some(outline) = library.shape(shape_id) else {
                continue;
            };
            let Some(templates) = outline.templates.get(id) else {
                continue;
            };
            let Some(package) = library.package(shape_id.package()) else {
                continue;
            };
            let drawings = package.drawings("shapes", shape_id.name());
            for def in art.defs() {
                for (pose, directions) in templates {
                    let frames = view.poses.get(pose).map_or(1, |p| p.frames);
                    for (direction, template) in directions {
                        let parts: Vec<_> = def
                            .parts
                            .iter()
                            .filter_map(|p| p.art.get(pose)?.get(direction))
                            .collect();
                        if parts.is_empty() {
                            continue;
                        }
                        let same = (0..frames.min(limits::FRAMES)).all(|frame| {
                            solid(self.drawings, &parts, frame)
                                == solid(drawings, &[template], frame)
                        });
                        if !same {
                            bad!(
                                self,
                                "the outline of `{pose}`, `{direction}` differs from the template of `{shape_id}`"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// What the characters in the pixels mean.
#[derive(Clone, Copy)]
enum Use<'a> {
    /// Area indices of the component.
    Art(&'a Component),
    /// `#` in masks and templates.
    Outline,
}

fn check_use(drawing: &Drawing, used: Use) -> Result<(), String> {
    for (_, cell) in drawing.pixels.cells() {
        let cell_name = char::from(cell);
        match used {
            Use::Art(component) => {
                let index = AreaIndex::new(cell);
                if !index.is_some_and(|index| component.areas.contains_key(&index)) {
                    return Err(format!("area `{cell_name}` is not in `areas`"));
                }
            }
            Use::Outline if cell != b'#' => {
                return Err(format!("`{cell_name}` cannot be used here; use `#`"));
            }
            Use::Outline => {}
        }
    }
    if matches!(used, Use::Outline) && drawing.has_shadow() {
        return Err("shadows cannot be used here".to_owned());
    }
    Ok(())
}

/// The positions that are not empty in one frame.
fn solid(drawings: &Drawings, pictures: &[&Picture], frame: u32) -> BTreeSet<Point> {
    let shown = pictures.iter().filter_map(|picture| {
        let frames = picture.frames()?;
        let drawings = drawings.get(&frames.name)?;
        let (number, at) = frames.at_frame(frame, drawings.len())?;
        Some((drawings.get(number)?, at))
    });
    shown
        .flat_map(|(drawing, at)| {
            let cells = drawing.pixels.cells();
            cells.map(move |((x, y), _)| (at.0 + x, at.1 + y))
        })
        .collect()
}
