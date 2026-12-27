//! Changes to shapes, components and extra art, compared with the published version.

mod common;

use std::fs;

use charasprite::{Library, PackageData, compat};
use common::*;

const BASE: &str = "@charasprite/base/0.1";
const STARTER: &str = "@example/starter/0.1";
const WINTER: &str = "@example/winter/0.1";
const PATCH: &str = "@example/patch/0.1";

const SLIM: &str = "@charasprite/base/0.1/shapes/slim.chara-shape.yaml";
const BODY: &str = "@example/starter/0.1/components/body-a.chara-component.yaml";
const TAIL: &str = "@example/starter/0.1/components/cat-tail.chara-component.yaml";
const COAT: &str = "@example/winter/0.1/components/coat.chara-component.yaml";
const COAT_ART: &str = "@example/patch/0.1/arts/coat-art.chara-art.yaml";

const ONLY_SLIM: &str = "shapes: [\"@charasprite/base/slim\"]";
const SLIM_WIDE: &str = "shapes: [\"@charasprite/base/slim\", \"@charasprite/base/wide\"]";
const WIDE_SLIM: &str = "shapes: [\"@charasprite/base/wide\", \"@charasprite/base/slim\"]";
const ONLY_WIDE: &str = "shapes: [\"@charasprite/base/wide\"]";

/// The examples with a second body shape, and a package with extra art for the coat.
fn packages() -> Copy {
    let copy = Copy::new();
    let slim = fs::read_to_string(copy.path(SLIM)).unwrap();
    let wide = "@charasprite/base/0.1/shapes/wide.chara-shape.yaml";
    copy.write(wide, &slim.replace("id: slim", "id: wide"));
    copy.write(
        &format!("{PATCH}/chara-package.yaml"),
        "format: 1
id: \"@example/patch\"
version: \"0.1.0\"
license: CC0-1.0
credits: [{name: charasprite}]
dependencies: {\"@charasprite/base\": \"0.1.0\", \"@example/winter\": \"0.1.0\"}
",
    );
    let coat = fs::read_to_string(copy.path(COAT)).unwrap();
    let (_, art) = coat.split_once(&format!("\"{VIEW}\":\n")).unwrap();
    let head = format!("id: coat-art\ncomponent: \"@example/winter/coat\"\nview: \"{VIEW}\"\n");
    copy.write(COAT_ART, &format!("{head}art:\n{art}"));
    copy.copy_drawings(
        &format!("{WINTER}/components/coat"),
        &format!("{PATCH}/arts/coat-art"),
    );
    copy
}

fn read(copy: &Copy, package: &str) -> PackageData {
    PackageData::read(&copy.path(package)).unwrap()
}

/// Compares two versions of a package, which are both valid.
fn changes(package: &str, old: impl Fn(&Copy), new: impl Fn(&Copy)) -> Vec<String> {
    let [before, after] = [packages(), packages()];
    old(&before);
    new(&after);
    let manifest = format!("{package}/chara-package.yaml");
    after.edit(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
    for copy in [&before, &after] {
        let library = copy.load();
        let problems = library.excluded().get(package);
        assert!(problems.is_none(), "{problems:#?}");
    }
    let [old, new] = [&before, &after].map(|copy| read(copy, package));
    compat::package(&old, &new, &after.load())
}

/// Checks that there is one change, and that its message contains `expected`.
fn assert_breaking(found: &[String], expected: &str) {
    let [message] = found else {
        panic!("expected one change with {expected:?}, found {found:#?}");
    };
    assert!(message.contains(expected), "{message}");
}

fn none(_: &Copy) {}

/// Changes one place in a file.
fn edit(file: &str, old: &str, new: &str) -> impl Fn(&Copy) {
    move |copy| {
        copy.edit(file, old, new);
    }
}

/// Removes a pose from every part of clothes.
fn remove_pose(file: &str, pose: &str) -> impl Fn(&Copy) {
    move |copy| {
        let text = fs::read_to_string(copy.path(file)).unwrap();
        let mut inside = false;
        let kept = text.lines().filter(|line| {
            let depth = line.len() - line.trim_start().len();
            if depth <= 12 {
                inside = depth == 12 && line.trim() == format!("{pose}:");
            }
            !inside
        });
        let kept: Vec<_> = kept.collect();
        assert!(kept.len() < text.lines().count());
        copy.write(file, &(kept.join("\n") + "\n"));
    }
}

/// Leaves only what is before the text.
fn cut(file: &str, from: &str, rest: &str) -> impl Fn(&Copy) {
    move |copy| {
        let text = fs::read_to_string(copy.path(file)).unwrap();
        let (kept, _) = text.split_once(from).unwrap();
        copy.write(file, &format!("{kept}{rest}"));
    }
}

#[test]
fn changes_to_areas_are_compared() {
    let compare = |from: &str, to: &str| changes(WINTER, none, edit(COAT, from, to));
    let added = "areas:\n  4: {name: button, color: \"#FFFFFF\"}\n";
    assert!(compare("areas:\n", added).is_empty());
    assert!(compare("#4A6BA8", "#4A6BA9").is_empty());
    assert_breaking(&compare("name: cloth,", "name: wool, "), "area `2`");
    assert_breaking(
        &compare("color: \"#4A6BA8\"", "shared: skin"),
        "`shared` of area `2`",
    );
    // The drawings still use the index, so the new version is not valid either
    let read = |text: &str| {
        let copy = packages();
        copy.edit(COAT, "  3: {name: highlight,", text);
        read(&copy, WINTER)
    };
    let [old, new] = ["  3: {name: highlight,", "  4: {name: highlight,"].map(read);
    let found = compat::package(&old, &new, &Library::default());
    assert!(found.iter().any(|m| m.contains("area `3`: removed")));
}

#[test]
fn the_place_of_a_component_is_kept() {
    let found = changes(STARTER, none, edit(TAIL, "kind: tail", "kind: wings"));
    assert_breaking(&found, "components/cat-tail: kind: changed");

    let coat = |from: &str, to: &str| changes(WINTER, none, edit(COAT, from, to));
    assert_breaking(&coat("tier: outer", "tier: middle"), "`tier` of `wear`");
    let regions = "regions: [torso, arms, legs]";
    assert_breaking(
        &coat(regions, "regions: [torso, arms, legs, neck]"),
        "region `neck`: added",
    );
    assert!(coat(regions, "regions: [legs, torso]").is_empty());
    assert!(coat(regions, "regions: []").is_empty());
}

#[test]
fn a_component_of_another_rig_is_another_component() {
    let [old, new] = [packages(), packages()];
    new.edit(TAIL, "base/humanoid\"\nkind", "base/other\"\nkind");
    let manifest = format!("{STARTER}/chara-package.yaml");
    new.edit(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
    let [old, new] = [old, new].map(|copy| read(&copy, STARTER));
    let found = compat::package(&old, &new, &Library::default());
    assert_breaking(&found, "components/cat-tail: rig: changed");
}

#[test]
fn shapes_can_only_be_added_at_the_end() {
    let compare = |old: &str, new: &str| {
        changes(
            STARTER,
            edit(BODY, ONLY_SLIM, old),
            edit(BODY, ONLY_SLIM, new),
        )
    };
    assert!(compare(ONLY_SLIM, SLIM_WIDE).is_empty());
    for (old, new) in [
        (ONLY_SLIM, WIDE_SLIM),
        (SLIM_WIDE, WIDE_SLIM),
        (SLIM_WIDE, ONLY_SLIM),
        (ONLY_SLIM, ONLY_WIDE),
    ] {
        assert_breaking(&compare(old, new), "components/body-a: `shapes`");
    }
}

#[test]
fn art_for_views_and_shapes_is_kept() {
    let no_views = || cut(TAIL, "views:", "");
    let found = changes(STARTER, none, no_views());
    assert_breaking(&found, &format!("view `{VIEW}`: removed"));
    assert!(changes(STARTER, no_views(), none).is_empty());

    let coat = |old: &str, new: &str| {
        changes(
            WINTER,
            edit(COAT, ONLY_SLIM, old),
            edit(COAT, ONLY_SLIM, new),
        )
    };
    // The order has no meaning here
    assert!(coat(ONLY_SLIM, WIDE_SLIM).is_empty());
    let expected = "shape `@charasprite/base/wide`: art removed";
    assert_breaking(&coat(SLIM_WIDE, ONLY_SLIM), expected);
}

#[test]
fn a_shape_can_move_to_another_item_of_the_list() {
    let both = || edit(COAT, ONLY_SLIM, SLIM_WIDE);
    let split = |copy: &Copy| {
        let text = fs::read_to_string(copy.path(COAT)).unwrap();
        let (_, art) = text.split_once(&format!("\"{VIEW}\":\n")).unwrap();
        let second = art.replace(ONLY_SLIM, ONLY_WIDE);
        copy.write(COAT, &format!("{text}{second}"));
    };
    assert!(changes(WINTER, both(), split).is_empty());
    // The items are compared separately
    let without_sit = |copy: &Copy| {
        remove_pose(COAT, "sit")(copy);
        let sitting = fs::read_to_string(packages().path(COAT)).unwrap();
        let (_, art) = sitting.split_once(&format!("\"{VIEW}\":\n")).unwrap();
        let text = fs::read_to_string(copy.path(COAT)).unwrap();
        let second = art.replace(ONLY_SLIM, ONLY_WIDE);
        copy.write(COAT, &format!("{text}{second}"));
    };
    let found = changes(WINTER, both(), without_sit);
    assert_breaking(&found, "shape `@charasprite/base/slim`: pose `sit` removed");
}

#[test]
fn poses_are_kept_only_where_the_whole_character_follows() {
    let found = changes(WINTER, none, remove_pose(COAT, "sit"));
    assert_breaking(&found, "pose `sit` removed");
    assert!(changes(WINTER, remove_pose(COAT, "sit"), none).is_empty());

    // Tails use `default_pose` for themselves
    let stand = "          stand:\n            Down: {name: stand/down, at: [[25, 25]]}\n";
    let walk = "          walk:
            Down: {name: stand/down, at: [[26, 25]]}
            Up: {name: stand/up, at: [[24, 25]]}
            Right: {name: stand/right, at: [[12, 23]]}
";
    let both = format!("{walk}{stand}");
    assert!(changes(STARTER, edit(TAIL, stand, &both), none).is_empty());
}

#[test]
fn art_without_parts_supports_every_pose() {
    let empty = || cut(COAT, "      parts:\n", "      parts: []\n");
    assert!(changes(WINTER, none, empty()).is_empty());
    assert!(changes(WINTER, empty(), none).is_empty());
    let found = changes(WINTER, empty(), remove_pose(COAT, "sit"));
    assert_breaking(&found, "pose `sit` removed");
}

#[test]
fn the_rig_is_needed_only_when_poses_are_lost() {
    let old = packages();
    let new = packages();
    let manifest = format!("{WINTER}/chara-package.yaml");
    new.edit(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
    let compare = || {
        compat::package(
            &read(&old, WINTER),
            &read(&new, WINTER),
            &Library::default(),
        )
    };
    assert!(compare().is_empty());
    remove_pose(COAT, "sit")(&new);
    assert_breaking(&compare(), "cannot be checked without");
}

#[test]
fn only_the_appearance_may_change() {
    for (from, to) in [
        ("at: [[13, 23]]", "at: [[12, 23]]"),
        ("layer: clothes_back", "layer: clothes_front"),
        (
            "    - shapes:",
            "    - covers: [{target: tail, mask: {Always: Full}}]\n      shapes:",
        ),
        ("areas:\n", "license: CC-BY-4.0\nareas:\n"),
    ] {
        let found = changes(WINTER, none, edit(COAT, from, to));
        assert!(found.is_empty(), "{from} → {to}: {found:#?}");
    }
    let pixels = format!("{WINTER}/components/coat/stand/down/0.pixels.txt");
    let found = changes(WINTER, none, edit(&pixels, "2", "3"));
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn extra_art_follows_the_rules_of_art() {
    assert!(changes(PATCH, none, none).is_empty());
    // The kind is that of a component in another package
    let found = changes(PATCH, none, remove_pose(COAT_ART, "sit"));
    assert_breaking(&found, "arts/coat-art: ");
    assert_breaking(&found, "pose `sit` removed");
    assert!(changes(PATCH, remove_pose(COAT_ART, "sit"), none).is_empty());
    let both = || edit(COAT_ART, ONLY_SLIM, SLIM_WIDE);
    assert!(changes(PATCH, none, both()).is_empty());
    assert_breaking(&changes(PATCH, both(), none), "art removed");
}

#[test]
fn extra_art_stays_with_its_component_and_view() {
    for (from, to, expected) in [
        ("winter/coat\"", "winter/cape\"", "component: changed"),
        ("48-48\"", "64-64\"", "view: changed"),
    ] {
        let [old, new] = [packages(), packages()];
        new.edit(COAT_ART, from, to);
        let manifest = format!("{PATCH}/chara-package.yaml");
        new.edit(&manifest, "version: \"0.1.0\"", "version: \"0.1.1\"");
        let [old, new] = [old, new].map(|copy| read(&copy, PATCH));
        assert_breaking(&compat::package(&old, &new, &Library::default()), expected);
    }
}

/// Gives `slim` a template for `walk`, whose picture is the same in every direction.
fn template(picture: &str, drawings: &[(&str, &str)]) -> impl Fn(&Copy) {
    move |copy| {
        for (name, pixels) in drawings {
            copy.write(&format!("{BASE}/shapes/slim/{name}.pixels.txt"), pixels);
        }
        let directions = format!("{{Down: {picture}, Up: {picture}, Right: {picture}}}");
        let text = fs::read_to_string(copy.path(SLIM)).unwrap();
        let templates = format!("templates:\n  \"{VIEW}\":\n    walk: {directions}\n");
        copy.write(SLIM, &format!("{text}{templates}"));
    }
}

#[test]
fn templates_can_only_be_removed() {
    let old = || template("{name: a, at: [[10, 10]]}", &[("a/0", "##\n#.\n")]);
    let found = changes(BASE, none, old());
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found.iter().all(|m| m.contains("added")), "{found:#?}");
    assert!(changes(BASE, old(), none).is_empty());
    assert!(changes(BASE, old(), old()).is_empty());
}

#[test]
fn templates_are_compared_by_their_outline() {
    let old = || template("{name: a, at: [[10, 10]]}", &[("a/0", "##\n#.\n")]);
    // Other names, cuts and numbers of drawings
    for new in [
        template("{name: b, at: [[9, 10]]}", &[("b/0", ".##\n.#.\n")]),
        template(
            "{name: a, order: [0, 1, 0, 1], at: [[10, 10], [9, 10], [10, 10], [9, 10]]}",
            &[("a/0", "##\n#.\n"), ("a/1", ".##\n.#.\n")],
        ),
    ] {
        let found = changes(BASE, old(), new);
        assert!(found.is_empty(), "{found:#?}");
    }
    for new in [
        template("{name: a, at: [[10, 11]]}", &[("a/0", "##\n#.\n")]),
        template("{name: a, at: [[10, 10]]}", &[("a/0", "##\n##\n")]),
        template("Hidden", &[]),
        // Only the last frame differs
        template(
            "{name: a, at: [[10, 10], [10, 10], [10, 10], [10, 9]]}",
            &[("a/0", "##\n#.\n")],
        ),
    ] {
        let found = changes(BASE, old(), new);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(found.iter().all(|m| m.contains("outline changed")));
    }
}

#[test]
fn shapes_keep_their_kind() {
    let found = changes(BASE, none, edit(SLIM, "kind: body", "kind: head"));
    assert_breaking(&found, "shapes/slim: kind: changed");
}
