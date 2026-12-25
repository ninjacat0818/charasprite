//! Checks that the examples in the specification can be read as their types.

use charasprite_format::*;
use serde::{Serialize, de::DeserializeOwned};

fn blocks() -> Vec<String> {
    include_str!("../../../docs/format.md")
        .split("```yaml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap().to_owned())
        .collect()
}

fn check<T: DeserializeOwned + Serialize + PartialEq + std::fmt::Debug>(text: &str) {
    let value: T = from_str(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let written = to_string(&value).unwrap();
    assert_eq!(from_str::<T>(&written).unwrap(), value, "{written}");
}

#[test]
fn examples_in_the_specification_parse() {
    let blocks = blocks();
    let mut components = 0;
    let mut others = Vec::new();
    for text in &blocks {
        if text.contains("\nkind: ") && text.contains("\nareas:") {
            check::<Component>(text);
            components += 1;
        } else {
            others.push(text);
        }
    }
    assert_eq!(components, 8);
    let [
        package,
        slime,
        slime_view,
        portrait,
        human,
        human_view,
        body,
        head,
        areas,
        covers,
        extra,
        directions,
        project,
        hero,
        hero_look,
        show,
    ] = others[..]
    else {
        panic!("the number of examples has changed: {}", others.len());
    };
    check::<Package>(package);
    check::<Rig>(slime);
    check::<View>(slime_view);
    check::<View>(portrait);
    check::<Rig>(human);
    check::<View>(human_view);
    check::<Shape>(body);
    check::<Shape>(head);
    check::<Map<AreaIndex, Area>>(areas);
    check::<Vec<Cover>>(covers.strip_prefix("covers:\n").unwrap());
    check::<ExtraArt>(extra);
    check::<Map<Direction, Picture>>(directions);
    check::<ProjectDef>(project);
    check::<CharacterDef>(hero);
    check::<Look>(hero_look);
    check::<Display>(show);
}

#[test]
fn ids_need_the_full_form() {
    assert!("@alice/winter-clothes/coat".parse::<DataId>().is_ok());
    for bad in [
        "alice/winter-clothes/coat",
        "@alice/coat",
        "@alice/winter-clothes/",
        "@alice/a/b/c",
        "@Alice/a/b",
        "@a/../b",
    ] {
        assert!(bad.parse::<DataId>().is_err(), "{bad}");
    }
    assert!("@alice/winter-clothes".parse::<PackageId>().is_ok());
    assert!("@alice/winter-clothes/coat".parse::<PackageId>().is_err());
}

#[test]
fn versions_follow_the_compatibility_rules() {
    let ok = |have: &str, need: &str| {
        have.parse::<Version>()
            .unwrap()
            .satisfies(need.parse().unwrap())
    };
    assert!(ok("1.2.0", "1.0.5"));
    assert!(!ok("1.0.0", "1.0.5"));
    assert!(!ok("2.0.0", "1.0.0"));
    assert!(ok("0.3.4", "0.3.1"));
    assert!(!ok("0.4.0", "0.3.1"));
    for bad in ["1.0", "1.0.0.0", "1.0.x", "01.0.0", "+1.0.0", ""] {
        assert!(bad.parse::<Version>().is_err(), "{bad}");
    }
}

#[test]
fn unknown_fields_are_rejected() {
    assert!(from_str::<RigPose>("fallbck: stand").is_err());
    assert!(from_str::<Picture>("{name: a, att: [[0, 0]]}").is_err());
}

#[test]
fn duplicate_keys_are_rejected() {
    let node = r#"{component: "@a/b/c", slots: {hair: [], hair: []}}"#;
    assert!(from_str::<Node>(node).is_err());
}

#[test]
fn a_series_is_a_group_of_compatible_versions() {
    let series = |text: &str| text.parse::<Version>().unwrap().series();
    assert_eq!(series("1.4.2").to_string(), "1");
    assert_eq!(series("0.3.1").to_string(), "0.3");
    assert_eq!(series("1.0.0"), series("1.9.3"));
    assert_ne!(series("0.1.0"), series("0.2.0"));
    let id: PackageId = "@alice/winter-clothes".parse().unwrap();
    let bound = id.at(series("1.4.2"));
    assert_ne!(id, bound);
    assert_eq!(bound.folder(), "@alice/winter-clothes/1");
    // Not written in files
    assert_eq!(bound.to_string(), "@alice/winter-clothes");
    assert_eq!(bound.without_series(), id);
}

#[test]
fn ambiguous_yaml_is_rejected() {
    let area =
        |name: &str, color: &str| from_str::<Area>(&format!("name: {name}\ncolor: {color}\n"));
    let brown = "\"#2E1A16\"";
    assert!(area("fur", brown).is_ok());
    assert!(area("\"1\"", brown).is_ok());
    // Some tools read these as a number, a boolean or null
    for id in ["1", "true", "null", "~", ""] {
        assert!(area(id, brown).is_err(), "{id}");
    }
    // Without quotes, everything after `#` is a comment
    assert!(from_str::<Vec<Color>>("- #2E1A16").is_err());
    assert!(from_str::<Kind>("by_pose: yes").is_err());
    let merged = "a: &a {fallback: x}\nb: {<<: *a}";
    assert!(from_str::<Map<String, RigPose>>(merged).is_err());
}

#[test]
fn aliases_repeat_a_value() {
    let poses = "a: &a {fallback: x}\nb: *a";
    let poses: Map<String, RigPose> = from_str(poses).unwrap();
    assert_eq!(poses["a"], poses["b"]);
}

/// A small file cannot produce huge data by nesting aliases.
#[test]
fn aliases_cannot_explode() {
    let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
    for i in 1..9 {
        let items = vec![format!("*a{}", i - 1); 10].join(", ");
        text += &format!("a{i}: &a{i} [{items}]\n");
    }
    #[derive(serde::Deserialize, Debug)]
    #[serde(untagged)]
    #[allow(dead_code)]
    enum Tree {
        Leaf(String),
        Branch(Vec<Tree>),
    }
    assert!(from_str::<Map<String, Tree>>(&text).is_err());
}

#[test]
fn deep_characters_can_be_read() {
    let mut node = Node::new("@a/b/c".parse().unwrap());
    for _ in 0..32 {
        let mut parent = Node::new("@a/b/c".parse().unwrap());
        parent.slots.insert("x".to_owned(), vec![node]);
        node = parent;
    }
    let text = to_string(&node).unwrap();
    assert_eq!(from_str::<Node>(&text).unwrap(), node);
}

#[test]
fn area_indices_are_one_character() {
    let areas = |index: &str| {
        let text = format!("{index}: {{name: a, shared: b}}");
        from_str::<Map<AreaIndex, Area>>(&text)
    };
    for index in ["1", "9", "a", "z", "\"1\"", "n", "y"] {
        assert!(areas(index).is_ok(), "{index}");
    }
    for index in ["0", "10", "A", "aa", "-1", "1.5", "\".\"", "true", "null"] {
        assert!(areas(index).is_err(), "{index}");
    }
    let twice = "1: {name: a, shared: b}\n\"1\": {name: c, shared: d}";
    assert!(from_str::<Map<AreaIndex, Area>>(twice).is_err());
}

#[test]
fn grids_are_rectangles() {
    let grid: Grid = ".1.\n2#z\n".parse().unwrap();
    assert_eq!(grid.size(), (3, 2));
    assert_eq!(grid.get((1, 0)), Some(b'1'));
    for outside in [(0, 0), (3, 0), (-1, 1), (0, 2)] {
        assert_eq!(grid.get(outside), None);
    }
    assert_eq!(grid.cells().count(), 4);
    assert_eq!(grid.to_string(), ".1.\n2#z\n");
    assert_eq!(".1.\r\n2#z\r\n".parse::<Grid>().unwrap(), grid);
    for bad in ["", "\n", "11\n1", "1\n\n1", "0", "1 1", "A", "é"] {
        assert!(bad.parse::<Grid>().is_err(), "{bad:?}");
    }
}

#[test]
fn grid_names_stay_in_the_folder() {
    for name in ["stand", "coat/stand-down", "coat/walk/down_0"] {
        assert!(name.parse::<GridName>().is_ok(), "{name}");
    }
    for bad in [
        "", "/a", "a/", "a//b", "../a", "a/./b", "C:/a", "a\\b", "A", "a.yaml",
    ] {
        assert!(bad.parse::<GridName>().is_err(), "{bad}");
    }
}

#[test]
fn a_picture_is_hidden_or_has_a_name() {
    let read = from_str::<Picture>;
    assert_eq!(read("Hidden").unwrap(), Picture::Hidden);
    for bad in [
        "Shown",
        "{}",
        "{at: [[0, 0]]}",
        "[a]",
        "{name: a, at: [0, 0]}",
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

#[test]
fn order_and_positions_follow_the_frames() {
    let frames = |text: &str| from_str::<Frames>(text).unwrap();
    // A single drawing is used for all frames, and several in order
    let plain = frames("{name: a}");
    assert_eq!(plain.at_frame(3, 1), Some((0, (0, 0))));
    assert_eq!(plain.at_frame(3, 4), Some((3, (0, 0))));
    let ordered = frames("{name: a, order: [2, 1, 2], at: [[0, 0], [0, 1], [0, 2]]}");
    assert_eq!(ordered.at_frame(2, 3), Some((2, (0, 2))));
    assert_eq!(ordered.at_frame(3, 3), None);
    let one = frames("{name: a, order: [1], at: [[5, 6]]}");
    assert_eq!(one.at_frame(3, 2), Some((1, (5, 6))));
}

#[test]
fn art_is_a_map_or_a_list() {
    let read = from_str::<Art>;
    let one = read("parts: []").unwrap();
    assert!(matches!(&one, Art::Common(def) if def.shapes.is_empty()));
    let list = read("- {shapes: [\"@a/b/slim\"], parts: []}").unwrap();
    assert!(matches!(&list, Art::ByShape(defs) if defs.len() == 1));
    for art in [one, list] {
        assert_eq!(read(&to_string(&art).unwrap()).unwrap(), art);
    }
    for bad in ["Hidden", "Common: {parts: []}", "ByShape: []", "[[]]"] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

#[test]
fn playback_orders_the_frames() {
    let order = |playback: &str, frames: u32| -> Vec<u32> {
        let pose = format!("{{frames: {frames}, frame_ms: 100, playback: {playback}}}");
        let pose: ViewPose = from_str(&pose).unwrap();
        (0..7).map(|i| pose.frame_at(i * 100)).collect()
    };
    for (playback, three, two) in [
        ("Forward", [0, 1, 2, 0, 1, 2, 0], [0, 1, 0, 1, 0, 1, 0]),
        ("Reverse", [2, 1, 0, 2, 1, 0, 2], [1, 0, 1, 0, 1, 0, 1]),
        ("PingPong", [0, 1, 2, 1, 0, 1, 2], [0, 1, 0, 1, 0, 1, 0]),
        (
            "PingPongReverse",
            [2, 1, 0, 1, 2, 1, 0],
            [1, 0, 1, 0, 1, 0, 1],
        ),
        ("Once", [0, 1, 2, 2, 2, 2, 2], [0, 1, 1, 1, 1, 1, 1]),
    ] {
        assert_eq!(order(playback, 3), three, "{playback}");
        assert_eq!(order(playback, 2), two, "{playback}");
        assert_eq!(order(playback, 1), [0; 7], "{playback}");
    }
}
