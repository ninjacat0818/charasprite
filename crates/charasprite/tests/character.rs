mod common;

use std::sync::Arc;

use charasprite::{
    Character, CharacterProblem, EditError, Library,
    format::{Look, Node},
};
use common::*;

fn problems(change: impl FnOnce(&mut Look)) -> Vec<CharacterProblem> {
    let mut look = look("winter-cat-normal");
    change(&mut look);
    let mut dependencies = dependencies();
    if format!("{look:?}").contains("hats") {
        dependencies.insert("@bob/hats".parse().unwrap(), "1.0.0".parse().unwrap());
    }
    let library = Library::load(examples().join("packages")).unwrap();
    wear(Arc::new(library), dependencies, look).unwrap_err()
}

fn names(character: &Character, slot: &str) -> Vec<String> {
    let nodes = character.look().root.slots.get(slot);
    nodes
        .into_iter()
        .flatten()
        .map(|n| n.component.name().to_owned())
        .collect()
}

#[test]
fn saving_returns_the_same_look() {
    for name in ["hero-normal", "winter-cat-normal"] {
        assert_eq!(character(name).to_look(), look(name));
    }
}

#[test]
fn the_rules_of_the_rig_are_checked() {
    use CharacterProblem as P;
    let head = |def: &mut Look| def.root.slots.get_mut("head").unwrap().remove(0);
    // A face cannot be a child of clothes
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
    assert_eq!(found.len(), 3); // torso, arms and legs
    assert!(matches!(found[0], P::Conflict { .. }));
    let found = problems(|def| {
        def.colors.insert("fur".into(), color("#000000"));
    });
    assert_eq!(found, [P::UnknownSharedColor { name: "fur".into() }]);
    // Skin is a shared color, so it cannot be changed per component
    let found = problems(|def| {
        def.root.colors.insert("skin".into(), color("#000000"));
    });
    assert!(matches!(found[..], [P::UnknownColor { .. }]));
}

#[test]
fn everything_missing_is_reported_together() {
    let found = problems(|def| {
        def.root.slots.get_mut("outfit").unwrap()[0] = Node::new(id("@bob/hats/robe"));
        def.root.slots.get_mut("outfit").unwrap()[1] = Node::new(id("@bob/hats/belt"));
    });
    let text: Vec<_> = found.iter().map(|p| p.to_string()).collect();
    assert_eq!(text.len(), 3, "{text:#?}");
    assert!(text.iter().all(|t| t.contains("@bob/hats")));
}

#[test]
fn a_missing_root_does_not_hide_other_missing_components() {
    // The rig is unknown without the root, so nothing about the rig is reported
    let found = problems(|def| {
        def.root.component = id("@example/starter/nobody");
        def.root.slots.get_mut("outfit").unwrap()[0] = node("nothing");
        def.colors.insert("fur".into(), color("#000000"));
    });
    let missing: Vec<_> = found
        .iter()
        .map(|problem| match problem {
            CharacterProblem::Missing { id } => id.name(),
            other => panic!("{other}"),
        })
        .collect();
    assert_eq!(missing, ["nobody", "nothing"]);
}

#[test]
fn attach_finds_the_place_for_the_tier() {
    let mut cat = character("winter-cat-normal");
    let shirt = cat.detach(&path("outfit[0]")).unwrap();
    assert_eq!(names(&cat, "outfit"), ["pants", "coat"]);
    let at = cat.attach(&path("root"), "outfit", shirt).unwrap();
    assert_eq!(at, path("outfit[1]"));
    assert_eq!(names(&cat, "outfit"), ["pants", "shirt", "coat"]);
    cat.reorder(&at, 0).unwrap();
    assert_eq!(names(&cat, "outfit"), ["shirt", "pants", "coat"]);
    // The order of tiers cannot be broken
    let before = cat.look().clone();
    assert!(cat.reorder(&path("outfit[0]"), 2).is_err());
    assert_eq!(*cat.look(), before);
}

#[test]
fn conflicts_fail_or_take_clothes_off() {
    let mut cat = character("winter-cat-normal");
    let before = cat.look().clone();
    let error = cat
        .attach(&path("root"), "outfit", node("coat"))
        .unwrap_err();
    assert_eq!(error, EditError::Conflict(vec![path("outfit[2]")]));
    assert_eq!(*cat.look(), before);
    let (at, removed) = cat.wear(&path("root"), "outfit", node("coat")).unwrap();
    assert_eq!(at, path("outfit[2]"));
    assert_eq!(removed, [before.root.slots["outfit"][2].clone()]);
}

#[test]
fn required_parts_cannot_be_detached() {
    let mut hero = character("hero-normal");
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
    let text = std::fs::read_to_string(
        copy.path("@example/starter/0.1/components/short-hair.chara-component.yaml"),
    );
    let text = text.unwrap().replace("id: short-hair\n", "id: long-hair\n");
    copy.write(
        "@example/starter/0.1/components/long-hair.chara-component.yaml",
        &text,
    );
    let text = text
        .replace("id: long-hair\n", "id: braid\n")
        .replace("name: hair,", "name: strand,");
    copy.write(
        "@example/starter/0.1/components/braid.chara-component.yaml",
        &text,
    );
    for name in ["long-hair", "braid"] {
        let folder = "@example/starter/0.1/components";
        copy.copy_drawings(&format!("{folder}/short-hair"), &format!("{folder}/{name}"));
    }
    let mut cat = copy.character("winter-cat-normal");
    let hair = path("head[0]/hair[0]");
    let colors = cat.get(&hair).unwrap().colors.clone();
    assert!(!colors.is_empty());
    cat.replace(&hair, id("@example/starter/long-hair"))
        .unwrap();
    assert_eq!(cat.get(&hair).unwrap().colors, colors);
    // Only the names that both have
    cat.replace(&hair, id("@example/starter/braid")).unwrap();
    let kept: Vec<_> = cat.get(&hair).unwrap().colors.keys().collect();
    assert_eq!(kept, ["highlight", "outline"]);
    let head = path("head[0]");
    let children = cat.get(&head).unwrap().slots.clone();
    cat.replace(&head, id("@example/starter/head-a")).unwrap();
    assert_eq!(cat.get(&head).unwrap().slots, children);
    let error = cat.replace(&hair, id("@example/winter/cap")).unwrap_err();
    assert_eq!(error, EditError::OtherKind);
}
