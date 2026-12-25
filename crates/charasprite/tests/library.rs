mod common;

use charasprite::{
    Library, PackageData, compat,
    format::{Component, Direction, Shadow},
};
use common::*;

const WINTER: &str = "@example/winter/0.1/chara-package.yaml";
const RIG: &str = "@charasprite/base/0.1/rigs/humanoid.chara-rig.yaml";
const SLIM: &str = "@charasprite/base/0.1/shapes/slim.chara-shape.yaml";
const QUARTER: &str = "@charasprite/base/0.1/views/humanoid-quarter-48-48.chara-view.yaml";
const BODY: &str = "@example/starter/0.1/components/body-a.chara-component.yaml";
const FACE: &str = "@example/starter/0.1/components/face-a.chara-component.yaml";
const FACE_DOWN: &str = "@example/starter/0.1/components/face-a/stand/down/0";
const HAIR: &str = "@example/starter/0.1/components/short-hair.chara-component.yaml";
const COAT: &str = "@example/winter/0.1/components/coat.chara-component.yaml";
const CAP: &str = "@example/winter/0.1/components/cap.chara-component.yaml";

#[test]
fn examples_have_no_problems() {
    let library = Library::load(examples().join("packages")).unwrap();
    assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
    assert!(library.warnings().is_empty(), "{:#?}", library.warnings());
    assert_eq!(library.packages().len(), 3);
}

/// Changing one place excludes the package for the expected reason.
#[test]
fn broken_data_is_excluded_with_a_reason() {
    #[rustfmt::skip]
    let cases = [
        // Packages
        (WINTER, "@example/winter", "@example/other", "differ from the folder"),
        (WINTER, "format: 1", "format: 2", "format version 2"),
        (WINTER, "CC0-1.0", "\"\"", "license"),
        (WINTER, "[{name: charasprite}]", "[]", "credits"),
        (WINTER, "{\"@charasprite/base\": \"0.1.0\"}", "{\"@charasprite/base\": \"0.2.0\"}", "0.2.0 is required"),
        (WINTER, "{\"@charasprite/base\": \"0.1.0\"}", "{}", "`dependencies` must contain"),
        (COAT, "id: coat", "id: cloak", "differs from the file name"),
        (COAT, "kind:", "kin:", "coat.chara-component.yaml"),
        // Rigs
        (RIG, "default_pose: stand", "default_pose: fly", "default_pose"),
        (RIG, "{stand: {},", "{stand: {fallback: sit},", "cannot have `fallback`"),
        (RIG, "walk: {}", "walk: {}, a: {fallback: b}, b: {fallback: a}", "circular"),
        (RIG, "wings: {states", "wings: {fits: head, states", "outside `head`"),
        (RIG, "face: {fits: head}", "face: {fits: skull}", "kind `skull`"),
        (RIG, "face: {fits: head}", "face: {fits: face}", "outside `face`"),
        (RIG, "    fits: body\n", "", "cannot be a list"),
        (RIG, "tail: {states", "tail: {fits: body, states", "must be a list"),
        (RIG, "walk: {}", "Walk: {}", "pose `Walk` can contain only lowercase"),
        (RIG, "skin_outline: ", "skinOutline: ", "shared color `skinOutline` can contain only lowercase"),
        (RIG, "tiers: [underwear", "tiers: [Underwear", "tier `Underwear` can contain only lowercase"),
        (RIG, "head, neck, torso, arms, hands, legs, feet,\n", "Head, neck, torso, arms, hands, legs, feet,\n", "region `Head` can contain only lowercase"),
        (RIG, "  carried: {}", "  Carried: {}", "kind `Carried` can contain only lowercase"),
        (RIG, "states: [folded]", "states: [Folded]", "state `Folded` can contain only lowercase"),
        (RIG, "decoration: ", "Decoration: ", "slot `Decoration` can contain only lowercase"),
        // Shapes
        (SLIM, "kind: body", "kind: torso", "kind `torso`"),
        (SLIM, "kind: body", "kind: tail", "is for kind `tail`, not `body`"),
        (RIG, "accessory: {}", "accessory: {slots: {x: {accepts: [accessory], count: One}}}", "required slots"),
        // Views
        (QUARTER, "neck: [24, 22]", "", "neck"),
        (QUARTER, "ground: [24, 44]", "ground: [24, 48]", "outside the canvas"),
        (QUARTER, "Left: {Mirror: Right}", "Left: {Mirror: Left}", "Mirror"),
        (QUARTER, "{name: body,          elevation: 2}", "{name: body, elevation: 9}", "decreases"),
        (QUARTER, "style: QuarterView", "style: SideView", "SideView"),
        (QUARTER, "stand: {}", "stand: {frames: 2, frame_ms: 100}", "1 frame"),
        (QUARTER, "frame_ms: 120", "frame_ms: 0", "frame_ms"),
        (QUARTER, "walk:  {frames: 4, frame_ms: 120, playback: Forward}", "", "pose `walk` is missing"),
        (QUARTER, "ground: [24, 44]", "", "poses cannot have `ground`"),
        (QUARTER, "neck: [24, 22]", "default_pose_only: true\nneck: [24, 22]", "cannot have pose `sit`"),
        (QUARTER, "neck: [24, 22]", "omits: [gem]\nneck: [24, 22]", "kind `gem`"),
        (QUARTER, "neck: [24, 22]", "omits: [head]\nneck: [24, 22]", "`omits` cannot contain"),
        (QUARTER, "neck: [24, 22]", "omits: [tail, tail]\nneck: [24, 22]", "duplicate"),
        (QUARTER, "neck: [24, 22]", "omits: [tail]\nneck: [24, 22]", "does not draw kind `tail`"),
        (QUARTER, "size: [28, 28]", "size: [0, 28]", "size of crop `face`"),
        (QUARTER, "at: [-14, -22]", "at: [-14, -5000]", "out of range"),
        (QUARTER, "  face: {origin", "  Face: {origin", "crop `Face` can contain only lowercase"),
        (QUARTER, "{name: hat_back, ", "{name: HatBack, ", "layer `HatBack` can contain only lowercase"),
        // Components
        (COAT, "tier: outer", "tier: top", "tier `top`"),
        (COAT, "arms", "head", "cannot occupy"),
        (COAT, "clothes_back", "clothes_rear", "layer `clothes_rear`"),
        (COAT, "@charasprite/base/slim", "@charasprite/base/wide", "does not exist"),
        (COAT, "@charasprite/base/slim", "@charasprite/base/round", "is for kind `head`, not `body`"),
        (COAT, "              Up: Hidden\n", "", "direction `Up` is missing"),
        (COAT, "walk:", "sleep:", "pose `walk`"),
        (COAT, "sit:", "sleep:", "pose `sleep` is not in the view"),
        // Areas and grids
        (COAT, "2: {name: cloth,", "2: {name: outline,", "duplicate"),
        (COAT, "2: {name: cloth,", "2: {name: Cloth,", "area `Cloth` can contain only lowercase"),
        (COAT, "  2: {name: cloth,", "  1: {name: cloth,", "coat.chara-component.yaml"),
        (COAT, "  2: {name: cloth,", "  0: {name: cloth,", "area index"),
        (COAT, "3: {name: highlight,", "4: {name: highlight,", "area `3` is not in `areas`"),
        (COAT, "color: \"#4A6BA8\"", "color: \"#4A6BA8\", shared: skin", "either `color` or `shared`"),
        (COAT, "color: \"#4A6BA8\"", "shared: fur", "shared color `fur`"),
        (BODY, "shapes: [\"@charasprite/base/slim\"]", "", "requires `shapes`"),
        (BODY, "Down: [[0, 0], [0, -1], [0, 0], [0, -1]]", "Down: [[0, 0], [0, -1]]", "has 2 positions in `walk`, `Down`"),
        (HAIR, "    - shapes: [\"@charasprite/base/round\"]\n      parts:", "      shapes: [\"@charasprite/base/round\"]\n      parts:", "must be a list"),
        (BODY, "    parts:", "    shapes: [\"@charasprite/base/slim\"]\n    parts:", "cannot have `shapes`"),
        (HAIR, "pressed:", "wet:", "state `wet`"),
        (CAP, "target: hair", "target: fur", "kind `fur`"),
        (CAP, "          state: pressed\n", "", "Always"),
    ];
    let check = |(file, old, new, expected): (&str, &str, &str, &str)| {
        let copy = Copy::new();
        let library = copy.edit(file, old, new).load();
        let problems: Vec<_> = library.excluded().values().flatten().collect();
        let texts: Vec<_> = problems.iter().map(|p| p.to_string()).collect();
        assert!(
            texts.iter().any(|t| t.contains(expected)),
            "{file}: {old} → {new}\nexpected: {expected}\n{texts:#?}"
        );
    };
    // Each case reads all packages, so divide them between threads
    let check = &check;
    std::thread::scope(|scope| {
        for cases in cases.chunks(cases.len().div_ceil(8)) {
            scope.spawn(move || cases.iter().copied().for_each(check));
        }
    });
}

#[test]
fn only_dependent_packages_are_excluded() {
    let library = Copy::new().edit(COAT, "kind:", "kin:").load();
    assert_eq!(library.packages().len(), 2);
    let library = Copy::new().edit(RIG, "root: body", "root: x").load();
    assert!(library.packages().is_empty());
    assert_eq!(library.excluded().len(), 3);
    assert!(
        library.excluded()["@example/winter/0.1"][0]
            .message
            .contains("has problems")
    );
}

#[test]
fn circular_packages_are_excluded() {
    let copy = Copy::new();
    let depends = |other: &str| format!("dependencies: {{\"{other}\": \"0.1.0\", ");
    copy.edit(
        "@example/winter/0.1/chara-package.yaml",
        "dependencies: {",
        &depends("@example/starter"),
    );
    copy.edit(
        "@example/starter/0.1/chara-package.yaml",
        "dependencies: {",
        &depends("@example/winter"),
    );
    let library = copy.load();
    assert_eq!(library.packages().len(), 1);
    assert!(
        library.excluded()["@example/winter/0.1"][0]
            .message
            .contains("circular")
    );
}

#[test]
fn doubtful_data_is_only_warned_about() {
    let copy = Copy::new();
    copy.edit(
        COAT,
        "areas:\n",
        "areas:\n  b: {name: button, color: \"#FFFFFF\"}\n",
    );
    let library = copy.load();
    assert!(library.excluded().is_empty());
    let texts: Vec<_> = library.warnings().iter().map(|p| p.to_string()).collect();
    assert_eq!(texts.len(), 1, "{texts:#?}");
    assert!(texts[0].contains("area `b` (`button`) is not used"));
}

/// Problems of a package after one file is written.
fn problems(file: &str, text: &str) -> Vec<String> {
    let copy = Copy::new();
    copy.write(file, text);
    let library = copy.load();
    let problems = library.excluded().values().flatten();
    problems.map(|p| p.to_string()).collect()
}

fn assert_problem(file: &str, text: &str, expected: &str) {
    let found = problems(file, text);
    assert!(
        found.iter().any(|p| p.contains(expected)),
        "{text}\nexpected: {expected}\n{found:#?}"
    );
}

#[test]
fn broken_grids_are_reported() {
    let file = format!("{FACE_DOWN}.pixels.txt");
    assert!(problems(&file, "123\n1.3").is_empty());
    for (text, expected) in [
        ("", "the grid is empty"),
        ("12\n1", "row 2 of the grid has 1 cells"),
        ("102", "`0` in row 1"),
        ("129", "area `9` is not in `areas`"),
        ("12#", "area `#` is not in `areas`"),
    ] {
        assert_problem(&file, text, expected);
    }
}

/// Shadows are read when needed, so problems in them do not exclude the package.
#[test]
fn broken_shadows_are_found_when_used() {
    for (content, text, expected) in [
        ("shade", "9.1", None),
        ("shade", "1", Some("the size differs")),
        ("shade", ".1.", Some("without a pixel at column 2, row 1")),
        ("shade", "0..", Some("`0` in row 1")),
        ("shade", "a..", Some("not a depth")),
        ("cast", ".........\n........9", None),
        ("cast", "#", Some("not a depth")),
        ("cast", "1\n11", Some("row 2 of the grid")),
    ] {
        let copy = Copy::new();
        let file = format!("{FACE_DOWN}.{content}.txt");
        copy.write(&format!("{FACE_DOWN}.pixels.txt"), "1.3");
        copy.write(&file, text);
        let hero = copy.character("hero-normal");
        let problems = hero.library().check_shadows();
        let mut display = display("stand", Direction::Down);
        hero.render(&display, None).unwrap();
        display.shadow = Shadow::Drawn;
        let drawn = hero.render(&display, None);
        let Some(expected) = expected else {
            assert!(problems.is_empty() && drawn.is_ok(), "{problems:#?}");
            continue;
        };
        let [problem] = &problems[..] else {
            panic!("{problems:#?}");
        };
        assert!(problem.message.contains(expected), "{problem}");
        assert_eq!(format!("{}/{}", problem.package, problem.file), file);
        let error = drawn.unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn examples_have_no_problems_in_shadows() {
    let library = Library::load(examples().join("packages")).unwrap();
    assert_eq!(library.check_shadows(), []);
}

#[test]
fn references_to_grids_are_checked() {
    let face = std::fs::read_to_string(examples().join("packages").join(FACE)).unwrap();
    let start = face.find("{name: stand/down").unwrap();
    let end = start + face[start..].find("}").unwrap() + 1;
    let art = |new: &str| format!("{}{{{new}}}{}", &face[..start], &face[end..]);
    for (new, expected) in [
        ("name: none", "`components/face-a/none` does not exist"),
        ("name: ../x", "separated by `/`"),
        ("name: stand/down, at: [[5000, 0]]", "out of range"),
        ("name: stand/down, at: []", "`at` has 0 positions"),
        (
            "name: stand/down, at: [[0, 0], [0, 0]]",
            "`at` has 2 positions, but needs 1 or 1",
        ),
        ("name: stand/down, order: []", "`order` has 0 numbers"),
        (
            "name: stand/down, order: [1]",
            "drawing `stand/down/1` does not exist",
        ),
    ] {
        assert_problem(FACE, &art(new), expected);
    }
    assert!(problems(FACE, &art("name: stand/right, order: [0]")).is_empty());
    let folder = "@example/starter/0.1/components/face-a";
    for (file, expected) in [
        ("0.pixels.txt", "must be in a folder inside"),
        ("Face/0.pixels.txt", "separated by `/`"),
        ("a/face.pixels.txt", "must be a number"),
        ("a/00.pixels.txt", "must be a number"),
        ("a/+1.pixels.txt", "must be a number"),
        ("a/9999.pixels.txt", "must be a number"),
        ("a/0.txt", "must be a number"),
        ("a/0.pixel.txt", "must be a number"),
        ("a/0.pixels.old.txt", "must be a number"),
        ("a/0.shade.txt", "there is no `0.pixels.txt`"),
        ("a/1.pixels.txt", "`0.pixels.txt` is missing"),
        ("stand/down/1.pixels.txt", "Choose them with `order`"),
        ("stand/down/2.pixels.txt", "`1.pixels.txt` is missing"),
        ("a/a/a/a/a/a/a/a/a/0.pixels.txt", "nested too deeply"),
    ] {
        assert_problem(&format!("{folder}/{file}"), "1", expected);
    }
}

#[test]
fn drawings_belong_to_the_file_next_to_them() {
    let folder = "@example/starter/0.1";
    let orphan = format!("{folder}/components/none/stand/0.pixels.txt");
    assert_problem(&orphan, "1", "there is no `none.chara-component.yaml`");
    // The drawings of another component cannot be used
    let face = std::fs::read_to_string(examples().join("packages").join(FACE)).unwrap();
    let other = face.replacen("{name: stand/down", "{name: head-a/stand/down", 1);
    assert_problem(
        FACE,
        &other,
        "`components/face-a/head-a/stand/down` does not",
    );
}

#[test]
fn unused_grids_are_warned_about() {
    let copy = Copy::new();
    copy.write(
        "@example/starter/0.1/components/face-a/a/b/0.pixels.txt",
        "1",
    );
    let library = copy.load();
    assert!(library.excluded().is_empty());
    let [warning] = library.warnings() else {
        panic!("{:#?}", library.warnings());
    };
    assert_eq!(warning.file, "components/face-a/a/b/0.pixels.txt");
}

#[test]
fn masks_use_only_the_mask_character() {
    let mask = "@example/winter/0.1/components/cap/stand/down/mask/0";
    assert_problem(&format!("{mask}.pixels.txt"), "1", "use `#`");
    let expected = "shadows cannot be used here";
    assert_problem(&format!("{mask}.cast.txt"), "1", expected);
}

#[test]
fn outlines_are_compared_with_templates() {
    let load = |old: &str, new: &str| {
        let copy = Copy::new();
        // `stand` of the body, written with `#`
        for direction in ["down", "right"] {
            let body =
                format!("@example/starter/0.1/components/body-a/stand/{direction}/0.pixels.txt");
            let pixels = std::fs::read_to_string(copy.path(&body)).unwrap();
            let pixels = pixels.replace(['1', '2'], "#").replacen(old, new, 1);
            copy.write(
                &format!("@charasprite/base/0.1/shapes/slim/{direction}/0.pixels.txt"),
                &pixels,
            );
        }
        // The same positions as in the body
        let body = std::fs::read_to_string(copy.path(BODY)).unwrap();
        let at = |direction: &str| {
            let name = format!("{{name: stand/{direction}, at: ");
            let rest = &body[body.find(&name).unwrap() + name.len()..];
            rest[..rest.find('}').unwrap()].to_owned()
        };
        let down = format!("{{name: down, at: {}}}", at("down"));
        let right = format!("{{name: right, at: {}}}", at("right"));
        let text = format!(
            "id: slim
rig: \"@charasprite/base/humanoid\"
kind: body
templates:
  \"{VIEW}\":
    stand: {{Down: {down}, Up: {down}, Right: {right}}}
"
        );
        copy.write(SLIM, &text);
        copy.load()
    };
    let library = load("", "");
    assert!(library.excluded().is_empty(), "{:#?}", library.excluded());
    let library = load("##", "#.");
    assert!(
        library.excluded()["@example/starter/0.1"][0]
            .message
            .contains("differs from the template")
    );
}

#[test]
fn changes_to_areas_are_compared() {
    let read = |text: &str| charasprite::format::from_str::<Component>(text).unwrap();
    let old = std::fs::read_to_string(examples().join("packages").join(COAT)).unwrap();
    let changes = |from: &str, to: &str| {
        assert!(old.contains(from));
        compat::component(&read(&old), &read(&old.replacen(from, to, 1)))
    };
    let added = "areas:\n  4: {name: button, color: \"#FFFFFF\"}\n";
    assert!(changes("areas:\n", added).is_empty());
    assert!(changes("#4A6BA8", "#4A6BA9").is_empty());
    for (from, to) in [
        ("  3: {name: highlight,", "  4: {name: highlight,"),
        ("name: cloth,", "name: wool, "),
        ("color: \"#4A6BA8\"", "shared: skin"),
    ] {
        assert_eq!(changes(from, to).len(), 1, "{from} → {to}");
    }
}

#[test]
fn additions_are_compatible_and_other_changes_are_not() {
    let check = |edits: &[(&str, &str, &str)]| {
        let copy = Copy::new();
        copy.edit(
            "@charasprite/base/0.1/chara-package.yaml",
            "\"0.1.0\"",
            "\"0.1.1\"",
        );
        for (file, old, new) in edits {
            copy.edit(file, old, new);
        }
        let read = |dir: std::path::PathBuf| PackageData::read(&dir).unwrap();
        compat::package(
            &read(examples().join("packages/@charasprite/base/0.1")),
            &read(copy.path("@charasprite/base/0.1")),
        )
    };
    #[rustfmt::skip]
    let compatible = [
        (RIG, "walk: {}", "walk: {}, attack: {fallback: stand}"),
        (RIG, "accessory: {}", "accessory: {}\n  halo: {}"),
        (RIG, "accessory: {}", "accessory: {}\n  halo: {fits: head}"),
        (RIG, "inner, middle", "inner, armor, middle"),
        (RIG, "accepts: [carried]", "accepts: [carried, accessory]"),
        (RIG, "states: [tucked]", "states: [tucked, raised]"),
        (RIG, "skin: \"#F0B090\"", "horn: \"#FFFFFF\", skin: \"#F0B091\""),
        (QUARTER, "    back:  [24, 28]", "    back:  [24, 28]\n    outfit: [24, 28]"),
        (QUARTER, "Left: {Mirror: Right}", "Left: {Mirror: Right}\n  DownLeft: {Mirror: Down}"),
        (QUARTER, "  face: {", "  bust: {at: [0, 0], size: [48, 40]}\n  face: {"),
        (QUARTER, "      - {name: face,          elevation: 4}", "      - {name: glow, elevation: 4}\n      - {name: face,          elevation: 4}"),
    ];
    for edit in compatible {
        assert_eq!(check(&[edit]), Vec::<String>::new(), "{edit:?}");
    }
    #[rustfmt::skip]
    let breaking = [
        (RIG, "walk: {}", "walk: {}, attack: {}"),
        (RIG, "sit: {fallback: stand}, ", ""),
        (RIG, "inner, middle", "middle, inner"),
        (RIG, "hair:     {accepts: [hair], count: Optional}", "hair: {accepts: [hair], count: One}"),
        (RIG, "face: {fits: head}", "face: {}"),
        (RIG, "face: {fits: head}", "face: {fits: body}"),
        // Existing tails have no shapes
        (RIG, "accessory: {}", "accessory: {}\n  ribbon: {fits: tail}"),
        (SLIM, "kind: body", "kind: head"),
        (RIG, "skin: \"#F0B090\", ", ""),
        (QUARTER, "neck: [24, 22]", "neck: [24, 21]"),
        (QUARTER, "neck: [24, 22]", "omits: [wings]\nneck: [24, 22]"),
        (QUARTER, "neck: [24, 22]", "default_pose_only: true\nneck: [24, 22]"),
        (QUARTER, "size: [28, 28]", "size: [28, 29]"),
        (QUARTER, "frames: 4", "frames: 6"),
        (QUARTER, "elevation: 8", "elevation: 9"),
        (QUARTER, "tail:  [24, 34]", "tail: [24, 33]"),
    ];
    for edit in breaking {
        assert!(!check(&[edit]).is_empty(), "{edit:?}");
    }
}

/// Silently ignoring them would hide why the asset is not found.
#[test]
fn files_with_other_names_are_reported() {
    for name in [
        "coat.yaml",
        "coat.component.yaml",
        "coat.chara-component.yml",
        "coat.chara-view.yaml",
    ] {
        let copy = Copy::new();
        let text = std::fs::read_to_string(copy.path(COAT)).unwrap();
        let file = format!("components/{name}");
        copy.write(&format!("@example/winter/0.1/{file}"), &text);
        let library = copy.load();
        let found = &library.excluded()["@example/winter/0.1"][0];
        assert_eq!(found.file, file);
        assert!(found.message.contains("`.chara-component.yaml`"), "{found}");
    }
}
