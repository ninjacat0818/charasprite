mod common;

use std::sync::Arc;

use charasprite::{Character, CharacterProblem, EditError, Library, format::Node};
use common::*;

fn problems(change: impl FnOnce(&mut charasprite::format::CharacterDef)) -> Vec<CharacterProblem> {
    let mut def = def("winter-cat.ron");
    change(&mut def);
    let library = Library::load(examples().join("packages")).unwrap();
    Character::new(Arc::new(library), def).unwrap_err()
}

fn names(character: &Character, slot: &str) -> Vec<String> {
    let nodes = character.def().root.slots.get(slot);
    nodes
        .into_iter()
        .flatten()
        .map(|n| n.component.name().to_owned())
        .collect()
}

#[test]
fn saving_records_the_packages() {
    let hero = character("hero.ron");
    assert_eq!(hero.to_def(), def("hero.ron"));
    let mut cat = character("winter-cat.ron");
    cat.detach(&path("head[0]/headwear[0]")).unwrap();
    cat.detach(&path("outfit[2]")).unwrap();
    assert_eq!(cat.to_def().packages.len(), 2);
}

#[test]
fn the_rules_of_the_rig_are_checked() {
    use CharacterProblem as P;
    let head = |def: &mut charasprite::format::CharacterDef| {
        def.root.slots.get_mut("head").unwrap().remove(0)
    };
    // 顔を服の子にはできない
    let found = problems(|def| {
        let coat = &mut def.root.slots.get_mut("outfit").unwrap()[2];
        coat.slots.insert("decoration".into(), vec![node("face-a")]);
    });
    assert!(matches!(&found[..], [P::Rejected { kind, .. }] if kind == "face"));
    let found = problems(|def| drop(head(def)));
    assert!(matches!(&found[..], [P::Count { slot, found: 0, .. }] if slot == "head"));
    let found = problems(|def| def.root = head(def));
    assert!(found.contains(&P::Root {
        expected: "body".into()
    }));
    let found = problems(|def| def.root.slots.get_mut("outfit").unwrap().swap(0, 2));
    assert!(matches!(found[0], P::TierOrder { .. }));
    let found = problems(|def| def.root.slots.get_mut("outfit").unwrap().push(node("coat")));
    assert_eq!(found.len(), 3); // 胴、腕、脚
    assert!(matches!(found[0], P::Conflict { .. }));
    let found = problems(|def| def.colors.clear());
    assert_eq!(
        found,
        [P::MissingSharedColor {
            group: "skin".into()
        }]
    );
    let found = problems(|def| {
        let hair = id("@charasprite/base/hair-brown");
        def.colors.insert("skin".into(), hair);
    });
    assert!(matches!(found[..], [P::WrongPalette { .. }]));
    // 肌は全体の色なので、部品ごとには替えられない
    let found = problems(|def| {
        let skin = id("@charasprite/base/skin-tan");
        def.root.colors.insert("skin".into(), skin);
    });
    assert!(matches!(found[..], [P::UnknownColor { .. }]));
}

#[test]
fn everything_missing_is_reported_together() {
    let found = problems(|def| {
        def.packages
            .insert("@bob/hats".parse().unwrap(), "1.0.0".parse().unwrap());
        def.root.slots.get_mut("outfit").unwrap()[0] = Node::new(id("@bob/hats/robe"));
        def.colors.insert("skin".into(), id("@bob/hats/green"));
    });
    let text: Vec<_> = found.iter().map(|p| p.to_string()).collect();
    assert_eq!(text.len(), 3, "{text:#?}");
    assert!(text.iter().all(|t| t.contains("@bob/hats")));
}

#[test]
fn attach_finds_the_place_for_the_tier() {
    let mut cat = character("winter-cat.ron");
    let shirt = cat.detach(&path("outfit[0]")).unwrap();
    assert_eq!(names(&cat, "outfit"), ["pants", "coat"]);
    let at = cat.attach(&path("root"), "outfit", shirt).unwrap();
    assert_eq!(at, path("outfit[1]"));
    assert_eq!(names(&cat, "outfit"), ["pants", "shirt", "coat"]);
    cat.reorder(&at, 0).unwrap();
    assert_eq!(names(&cat, "outfit"), ["shirt", "pants", "coat"]);
    // 段の順は崩せない
    let before = cat.def().clone();
    assert!(cat.reorder(&path("outfit[0]"), 2).is_err());
    assert_eq!(*cat.def(), before);
}

#[test]
fn conflicts_fail_or_take_clothes_off() {
    let mut cat = character("winter-cat.ron");
    let before = cat.def().clone();
    let error = cat
        .attach(&path("root"), "outfit", node("coat"))
        .unwrap_err();
    assert_eq!(error, EditError::Conflict(vec![path("outfit[2]")]));
    assert_eq!(*cat.def(), before);
    let (at, removed) = cat.wear(&path("root"), "outfit", node("coat")).unwrap();
    assert_eq!(at, path("outfit[2]"));
    assert_eq!(removed, [before.root.slots["outfit"][2].clone()]);
}

#[test]
fn required_parts_cannot_be_detached() {
    let mut hero = character("hero.ron");
    for at in ["root", "head[0]", "head[0]/face[0]"] {
        let error = hero.detach(&path(at)).unwrap_err();
        assert_eq!(error, EditError::Required(path(at)));
    }
    let missing = path("outfit[9]");
    let error = hero.detach(&missing).unwrap_err();
    assert_eq!(error, EditError::NotFound(missing));
}

#[test]
fn replace_keeps_children_and_matching_colors() {
    let copy = Copy::new();
    let text = std::fs::read_to_string(copy.path("@example/starter/components/short-hair.ron"));
    let text = text.unwrap().replace("\"short-hair\"", "\"long-hair\"");
    copy.write("@example/starter/components/long-hair.ron", &text);
    let mut cat = copy.character("winter-cat.ron");
    let hair = path("head[0]/hair[0]");
    let colors = cat.get(&hair).unwrap().colors.clone();
    assert!(!colors.is_empty());
    cat.replace(&hair, id("@example/starter/long-hair"))
        .unwrap();
    assert_eq!(cat.get(&hair).unwrap().colors, colors);
    let head = path("head[0]");
    let children = cat.get(&head).unwrap().slots.clone();
    cat.replace(&head, id("@example/starter/head-a")).unwrap();
    assert_eq!(cat.get(&head).unwrap().slots, children);
    let error = cat.replace(&hair, id("@example/winter/cap")).unwrap_err();
    assert_eq!(error, EditError::OtherKind);
}
