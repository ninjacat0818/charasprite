mod common;

use charasprite::{
    Reason, RenderError, Rendered,
    format::{Direction, Light},
    image::{Rgba, RgbaImage, imageops},
};
use common::*;

const RIG: &str = "@charasprite/base/rigs/humanoid.ron";
const QUARTER: &str = "@charasprite/base/views/humanoid-quarter.ron";
const HAIR: &str = "@example/starter/components/short-hair.ron";
const COAT: &str = "@example/winter/components/coat.ron";
const CAP: &str = "@example/winter/components/cap.ron";

/// キャンバス上の位置の色。
fn at(shot: &Rendered, x: i32, y: i32) -> [u8; 4] {
    let x = x + shot.ground.unwrap().0 - 32;
    let y = y + shot.ground.unwrap().1 - 60;
    shot.image.get_pixel(x as u32, y as u32).0
}

const RED: [u8; 4] = [0xB3, 0x4F, 0x5C, 255];
const BLUE: [u8; 4] = [0x4A, 0x6B, 0xA8, 255];

#[test]
fn clothes_cover_the_body_and_are_recolored() {
    let mut cat = character("winter-cat.ron");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 35, 45), RED);
    cat.reset_color(&path("outfit[2]"), "main").unwrap();
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 35, 45), BLUE);
    cat.detach(&path("outfit[2]")).unwrap();
    assert_ne!(at(&render(&cat, "stand", Direction::Down), 35, 30), BLUE);
}

#[test]
fn the_shared_color_changes_every_part() {
    let mut hero = character("hero.ron");
    let before = render(&hero, "stand", Direction::Down);
    let skin = id("@charasprite/base/skin-tan");
    hero.set_shared_color("skin", skin).unwrap();
    let after = render(&hero, "stand", Direction::Down);
    // 頭と、左手の明るいところ
    let light = [(32, 18, [0xF0, 0xB0, 0x90]), (39, 38, [0xFF, 0xD5, 0xBC])];
    let tan = [(32, 18, [0xBD, 0x7C, 0x54]), (39, 38, [0xDD, 0xA4, 0x7A])];
    for (shot, expected) in [(before, light), (after, tan)] {
        for (x, y, color) in expected {
            assert_eq!(at(&shot, x, y)[..3], color, "({x}, {y})");
        }
    }
}

#[test]
fn mirror_flips_everything() {
    for name in ["hero.ron", "winter-cat.ron"] {
        let character = character(name);
        for time_ms in [0, 120, 240, 360] {
            let shot = |direction| {
                let mut display = display("walk", direction);
                display.time_ms = time_ms;
                let area = character.area(
                    &display.view,
                    &["walk"],
                    &[Direction::Left, Direction::Right],
                );
                character.render(&display, Some(area.unwrap())).unwrap()
            };
            let (left, right) = (shot(Direction::Left), shot(Direction::Right));
            assert_eq!(left.image, imageops::flip_horizontal(&right.image));
        }
    }
}

#[test]
fn time_chooses_the_frame() {
    let hero = character("hero.ron");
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
    let hero = character("hero.ron");
    let top = |time_ms| {
        let mut display = display("walk", Direction::Down);
        display.time_ms = time_ms;
        let shot = hero.render(&display, None).unwrap();
        // 剣だけが通る列
        (0..64).find(|y| at(&shot, 20, *y)[3] > 0).unwrap()
    };
    assert_eq!(top(240) - top(0), 4);
}

#[test]
fn a_hat_changes_the_hair_or_erases_it() {
    let hair = [0xB0, 0xB8, 0xC8, 255];
    // 帽子の絵を消して、下の髪がどう変わったかを見る
    let hat = |copy: &Copy| {
        copy.edit(CAP, "(layer: \"hat_front\"", "(layer: \"held_back\"");
        copy.edit(CAP, "(layer: \"hat_back\"", "(layer: \"held_back\"");
        render(&copy.character("winter-cat.ron"), "stand", Direction::Down)
    };
    let with_state = hat(&Copy::new());
    let masked = {
        let copy = Copy::new();
        let text = std::fs::read_to_string(copy.path(HAIR)).unwrap();
        let states = text.find("        states:").unwrap();
        let end = text.find("      ),\n    ])").unwrap();
        copy.write(HAIR, &format!("{}{}", &text[..states], &text[end..]));
        hat(&copy)
    };
    // どちらでも、帽子の下(頭の上端)に髪はない
    assert_ne!(at(&with_state, 32, 8), hair);
    assert_ne!(at(&masked, 32, 8), hair);
    let bare = {
        let mut cat = character("winter-cat.ron");
        cat.detach(&path("head[0]/headwear[0]")).unwrap();
        render(&cat, "stand", Direction::Down)
    };
    assert_eq!(at(&bare, 32, 8), hair);
}

#[test]
fn a_cover_can_hide_a_part_and_reaches_only_inner_clothes() {
    let copy = Copy::new();
    copy.edit(
        COAT,
        "        parts: [",
        "        covers: [\n(target: \"tail\", mask: Always(Full)), (target: \"clothes\", mask: Always(Full))],\n        parts: [",
    );
    let cat = copy.character("winter-cat.ron");
    let shot = render(&cat, "stand", Direction::Down);
    // コート自身は残り、尻尾とズボンは消えて足の肌が見える
    assert_eq!(at(&shot, 35, 45), RED);
    assert_eq!(at(&shot, 45, 40)[3], 0);
    assert_eq!(at(&shot, 29, 55)[..3], [0xBD, 0x7C, 0x54]);
}

#[test]
fn reversed_layers_draw_outer_clothes_first() {
    let copy = Copy::new();
    // 身体を消し、服の背中側の絵を前からも見えるようにする
    copy.edit(
        "@example/starter/components/body-a.ron",
        "Down: Sheet(path: \"images/body.png\", row: 0)",
        "Down: Hidden",
    );
    for (file, name) in [
        ("@example/starter/components/shirt.ron", "shirt"),
        (COAT, "coat"),
    ] {
        let sheet = format!("Down: Sheet(path: \"images/{name}.png\", row: 0)");
        copy.edit(file, &sheet, "Down: Nothing")
            .edit(file, "Down: Hidden", &sheet)
            .edit(file, "Down: Nothing", "Down: Hidden");
    }
    let cream = [0xE2, 0xD2, 0xB4, 255];
    let cat = copy.character("winter-cat.ron");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 34, 34), cream);
    copy.edit(QUARTER, ", order: Reversed", "");
    let cat = copy.character("winter-cat.ron");
    assert_eq!(at(&render(&cat, "stand", Direction::Down), 34, 34), RED);
}

#[test]
fn unsupported_poses_fall_back_for_the_whole_character() {
    let copy = Copy::new();
    copy.edit(
        RIG,
        "\"walk\": ()",
        "\"walk\": (fallback: \"stand\"), \"wave\": (fallback: \"walk\")",
    );
    let cat = copy.character("winter-cat.ron");
    // ビューにない wave は walk になる
    assert_eq!(render(&cat, "wave", Direction::Down).pose, "walk");
    // コートだけが walk に対応していなければ、全体が stand になる
    let text = std::fs::read_to_string(copy.path(COAT)).unwrap();
    let mut kept = String::new();
    let mut skipping = false;
    for line in text.lines() {
        skipping |= line.trim() == "\"walk\": {";
        if !skipping {
            kept += line;
            kept.push('\n');
        }
        skipping &= line.trim() != "},";
    }
    copy.write(COAT, &kept);
    let cat = copy.character("winter-cat.ron");
    let walk = render(&cat, "walk", Direction::Down);
    assert_eq!(walk.pose, "stand");
    assert_eq!(walk.image, render(&cat, "stand", Direction::Down).image);
    let report = cat.check_view(&id(VIEW)).unwrap();
    let [walk, wave] = &report.fallbacks[..] else {
        panic!("{report:#?}");
    };
    assert_eq!((walk.pose.as_str(), walk.used.as_str()), ("walk", "stand"));
    assert_eq!(walk.causes, [path("outfit[2]")]);
    assert_eq!((wave.used.as_str(), wave.causes.len()), ("stand", 0));
}

#[test]
fn art_that_does_not_fit_stops_only_drawing() {
    let copy = Copy::new();
    copy.write(
        "@charasprite/base/body_types/wide.ron",
        "(id: \"wide\", rig: \"@charasprite/base/humanoid\")",
    );
    copy.edit(COAT, "@charasprite/base/slim", "@charasprite/base/wide");
    let cat = copy.character("winter-cat.ron");
    let report = cat.check_view(&id(VIEW)).unwrap();
    assert_eq!(report.undrawable.len(), 1);
    assert_eq!(report.undrawable[0].path, path("outfit[2]"));
    assert_eq!(report.undrawable[0].reason, Reason::BodyType);
    let result = cat.render(&display("stand", Direction::Down), None);
    assert!(matches!(result, Err(RenderError::Undrawable(_))));
}

#[test]
fn extra_art_is_used_only_when_chosen() {
    let copy = Copy::new();
    copy.write(
        "@example/patch/package.ron",
        "(format: 1, id: \"@example/patch\", version: \"0.1.0\", license: \"MIT\", credits: [(name: \"Dana\")],
          requires: {\"@charasprite/base\": \"0.1.0\", \"@example/starter\": \"0.1.0\"})",
    );
    copy.write(
        "@example/patch/arts/no-face.ron",
        &format!(
            "(id: \"no-face\", component: \"@example/starter/face-a\", view: \"{VIEW}\", art: ByHead([
              (types: [\"@charasprite/base/round\"], parts: [])]))"
        ),
    );
    let mut hero = copy.character("hero.ron");
    let ink = [52, 38, 46, 255];
    assert_eq!(at(&render(&hero, "stand", Direction::Down), 28, 15), ink);
    let face = path("head[0]/face[0]");
    let art = id("@example/patch/no-face");
    hero.set_art(&face, id(VIEW), art.clone()).unwrap();
    assert_ne!(at(&render(&hero, "stand", Direction::Down), 28, 15), ink);
    // クレジットは、実際に使った絵だけを載せる
    let credits = hero.credits(&id(VIEW)).unwrap();
    assert!(credits.iter().any(|c| c.id == art && c.license == "MIT"));
    assert!(!credits.iter().any(|c| c.id.name() == "face-a"));
    assert!(hero.set_art(&path("head[0]"), id(VIEW), art).is_err());
    hero.reset_art(&face, &id(VIEW)).unwrap();
    assert_eq!(at(&render(&hero, "stand", Direction::Down), 28, 15), ink);
}

fn lit(name: &str, light: (i32, i32, i32), copy: &Copy) -> Rendered {
    let mut display = display("stand", Direction::Down);
    display.light = Some(Light {
        direction: light,
        shadow_steps: 1,
    });
    copy.character(name).render(&display, None).unwrap()
}

#[test]
fn higher_parts_cast_shadows_away_from_the_light() {
    let copy = Copy::new();
    // 頭(高さ4)が、身体(2)と服(3)に影を落とす
    let above = lit("winter-cat.ron", (0, -4, 1), &copy);
    let front = lit("winter-cat.ron", (0, 0, 1), &copy);
    assert_eq!(at(&front, 35, 27), RED);
    assert_eq!(at(&above, 35, 27), [0x7C, 0x2F, 0x3A, 255]);
    let result = {
        let mut display = display("stand", Direction::Down);
        display.light = Some(Light {
            direction: (0, 0, 0),
            shadow_steps: 1,
        });
        character("hero.ron").render(&display, None)
    };
    assert!(matches!(result, Err(RenderError::Light)));
}

#[test]
fn normals_shift_the_palette() {
    let copy = Copy::new();
    let normal = |color: [u8; 4]| {
        let path = copy.path("@example/winter/images/coat_n.png");
        RgbaImage::from_pixel(256, 576, Rgba(color))
            .save(path)
            .unwrap();
    };
    copy.edit(
        COAT,
        "Down: Sheet(path: \"images/coat.png\", row: 0)",
        "Down: Sheet(path: \"images/coat.png\", row: 0, normal: \"images/coat_n.png\")",
    );
    let light = (-1, 0, 1);
    normal([128, 128, 255, 255]);
    assert_eq!(at(&lit("winter-cat.ron", light, &copy), 35, 50), RED);
    // 左を向いた面は明るく、右を向いた面は暗い
    normal([0, 128, 128, 255]);
    let left = at(&lit("winter-cat.ron", light, &copy), 35, 50);
    normal([255, 128, 128, 255]);
    let right = at(&lit("winter-cat.ron", light, &copy), 35, 50);
    assert!(right[0] < RED[0] && RED[0] <= left[0], "{left:?} {right:?}");
}

#[test]
fn output_grows_beyond_the_canvas_and_reports_the_ground() {
    let copy = Copy::new();
    copy.edit(
        "@example/starter/components/sword.ron",
        "at: (19, 20)",
        "at: (19, -10)",
    );
    let hero = copy.character("hero.ron");
    let shot = render(&hero, "stand", Direction::Down);
    assert_eq!(shot.image.dimensions(), (64, 74));
    assert_eq!(shot.ground, Some((32, 70)));
    assert_eq!(shot.shadow.dimensions(), (64, 74));
    assert!(shot.shadow.get_pixel(32, 70).0[3] > 0);
}

#[test]
fn crops_follow_the_neck_but_not_the_frame() {
    let hero = character("hero.ron");
    let crop = |hero: &charasprite::Character, pose: &str, direction, time_ms| {
        let mut display = display(pose, direction);
        display.time_ms = time_ms;
        hero.crop(&display, "face").unwrap()
    };
    let stand = crop(&hero, "stand", Direction::Down, 0);
    assert_eq!((stand.min, stand.max), ((18, 2), (46, 30)));
    assert_eq!(
        crop(&hero, "walk", Direction::Down, 0),
        crop(&hero, "walk", Direction::Down, 120)
    );
    let shot = hero
        .render(&display("stand", Direction::Down), Some(stand))
        .unwrap();
    assert_eq!(shot.image.dimensions(), (28, 28));
    // 頭の位置が変わると、同じだけ動く。左右反転では、画像も範囲も反転する
    let copy = Copy::new();
    copy.edit(QUARTER, "at: (-14, -22)", "at: (-10, -22)");
    let body = "@example/starter/components/body-a.ron";
    let text = std::fs::read_to_string(copy.path(body)).unwrap();
    let head = text.find("\"head\": {").unwrap();
    let moved = text[head..].replacen("Right: Fixed(0, 0)", "Right: Fixed(3, 5)", 1);
    assert_ne!(moved, text[head..]);
    copy.write(body, &format!("{}{moved}", &text[..head]));
    let moved = copy.character("hero.ron");
    let right = crop(&moved, "stand", Direction::Right, 0);
    let left = crop(&moved, "stand", Direction::Left, 0);
    assert_eq!((right.min, right.max), ((25, 7), (53, 35)));
    assert_eq!((left.min, left.max), ((11, 7), (39, 35)));
    let image = |direction, area| {
        let shot = moved.render(&display("stand", direction), Some(area));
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

/// 絵を1色の四角で描いた、胸から上のビューを足す。
fn portrait(skip: &str) -> Copy {
    let copy = Copy::new();
    copy.write(
        "@charasprite/base/views/humanoid-portrait.ron",
        "(id: \"humanoid-portrait\", rig: \"@charasprite/base/humanoid\", style: Portrait,
          canvas: (16, 16), neck: (8, 10), default_pose_only: true,
          omits: [\"held_right\", \"tail\"],
          directions: {Down: Layers([(name: \"all\", elevation: 0)])}, poses: {\"stand\": ()})",
    );
    copy.write(
        "@example/patch/package.ron",
        "(format: 1, id: \"@example/patch\", version: \"0.1.0\", license: \"MIT\", credits: [(name: \"Dana\")],
          requires: {\"@charasprite/base\": \"0.1.0\", \"@example/starter\": \"0.1.0\"})",
    );
    std::fs::create_dir_all(copy.path("@example/patch/images")).unwrap();
    RgbaImage::from_pixel(8, 8, Rgba([1, 2, 3, 255]))
        .save(copy.path("@example/patch/images/box.png"))
        .unwrap();
    let round = "types: [\"@charasprite/base/round\"], ";
    let slim = "types: [\"@charasprite/base/slim\"], ";
    for (name, form, types) in [
        ("body-a", "Common(", ""),
        ("head-a", "Common(", ""),
        ("face-a", "ByHead([", round),
        ("short-hair", "ByHead([", round),
        ("shirt", "ByBody([", slim),
        ("pants", "ByBody([", slim),
    ] {
        if name == skip {
            continue;
        }
        let close = if types.is_empty() { ")" } else { "])" };
        copy.write(
            &format!("@example/patch/arts/{name}-portrait.ron"),
            &format!(
                "(id: \"{name}-portrait\", component: \"@example/starter/{name}\", view: \"{PORTRAIT}\",
                  art: {form}({types}parts: [(layer: \"all\", images: {{\"stand\": {{
                    Down: Image(path: \"images/box.png\", at: (4, 4))}}}})]){close})"
            ),
        );
    }
    copy
}

/// 画像は描くときに読むので、写しも一緒に返す。
fn portrait_hero(skip: &str) -> (Copy, charasprite::Character) {
    let copy = portrait(skip);
    let mut hero = copy.character("hero.ron");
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
    (copy, hero)
}

#[test]
fn a_portrait_needs_no_feet_poses_or_omitted_kinds() {
    let (_copy, hero) = portrait_hero("");
    let mut display = display("walk", Direction::Down);
    display.view = id(PORTRAIT);
    let shot = hero.render(&display, None).unwrap();
    assert_eq!(shot.pose, "stand");
    assert_eq!(shot.ground, None);
    assert_eq!(shot.image.dimensions(), (16, 16));
    assert_eq!(shot.image.get_pixel(8, 8).0, [1, 2, 3, 255]);
    assert!(shot.shadow.pixels().all(|p| p.0[3] == 0));
    let report = hero.check_view(&id(PORTRAIT)).unwrap();
    assert!(report.undrawable.is_empty());
    assert_eq!(report.omitted, [path("right_hand[0]")]);
    let credits = hero.credits(&id(PORTRAIT)).unwrap();
    assert!(!credits.iter().any(|c| c.id.name() == "sword"));
}

#[test]
fn a_portrait_still_reports_clothes_without_art() {
    let (_copy, hero) = portrait_hero("shirt");
    let report = hero.check_view(&id(PORTRAIT)).unwrap();
    assert_eq!(report.undrawable.len(), 1);
    assert_eq!(report.undrawable[0].path, path("outfit[0]"));
    assert_eq!(report.undrawable[0].reason, Reason::NoArt);
}
