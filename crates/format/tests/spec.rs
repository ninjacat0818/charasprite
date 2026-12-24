//! 仕様書の例が、実際に型どおり読めることを確かめる。

use charasprite_format::*;
use serde::{Serialize, de::DeserializeOwned};

fn blocks() -> Vec<String> {
    include_str!("../../../docs/format.md")
        .split("```ron\n")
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
        if text.contains("kind: \"") {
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
        palette,
        covers,
        extra,
        hero,
        show,
    ] = others[..]
    else {
        panic!("例の数が変わった: {}", others.len());
    };
    check::<Package>(package);
    check::<Rig>(slime);
    check::<View>(slime_view);
    check::<View>(portrait);
    check::<Rig>(human);
    check::<View>(human_view);
    check::<OutlineType>(body);
    check::<OutlineType>(head);
    check::<Palette>(palette);
    let covers = covers.trim().strip_prefix("covers: ").unwrap();
    check::<Vec<Cover>>(covers.trim_end_matches(','));
    check::<ExtraArt>(extra);
    check::<CharacterDef>(hero);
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
    assert!(from_str::<RigPose>("(fallbck: \"stand\")").is_err());
    assert!(from_str::<Picture>("Image(path: \"a.png\", att: (0, 0))").is_err());
}

#[test]
fn duplicate_keys_are_rejected() {
    let node = r#"(component: "@a/b/c", slots: {"hair": [], "hair": []})"#;
    assert!(from_str::<Node>(node).is_err());
}
