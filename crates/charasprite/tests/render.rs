mod common;

use charasprite::{
    Reason, RenderError, Rendered,
    format::{Direction, Node, Shadow},
    image::imageops,
    shaded,
};
use common::*;

const RIG: &str = "@charasprite/base/0.1/rigs/humanoid.chara-rig.yaml";
const QUARTER: &str = "@charasprite/base/0.1/views/humanoid-quarter-48-48.chara-view.yaml";
const HAIR: &str = "@example/starter/0.1/components/short-hair.chara-component.yaml";
const COAT: &str = "@example/winter/0.1/components/coat.chara-component.yaml";
const CAP: &str = "@example/winter/0.1/components/cap.chara-component.yaml";

/// A package for extra art.
const PATCH: &str = "format: 1
id: \"@example/patch\"
version: \"0.1.0\"
license: MIT
credits: [{name: Dana}]
dependencies: {\"@charasprite/base\": \"0.1.0\", \"@example/starter\": \"0.1.0\"}
";

/// Color at a position on the canvas.
fn at(shot: &Rendered, x: i32, y: i32) -> [u8; 4] {
    let x = x + shot.ground.unwrap().0 - 24;
    let y = y + shot.ground.unwrap().1 - 44;
    shot.image.get_pixel(x as u32, y as u32).0
}

const RED: [u8; 4] = [0xB3, 0x4F, 0x5C, 255];
const BLUE: [u8; 4] = [0x4A, 0x6B, 0xA8, 255];

#[test]
fn clothes_cover_the_body_and_are_recolored() {
    let mut cat = character("winter-cat-normal");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 27, 36), RED);
    cat.reset_color(&path("outfit[2]"), "cloth").unwrap();
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 27, 36), BLUE);
    cat.detach(&path("outfit[2]")).unwrap();
    assert_ne!(at(&render(&cat, "stand", Direction::Down), 27, 26), BLUE);
}

#[test]
fn the_shared_color_changes_every_part() {
    let mut hero = character("hero-normal");
    let before = render(&hero, "stand", Direction::Down);
    hero.set_shared_color("skin", color("#BD7C54")).unwrap();
    let after = render(&hero, "stand", Direction::Down);
    // The head and the left hand
    let light = [(24, 16, [0xF0, 0xB0, 0x90]), (31, 31, [0xF0, 0xB0, 0x90])];
    let tan = [(24, 16, [0xBD, 0x7C, 0x54]), (31, 31, [0xBD, 0x7C, 0x54])];
    for (shot, expected) in [(before, light), (after, tan)] {
        for (x, y, color) in expected {
            assert_eq!(at(&shot, x, y)[..3], color, "({x}, {y})");
        }
    }
}

#[test]
fn mirror_flips_everything() {
    for name in ["hero-normal", "winter-cat-normal"] {
        let character = character(name);
        for time_ms in [0, 120, 240, 360] {
            let shot = |direction| {
                let mut display = display("walk", direction);
                display.time_ms = time_ms;
                display.shadow = Shadow::Drawn;
                let bounds = character.bounds(
                    &display.view,
                    &["walk"],
                    &[Direction::Left, Direction::Right],
                );
                character.render(&display, Some(bounds.unwrap())).unwrap()
            };
            let (left, right) = (shot(Direction::Left), shot(Direction::Right));
            assert_eq!(left.image, imageops::flip_horizontal(&right.image));
        }
    }
}

#[test]
fn time_chooses_the_frame() {
    let hero = character("hero-normal");
    let frame = |time_ms| {
        let mut display = display("walk", Direction::Down);
        display.time_ms = time_ms;
        hero.render(&display, None).unwrap()
    };
    assert_eq!(frame(119).frame, 0);
    assert_eq!(frame(120).frame, 1);
    assert_eq!(frame(480).frame, 0);
    assert_ne!(frame(0).image, frame(240).image);
}

#[test]
fn handheld_items_follow_the_hand() {
    let hero = character("hero-normal");
    let top = |time_ms| {
        let mut display = display("walk", Direction::Down);
        display.time_ms = time_ms;
        let shot = hero.render(&display, None).unwrap();
        // A column that only the sword crosses
        (0..48).find(|y| at(&shot, 12, *y)[3] > 0).unwrap()
    };
    assert_eq!(top(240) - top(0), 4);
}

#[test]
fn a_hat_changes_the_hair_or_erases_it() {
    let hair = [0xB0, 0xB8, 0xC8, 255];
    // Hide the art of the hat to see how the hair under it has changed
    let hat = |copy: &Copy| {
        copy.edit(CAP, "layer: hat_front", "layer: held_back");
        copy.edit(CAP, "layer: hat_back", "layer: held_back");
        render(
            &copy.character("winter-cat-normal"),
            "stand",
            Direction::Down,
        )
    };
    let with_state = hat(&Copy::new());
    let masked = {
        let copy = Copy::new();
        let text = std::fs::read_to_string(copy.path(HAIR)).unwrap();
        let states = text.find("      states:").unwrap();
        copy.write(HAIR, &text[..states]);
        hat(&copy)
    };
    // Either way, there is no hair under the hat, at the top of the head
    assert_ne!(at(&with_state, 24, 8), hair);
    assert_ne!(at(&masked, 24, 8), hair);
    let bare = {
        let mut cat = character("winter-cat-normal");
        cat.detach(&path("head[0]/headwear[0]")).unwrap();
        render(&cat, "stand", Direction::Down)
    };
    assert_eq!(at(&bare, 24, 8), hair);
}

#[test]
fn a_cover_can_hide_a_part_and_reaches_only_inner_clothes() {
    let copy = Copy::new();
    copy.edit(
        COAT,
        "      parts:",
        "      covers:\n        - {target: tail, mask: {Always: Full}}\n        - {target: clothes, mask: {Always: Full}}\n      parts:",
    );
    let cat = copy.character("winter-cat-normal");
    let shot = render(&cat, "stand", Direction::Down);
    // The coat itself stays. The tail and the pants disappear, showing the skin of the legs
    assert_eq!(at(&shot, 27, 36), RED);
    assert_eq!(at(&shot, 37, 32)[3], 0);
    assert_eq!(at(&shot, 21, 40)[..3], [0xBD, 0x7C, 0x54]);
}

#[test]
fn reversed_layers_draw_outer_clothes_first() {
    let copy = Copy::new();
    // Hide the body and make the back art of the clothes visible from the front
    copy.edit(
        "@example/starter/0.1/components/body-a.chara-component.yaml",
        "- layer: body\n",
        "- layer: held_back\n",
    );
    for file in [
        "@example/starter/0.1/components/shirt.chara-component.yaml",
        COAT,
    ] {
        copy.edit(file, "layer: clothes_front", "layer: other")
            .edit(file, "layer: clothes_back", "layer: clothes_front")
            .edit(file, "layer: other", "layer: clothes_back");
    }
    let cream = [0xE2, 0xD2, 0xB4, 255];
    let cat = copy.character("winter-cat-normal");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 26, 29), cream);
    copy.edit(QUARTER, ", order: Reversed", "");
    let cat = copy.character("winter-cat-normal");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 26, 29), RED);
}

#[test]
fn unsupported_poses_fall_back_for_the_whole_character() {
    let copy = Copy::new();
    copy.edit(RIG, "walk: {}", "walk: {fallback: stand}");
    let cat = copy.character("winter-cat-normal");
    // `run` is not in the view, so it becomes `walk`
    assert_eq!(render(&cat, "run", Direction::Down).pose, "walk");
    // If only the coat does not support `walk`, the whole character falls back to `stand`
    let text = std::fs::read_to_string(copy.path(COAT)).unwrap();
    let mut kept = String::new();
    let mut skipping = false;
    for line in text.lines() {
        // Direction lines are one level deeper than the pose
        skipping = line.trim() == "walk:" || skipping && line.starts_with("              ");
        if !skipping {
            kept += line;
            kept.push('\n');
        }
    }
    copy.write(COAT, &kept);
    let cat = copy.character("winter-cat-normal");
    let walk = render(&cat, "walk", Direction::Down);
    assert_eq!(walk.pose, "stand");
    assert_eq!(walk.image, render(&cat, "stand", Direction::Down).image);
    let report = cat.check_view(&id(VIEW)).unwrap();
    let [run, walk] = &report.fallbacks[..] else {
        panic!("{report:#?}");
    };
    assert_eq!((walk.pose.as_str(), walk.used.as_str()), ("walk", "stand"));
    assert_eq!(walk.causes, [path("outfit[2]")]);
    assert_eq!((run.used.as_str(), run.causes.len()), ("stand", 0));
}

#[test]
fn art_that_does_not_fit_stops_only_drawing() {
    let copy = Copy::new();
    copy.write(
        "@charasprite/base/0.1/shapes/wide.chara-shape.yaml",
        "id: wide\nrig: \"@charasprite/base/humanoid\"\nkind: body\n",
    );
    copy.edit(COAT, "@charasprite/base/slim", "@charasprite/base/wide");
    let cat = copy.character("winter-cat-normal");
    let report = cat.check_view(&id(VIEW)).unwrap();
    assert_eq!(report.undrawable.len(), 1);
    assert_eq!(report.undrawable[0].path, path("outfit[2]"));
    assert_eq!(
        report.undrawable[0].reason,
        Reason::Shape("body".to_owned())
    );
    let result = cat.render(&display("stand", Direction::Down), None);
    assert!(matches!(result, Err(RenderError::Undrawable(_))));
}

/// A rig can choose art by the shapes of any kind, not only of the root and the head.
#[test]
fn art_is_chosen_by_the_shape_of_any_kind() {
    let copy = Copy::new();
    copy.edit(
        RIG,
        "tail: {states: [tucked]}",
        "tail: {states: [tucked], slots: {ribbon: {accepts: [ribbon], count: Optional}}}
  ribbon: {fits: tail}",
    );
    for name in ["long", "short"] {
        copy.write(
            &format!("@charasprite/base/0.1/shapes/{name}.chara-shape.yaml"),
            &format!("id: {name}\nrig: \"@charasprite/base/humanoid\"\nkind: tail\n"),
        );
    }
    let tail = "@example/starter/0.1/components/cat-tail.chara-component.yaml";
    let shapes = |names: &str| format!("kind: tail\nshapes: [{names}]\n");
    let (long, short) = ("\"@charasprite/base/long\"", "\"@charasprite/base/short\"");
    copy.edit(tail, "kind: tail\n", &shapes(long));
    copy.write("@example/patch/0.1/chara-package.yaml", PATCH);
    let box_at = |shapes: &str, x: i32| {
        let art = format!("{{name: box, at: [[{x}, 0]]}}");
        format!(
            "    - shapes: [{shapes}]
      parts: [{{layer: tail_back, art: {{stand: {{Down: {art}, Up: {art}, Right: {art}}}}}}}]
"
        )
    };
    copy.write(
        "@example/patch/0.1/components/ribbon.chara-component.yaml",
        &format!(
            "id: ribbon
rig: \"@charasprite/base/humanoid\"
kind: ribbon
areas: {{1: {{name: cloth, color: \"#FF0000\"}}}}
views:
  \"{VIEW}\":
{}{}",
            box_at(long, 0),
            box_at(short, 10),
        ),
    );
    copy.write(
        "@example/patch/0.1/components/ribbon/box/0.pixels.txt",
        "1\n",
    );
    // Where the ribbon is drawn, compared with the same character without it
    let ribbon = |copy: &Copy| {
        let mut cat = copy.character("winter-cat-normal");
        cat.attach(
            &path("tail[0]"),
            "ribbon",
            Node::new(id("@example/patch/ribbon")),
        )
        .unwrap();
        cat
    };
    let red = [255, 0, 0, 255];
    let found = |cat: &charasprite::Character| {
        let image = render(cat, "stand", Direction::Down).image;
        let mut pixels = image.enumerate_pixels();
        pixels.find(|(_, _, p)| p.0 == red).map(|(x, _, _)| x)
    };
    let first = found(&ribbon(&copy)).unwrap();
    // The first shape that has art is preferred
    copy.edit(tail, &shapes(long), &shapes(&format!("{short}, {long}")));
    assert_eq!(found(&ribbon(&copy)), Some(first + 10));
    copy.edit(
        "@example/patch/0.1/components/ribbon.chara-component.yaml",
        &box_at(short, 10),
        "",
    );
    assert_eq!(found(&ribbon(&copy)), Some(first));
    copy.edit(tail, &shapes(&format!("{short}, {long}")), &shapes(short));
    let report = ribbon(&copy).check_view(&id(VIEW)).unwrap();
    assert_eq!(report.undrawable.len(), 1);
    assert_eq!(report.undrawable[0].path, path("tail[0]/ribbon[0]"));
    assert_eq!(
        report.undrawable[0].reason,
        Reason::Shape("tail".to_owned())
    );
}

#[test]
fn extra_art_is_used_only_when_chosen() {
    let copy = Copy::new();
    copy.write("@example/patch/0.1/chara-package.yaml", PATCH);
    copy.write(
        "@example/patch/0.1/arts/no-face.chara-art.yaml",
        &format!(
            "id: no-face
component: \"@example/starter/face-a\"
view: \"{VIEW}\"
art: [{{shapes: [\"@charasprite/base/round\"], parts: []}}]
"
        ),
    );
    let mut hero = copy.character("hero-normal");
    let ink = [52, 38, 46, 255];
    assert_eq!(at(&render(&hero, "stand", Direction::Down), 20, 15), ink);
    let face = path("head[0]/face[0]");
    let art = id("@example/patch/no-face");
    hero.set_art(&face, id(VIEW), art.clone()).unwrap();
    assert_ne!(at(&render(&hero, "stand", Direction::Down), 20, 15), ink);
    // The credits contain only the art actually used
    let credits = hero.credits(&id(VIEW)).unwrap();
    assert!(
        credits
            .iter()
            .any(|c| c.id == hero.resolve(&art) && c.license == "MIT")
    );
    assert!(!credits.iter().any(|c| c.id.name() == "face-a"));
    assert!(hero.set_art(&path("head[0]"), id(VIEW), art).is_err());
    hero.reset_art(&face, &id(VIEW)).unwrap();
    assert_eq!(at(&render(&hero, "stand", Direction::Down), 20, 15), ink);
}

fn shadowed(character: &charasprite::Character, shadow: Shadow, direction: Direction) -> Rendered {
    let mut display = display("stand", direction);
    display.shadow = shadow;
    character.render(&display, None).unwrap()
}

/// The color of the coat at a depth.
fn red(depth: u32) -> [u8; 4] {
    let [r, g, b] = shaded(color("#B34F5C"), depth).0;
    [r, g, b, 255]
}

#[test]
fn shadow_colors_follow_the_specification() {
    assert_eq!(red(0), RED);
    assert_eq!(red(1), [0x7E, 0x34, 0x44, 255]);
    assert_eq!(red(2), [0x59, 0x23, 0x32, 255]);
    assert_eq!(shaded(color("#FFFFFF"), u32::MAX), color("#010101"));
}

#[test]
fn computed_shadows_fall_away_from_the_light() {
    let cat = character("winter-cat-normal");
    let lit = |light, depth| {
        let shadow = Shadow::Computed { light, depth };
        at(&shadowed(&cat, shadow, Direction::Down), 27, 25)
    };
    // The head (elevation 4) casts a shadow on the clothes (3)
    assert_eq!(lit((0, 0, 1), 1), RED);
    assert_eq!(lit((0, -4, 1), 1), red(1));
    assert_eq!(lit((0, -4, 1), 2), red(2));
    let mut display = display("stand", Direction::Down);
    display.shadow = Shadow::Computed {
        light: (0, 0, 0),
        depth: 1,
    };
    assert!(matches!(
        cat.render(&display, None),
        Err(RenderError::Light)
    ));
}

/// The art of the coat and the cap facing down, replaced with small grids placed at (22, 32).
/// Each is `[pixels, shade, cast]`. Shadows are read when rendering, so the copy is returned as well.
fn shadow_test(coat: [&str; 3], cap: [&str; 3]) -> (Copy, charasprite::Character) {
    let copy = Copy::new();
    for (name, file, grids) in [("coat", COAT, coat), ("cap", CAP, cap)] {
        for (content, text) in ["pixels", "shade", "cast"].iter().zip(grids) {
            let grid = format!("@example/winter/0.1/components/{name}/stand/down/0.{content}.txt");
            copy.write(&grid, text);
        }
        let text = std::fs::read_to_string(copy.path(file)).unwrap();
        let start = text.find("{name: stand/down, at: ").unwrap();
        let end = start + text[start..].find('}').unwrap();
        copy.edit(file, &text[start..end], "{name: stand/down, at: [[22, 32]]");
    }
    let cat = copy.character("winter-cat-normal");
    (copy, cat)
}

#[test]
fn drawn_shadows_add_up() {
    // The cap casts a shadow on the coat, and on the head behind its own pixels
    let (_copy, cat) = shadow_test(
        ["22222", "..112", "11111\n1...."],
        ["2....", ".....", "13.1."],
    );
    let drawn = shadowed(&cat, Shadow::Drawn, Direction::Down);
    // A component does not cast a shadow on itself
    let cap = at(&drawn, 22, 32);
    assert_eq!(cap[..3], color("#4A6BA8").0);
    let depths = [(23, 3), (24, 1), (25, 2), (26, 2)];
    for (x, depth) in depths {
        assert_eq!(at(&drawn, x, 32), red(depth), "{x}");
    }
    let off = shadowed(&cat, Shadow::Off, Direction::Down);
    for (x, _) in depths {
        assert_eq!(at(&off, x, 32), RED);
    }
    // The coat casts on the shirt or the pants behind it, but not where nothing is drawn
    let under = |shot: &Rendered| at(shot, 22, 33);
    assert_eq!(
        under(&drawn)[..3],
        shaded(
            charasprite::format::Color(under(&off)[..3].try_into().unwrap()),
            1
        )
        .0
    );
    // `Computed` ignores what is drawn, and the light from the front makes no shadows
    let front = Shadow::Computed {
        light: (0, 0, 1),
        depth: 1,
    };
    assert_eq!(shadowed(&cat, front, Direction::Down).image, off.image);
    assert!(drawn.shadow.pixels().any(|p| p.0[3] > 0));
    assert!(off.shadow.pixels().all(|p| p.0[3] == 0));
}

#[test]
fn shadows_do_not_fall_on_empty_pixels() {
    for name in ["hero-normal", "winter-cat-normal"] {
        let character = character(name);
        for direction in [Direction::Down, Direction::Up, Direction::Right] {
            let off = shadowed(&character, Shadow::Off, direction).image;
            let drawn = shadowed(&character, Shadow::Drawn, direction).image;
            assert_ne!(off, drawn);
            for (a, b) in off.pixels().zip(drawn.pixels()) {
                assert_eq!(a.0[3], b.0[3]);
            }
        }
    }
}

#[test]
fn components_without_drawn_shadows_are_reported() {
    let report = character("hero-normal").check_view(&id(VIEW)).unwrap();
    assert_eq!(report.unshaded, [path("head[0]/face[0]")]);
}

#[test]
fn the_examples_stay_inside_the_canvas() {
    for name in ["hero-normal", "winter-cat-normal"] {
        let character = character(name);
        let mut display = display("stand", Direction::Down);
        display.shadow = Shadow::Drawn;
        let directions = [
            Direction::Down,
            Direction::Left,
            Direction::Up,
            Direction::Right,
        ];
        let poses = ["stand", "sit", "walk"];
        let bounds = character.bounds(&display.view, &poses, &directions);
        let shot = character.render(&display, Some(bounds.unwrap())).unwrap();
        assert_eq!(shot.image.dimensions(), (48, 48), "{name}");
    }
}

#[test]
fn output_grows_beyond_the_canvas_and_reports_the_ground() {
    let copy = Copy::new();
    copy.edit(
        "@example/starter/0.1/components/sword.chara-component.yaml",
        "at: [[11, 12]]",
        "at: [[11, -10]]",
    );
    let hero = copy.character("hero-normal");
    let shot = shadowed(&hero, Shadow::Drawn, Direction::Down);
    assert_eq!(shot.image.dimensions(), (48, 58));
    assert_eq!(shot.ground, Some((24, 54)));
    assert_eq!(shot.shadow.dimensions(), (48, 58));
    assert!(shot.shadow.get_pixel(24, 54).0[3] > 0);
}

#[test]
fn crops_follow_the_neck_but_not_the_frame() {
    let hero = character("hero-normal");
    let crop = |hero: &charasprite::Character, pose: &str, direction, time_ms| {
        let mut display = display(pose, direction);
        display.time_ms = time_ms;
        hero.crop(&display, "face").unwrap()
    };
    let stand = crop(&hero, "stand", Direction::Down, 0);
    assert_eq!((stand.min, stand.max), ((10, 0), (38, 28)));
    assert_eq!(
        crop(&hero, "walk", Direction::Down, 0),
        crop(&hero, "walk", Direction::Down, 120)
    );
    let shot = hero
        .render(&display("stand", Direction::Down), Some(stand))
        .unwrap();
    assert_eq!(shot.image.dimensions(), (28, 28));
    // The crop moves by the same amount as the head. Mirroring flips both the image and the crop
    let copy = Copy::new();
    copy.edit(QUARTER, "at: [-14, -22]", "at: [-10, -22]");
    let body = "@example/starter/0.1/components/body-a.chara-component.yaml";
    let text = std::fs::read_to_string(copy.path(body)).unwrap();
    let head = text.find("      head:\n").unwrap();
    let moved = text[head..].replacen("Right: [[0, 0]]", "Right: [[3, 5]]", 1);
    assert_ne!(moved, text[head..]);
    copy.write(body, &format!("{}{moved}", &text[..head]));
    let moved = copy.character("hero-normal");
    let right = crop(&moved, "stand", Direction::Right, 0);
    let left = crop(&moved, "stand", Direction::Left, 0);
    assert_eq!((right.min, right.max), ((17, 5), (45, 33)));
    assert_eq!((left.min, left.max), ((3, 5), (31, 33)));
    let image = |direction, bounds| {
        let shot = moved.render(&display("stand", direction), Some(bounds));
        shot.unwrap().image
    };
    assert_eq!(
        image(Direction::Left, left),
        imageops::flip_horizontal(&image(Direction::Right, right))
    );
    let missing = hero.crop(&display("stand", Direction::Down), "bust");
    assert!(matches!(missing, Err(RenderError::Crop(_))));
}

const PORTRAIT: &str = "@charasprite/base/humanoid-portrait";

/// Adds a portrait view whose art is boxes of area 1.
fn portrait(skip: &str) -> Copy {
    let copy = Copy::new();
    copy.write(
        "@charasprite/base/0.1/views/humanoid-portrait.chara-view.yaml",
        "id: humanoid-portrait
rig: \"@charasprite/base/humanoid\"
style: Portrait
canvas: [16, 16]
neck: [8, 10]
default_pose_only: true
omits: [held_right, tail]
directions: {Down: {Layers: [{name: all, elevation: 0}]}}
poses: {stand: {}}
",
    );
    copy.write("@example/patch/0.1/chara-package.yaml", PATCH);
    let round = "shapes: [\"@charasprite/base/round\"]";
    let slim = "shapes: [\"@charasprite/base/slim\"]";
    for (name, shapes) in [
        ("body-a", ""),
        ("head-a", ""),
        ("face-a", round),
        ("short-hair", round),
        ("shirt", slim),
        ("pants", slim),
    ] {
        if name == skip {
            continue;
        }
        let parts = "parts: [{layer: all, art: {stand: {Down: {name: box, at: [[4, 4]]}}}}]";
        let art = if shapes.is_empty() {
            format!("{{{parts}}}")
        } else {
            format!("[{{{shapes}, {parts}}}]")
        };
        copy.write(
            &format!("@example/patch/0.1/arts/{name}-portrait/box/0.pixels.txt"),
            &"11111111\n".repeat(8),
        );
        copy.write(
            &format!("@example/patch/0.1/arts/{name}-portrait.chara-art.yaml"),
            &format!(
                "id: {name}-portrait
component: \"@example/starter/{name}\"
view: \"{PORTRAIT}\"
art: {art}
"
            ),
        );
    }
    copy
}

fn portrait_hero(skip: &str) -> charasprite::Character {
    let mut hero = portrait(skip).character("hero-normal");
    for (at, name) in [
        ("", "body-a"),
        ("head[0]", "head-a"),
        ("head[0]/face[0]", "face-a"),
        ("head[0]/hair[0]", "short-hair"),
        ("outfit[0]", "shirt"),
        ("outfit[1]", "pants"),
    ] {
        if name != skip {
            let art = id(&format!("@example/patch/{name}-portrait"));
            hero.set_art(&path(at), id(PORTRAIT), art).unwrap();
        }
    }
    hero
}

#[test]
fn a_portrait_needs_no_feet_poses_or_omitted_kinds() {
    let hero = portrait_hero("");
    let mut display = display("walk", Direction::Down);
    display.view = id(PORTRAIT);
    let shot = hero.render(&display, None).unwrap();
    assert_eq!(shot.pose, "stand");
    assert_eq!(shot.ground, None);
    assert_eq!(shot.image.dimensions(), (16, 16));
    assert_eq!(shot.image.get_pixel(8, 8).0, [0x1C, 0x27, 0x48, 255]);
    assert!(shot.shadow.pixels().all(|p| p.0[3] == 0));
    let report = hero.check_view(&id(PORTRAIT)).unwrap();
    assert!(report.undrawable.is_empty());
    assert_eq!(report.omitted, [path("right_hand[0]")]);
    let credits = hero.credits(&id(PORTRAIT)).unwrap();
    assert!(!credits.iter().any(|c| c.id.name() == "sword"));
}

#[test]
fn a_portrait_still_reports_clothes_without_art() {
    let hero = portrait_hero("shirt");
    let report = hero.check_view(&id(PORTRAIT)).unwrap();
    assert_eq!(report.undrawable.len(), 1);
    assert_eq!(report.undrawable[0].path, path("outfit[0]"));
    assert_eq!(report.undrawable[0].reason, Reason::NoArt);
}
